use super::desktop_pin::{ensure_widget_survives_show_desktop, trim_process_working_set};
use super::to_wide_null;
use crate::platform::{
    PlatformEvent, MAIN_WINDOW_TITLE, QUADRANT_WIDGET_WINDOW_TITLE, WIDGET_WINDOW_TITLE,
};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN, VK_CONTROL, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, BringWindowToTop, CallNextHookEx, CreateIconIndirect,
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DispatchMessageW,
    FindWindowExW, FindWindowW, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, KillTimer, LoadIconW,
    LoadImageW, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowsHookExW,
    ShowWindow, ShowWindowAsync, TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx, ASFW_ANY,
    GWL_EXSTYLE, HHOOK, HICON, HWND_BOTTOM, HWND_TOP, ICONINFO, IDI_APPLICATION, IMAGE_ICON,
    LR_DEFAULTCOLOR, LWA_ALPHA, MF_SEPARATOR, MF_STRING, MSG, MSLLHOOKSTRUCT, SM_CXSMICON,
    SM_CYSMICON, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, WH_MOUSE_LL, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_HOTKEY,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    WS_OVERLAPPED,
};

const WM_TRAYICON: u32 = WM_APP + 10;
const WM_APP_UPDATE_TIP: u32 = WM_APP + 11;
const WM_APP_NOTIFY: u32 = WM_APP + 12;
const WM_APP_ACTIVATE_MAIN: u32 = WM_APP + 13;
const WM_APP_UPDATE_HOTKEYS: u32 = WM_APP + 14;
const WM_APP_SET_CLOCK_HOOK: u32 = WM_APP + 15;
const WM_APP_TOGGLE_FLYOUT: u32 = WM_APP + 16;
const WM_APP_SYNC_TASKBAR_PILL: u32 = WM_APP + 17;
const NIN_BALLOONUSERCLICK: u32 = 0x0405;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_POWERBROADCAST: u32 = 0x0218;
const WM_ENDSESSION: u32 = 0x0016;
const PBT_APMRESUMESUSPEND: usize = 0x0007;
const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;

const HOTKEY_QUICK_ADD: i32 = 1001;
const HOTKEY_TOGGLE_MAIN: i32 = 1002;
const HOTKEY_TASKBAR_CALENDAR: i32 = 1003;
const TIMER_DESKTOP_PIN: usize = 3001;
const TIMER_MEMORY_TRIM: usize = 3002;

const MENU_OPEN_MAIN: usize = 2001;
const MENU_TOGGLE_WIDGET: usize = 2002;
const MENU_TOGGLE_QUADRANT: usize = 2003;
const MENU_TOGGLE_LOCK: usize = 2004;
const MENU_QUICK_ADD: usize = 2005;
const MENU_SYNC_NOW: usize = 2006;
const MENU_QUIT: usize = 2007;
const MENU_TOGGLE_POMODORO: usize = 2008;
const MENU_TOGGLE_FLYOUT: usize = 2009;
const MENU_TOGGLE_MINI_POMO: usize = 2010;

struct TrayDispatch {
    tx: mpsc::Sender<PlatformEvent>,
    repaint: Arc<dyn Fn() + Send + Sync>,
}

static TRAY_DISPATCH: OnceLock<TrayDispatch> = OnceLock::new();
static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
static TRAY_HICON: AtomicUsize = AtomicUsize::new(0);
static TRAY_TASKBAR_CREATED_MSG: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);
static TRAY_IS_ZH: AtomicBool = AtomicBool::new(true);
static MOUSE_HOOK: AtomicUsize = AtomicUsize::new(0);
static SINGLE_INSTANCE_MUTEX: AtomicUsize = AtomicUsize::new(0);
static WIDGET_PIN_ACTIVE: AtomicBool = AtomicBool::new(true);
static QUADRANT_PIN_ACTIVE: AtomicBool = AtomicBool::new(true);
static CLOCK_INTERCEPT_DESIRED: AtomicBool = AtomicBool::new(false);
static TRAY_CLICK_OPENS_FLYOUT: AtomicBool = AtomicBool::new(false);
static MAIN_WINDOW_CLOAKED: AtomicBool = AtomicBool::new(false);
static SAVED_MAIN_POS: OnceLock<Mutex<Option<(i32, i32)>>> = OnceLock::new();

static PENDING_TOOLTIP: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static LAST_APPLIED_TOOLTIP: OnceLock<Mutex<String>> = OnceLock::new();
static PENDING_NOTIFY: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
static PENDING_HOTKEYS: OnceLock<Mutex<Option<(String, String, String)>>> = OnceLock::new();
static ACTIVE_HOTKEYS: OnceLock<Mutex<(String, String, String)>> = OnceLock::new();
static HOTKEY_QUICK_ADD_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static HOTKEY_TOGGLE_MAIN_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static HOTKEY_FLYOUT_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Returns `(quick_add, toggle_main, taskbar_calendar)` global hotkey registration states:
/// `0` = disabled/empty, `1` = registered OK, `2` = conflict (in use by another app), `3` = invalid format.
pub fn global_hotkey_status() -> (u8, u8, u8) {
    (
        HOTKEY_QUICK_ADD_STATE.load(Ordering::Acquire),
        HOTKEY_TOGGLE_MAIN_STATE.load(Ordering::Acquire),
        HOTKEY_FLYOUT_STATE.load(Ordering::Acquire),
    )
}

unsafe fn find_main_window_hwnd() -> HWND {
    let primary = to_wide_null(MAIN_WINDOW_TITLE);
    let hwnd = FindWindowW(null(), primary.as_ptr());
    if !hwnd.is_null() {
        return hwnd;
    }
    let fallback = to_wide_null("DeskDo");
    FindWindowW(null(), fallback.as_ptr())
}

/// Hides the main DeskDo window from screen, Taskbar, and Alt+Tab while keeping `WS_VISIBLE`
/// set (0% alpha layered tool window parked off-screen).
///
/// Why this is critical on Windows with `eframe`/`winit` immediate desktop widgets:
/// `eframe` routes every mouse click and redraw on `show_viewport_immediate` desktop widgets
/// through the root window's `WM_PAINT` (`RedrawWindow(..., RDW_INTERNALPAINT)`). On Win32,
/// a truly `SW_HIDE` (`!WS_VISIBLE`) root window NEVER receives `WM_PAINT`, which freezes all
/// date clicks, month buttons, and task interactions on both desktop widgets! Keeping `WS_VISIBLE`
/// on an alpha-0 off-screen tool window guarantees instant widget responsiveness with zero visual
/// flash and zero taskbar icon.
///
/// Must be called on the UI thread (owner of the main window).
pub fn hide_main_window_to_tray() -> bool {
    unsafe {
        let hwnd = find_main_window_hwnd();
        if hwnd.is_null() {
            return false;
        }
        if !MAIN_WINDOW_CLOAKED.load(Ordering::Acquire) {
            let mut rect: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd, &mut rect) != 0 && rect.left > -10_000 && rect.top > -10_000 {
                if let Ok(mut guard) = SAVED_MAIN_POS.get_or_init(|| Mutex::new(None)).lock() {
                    *guard = Some((rect.left, rect.top));
                }
            }
        }
        MAIN_WINDOW_CLOAKED.store(true, Ordering::Release);

        // Hide briefly so Explorer immediately removes the taskbar button when switching
        // from WS_EX_APPWINDOW to WS_EX_TOOLWINDOW.
        ShowWindow(hwnd, SW_HIDE);

        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex_style |= (WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)
            as isize;
        ex_style &= !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);

        // 0% opacity before showing so there is zero flash on any monitor
        let _ = SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);

        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            -32_000,
            -32_000,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );

        // Keep WS_VISIBLE = 1 so Win32 always delivers WM_PAINT for desktop widget repaints
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        true
    }
}

/// Deadlock-free Win32 main window restore & focus:
/// - When called from the UI thread (owner of `hwnd`), uncloaks if needed and uses same-thread
///   `ShowWindow` + `SetWindowPos` + `BringWindowToTop` + `SetForegroundWindow`.
/// - When called from another thread (tray thread), avoids touching cloaked styles cross-thread
///   (letting the UI thread uncloak cleanly on `PlatformEvent::TrayOpenMain`) and otherwise uses
///   non-blocking `ShowWindowAsync` + `SWP_ASYNCWINDOWPOS`.
pub fn restore_and_focus_main_window() -> bool {
    unsafe {
        let hwnd = find_main_window_hwnd();
        if hwnd.is_null() {
            return false;
        }
        let target_tid = GetWindowThreadProcessId(hwnd, null_mut());
        let same_thread = target_tid != 0 && target_tid == GetCurrentThreadId();

        if same_thread {
            let was_cloaked = MAIN_WINDOW_CLOAKED.swap(false, Ordering::AcqRel);
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let is_tool = (ex_style & (WS_EX_TOOLWINDOW as isize)) != 0;

            if was_cloaked || is_tool {
                ShowWindow(hwnd, SW_HIDE);
                let mut restored_ex = ex_style;
                restored_ex |= WS_EX_APPWINDOW as isize;
                restored_ex &= !((WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE) as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, restored_ex);

                let (x, y) = SAVED_MAIN_POS
                    .get_or_init(|| Mutex::new(None))
                    .lock()
                    .ok()
                    .and_then(|g| *g)
                    .filter(|(lx, ly)| *lx > -10_000 && *ly > -10_000)
                    .unwrap_or((140, 80));

                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_FRAMECHANGED,
                );
            }

            let show_cmd = if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            ShowWindow(hwnd, show_cmd);
            SetWindowPos(
                hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
        } else {
            // If cloaked, let the UI thread uncloak cleanly on PlatformEvent::TrayOpenMain
            // (WS_VISIBLE is active, so the UI thread wakes instantaneously via repaint_cb!).
            if MAIN_WINDOW_CLOAKED.load(Ordering::Acquire) {
                return true;
            }
            let show_cmd = if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            ShowWindowAsync(hwnd, show_cmd);
            SetWindowPos(
                hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
            );
            let _ = PostMessageW(hwnd, WM_NULL, 0, 0);
        }
        true
    }
}

/// Returns true while the main window is intentionally cloaked off-screen in tray mode.
pub fn is_main_window_cloaked() -> bool {
    MAIN_WINDOW_CLOAKED.load(Ordering::Acquire)
}

/// Returns true when the main Win32 window is currently visible to the user (not cloaked/minimized).
pub fn is_main_window_visible() -> bool {
    if MAIN_WINDOW_CLOAKED.load(Ordering::Acquire) {
        return false;
    }
    unsafe {
        let hwnd = find_main_window_hwnd();
        !hwnd.is_null() && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
    }
}

/// Ensures only one DeskDo instance runs per Windows user session.
/// If an instance is already running, notifies its tray host (or restores its main window) and returns `false`.
pub fn acquire_single_instance_or_activate() -> bool {
    unsafe {
        let name = to_wide_null("Local\\DeskDoSingleInstanceMutex");
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            // Prefer notifying the existing instance's hidden tray host so it cleanly
            // uncloaks and restores the main window on its own UI thread.
            let tray_class = to_wide_null("DeskDoTrayHiddenWindowClass");
            let tray_title = to_wide_null("DeskDoTrayHost");
            let tray_hwnd = FindWindowW(tray_class.as_ptr(), tray_title.as_ptr());
            if !tray_hwnd.is_null() {
                let _ = PostMessageW(tray_hwnd, WM_APP_ACTIVATE_MAIN, 0, 0);
                return false;
            }

            let hwnd = find_main_window_hwnd();
            if !hwnd.is_null() {
                let show_cmd = if IsIconic(hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                };
                ShowWindowAsync(hwnd, show_cmd);
                SetWindowPos(
                    hwnd,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS,
                );
                let _ = SetForegroundWindow(hwnd);
                let _ = PostMessageW(hwnd, WM_NULL, 0, 0);
            }
            return false;
        }
        SINGLE_INSTANCE_MUTEX.store(handle as usize, Ordering::SeqCst);
        true
    }
}

pub fn set_widget_pin_watchdog(enabled: bool) {
    WIDGET_PIN_ACTIVE.store(enabled, Ordering::Relaxed);
}

pub fn set_quadrant_pin_watchdog(enabled: bool) {
    QUADRANT_PIN_ACTIVE.store(enabled, Ordering::Relaxed);
}

pub fn set_tray_click_opens_flyout(enabled: bool) {
    TRAY_CLICK_OPENS_FLYOUT.store(enabled, Ordering::Relaxed);
}

pub fn set_tray_language(is_zh: bool) {
    TRAY_IS_ZH.store(is_zh, Ordering::Relaxed);
}

/// Enables or disables the opt-in lightweight Win32 `WH_MOUSE_LL` hook that intercepts clicks on
/// the Windows taskbar bottom-right clock area to open DeskDo's Taskbar Calendar Flyout.
/// Hold Shift/Ctrl while clicking the Windows clock to temporarily pass through to the native flyout.
pub fn set_taskbar_clock_intercept(enabled: bool) {
    CLOCK_INTERCEPT_DESIRED.store(enabled, Ordering::SeqCst);
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(raw as HWND, WM_APP_SET_CLOCK_HOOK, 0, 0);
        }
    }
}

unsafe fn sync_mouse_hook_on_tray_thread() {
    let want = CLOCK_INTERCEPT_DESIRED.load(Ordering::SeqCst);
    let cur = MOUSE_HOOK.load(Ordering::SeqCst);
    if want && cur == 0 {
        let hmod = GetModuleHandleW(null());
        let hhook = SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_hook), hmod, 0);
        if !hhook.is_null() {
            MOUSE_HOOK.store(hhook as usize, Ordering::SeqCst);
        }
    } else if !want && cur != 0 {
        let prev = MOUSE_HOOK.swap(0, Ordering::SeqCst);
        if prev != 0 {
            let _ = UnhookWindowsHookEx(prev as HHOOK);
        }
    }
}

unsafe fn point_in_rect(pt: POINT, r: RECT) -> bool {
    pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom
}

unsafe fn is_point_on_windows_taskbar_clock(pt: POINT) -> bool {
    let tray_class = to_wide_null("Shell_TrayWnd");
    let tray = FindWindowW(tray_class.as_ptr(), null());
    if tray.is_null() {
        return false;
    }
    let mut tray_rect: RECT = std::mem::zeroed();
    if GetWindowRect(tray, &mut tray_rect) == 0 || !point_in_rect(pt, tray_rect) {
        return false;
    }

    // 1. Classic Win10 / compatible Win11 child HWND (`TrayNotifyWnd` -> `TrayClockWClass`)
    let notify_class = to_wide_null("TrayNotifyWnd");
    let notify = FindWindowExW(tray, null_mut(), notify_class.as_ptr(), null());
    if !notify.is_null() {
        let clock_class = to_wide_null("TrayClockWClass");
        let clock = FindWindowExW(notify, null_mut(), clock_class.as_ptr(), null());
        if !clock.is_null() {
            let mut clock_rect: RECT = std::mem::zeroed();
            if GetWindowRect(clock, &mut clock_rect) != 0
                && (clock_rect.right - clock_rect.left) > 16
                && (clock_rect.bottom - clock_rect.top) > 16
            {
                return point_in_rect(pt, clock_rect);
            }
        }
    }

    // 2. Windows 11 22H2/23H2/24H2 XAML taskbar: clock & date sit at the rightmost ~10..118dp
    //    of the horizontal taskbar (leaving the ~8dp Show-Desktop sliver untouched).
    let tw = tray_rect.right - tray_rect.left;
    let th = tray_rect.bottom - tray_rect.top;
    if tw > th {
        let dpi = GetDpiForWindow(tray);
        let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
        let sliver = (8.0 * scale).round() as i32;
        let clock_w = (118.0 * scale).round() as i32;
        let left_edge = (tray_rect.right - clock_w).max(tray_rect.left);
        let right_edge = (tray_rect.right - sliver).max(left_edge);
        return pt.x >= left_edge && pt.x <= right_edge;
    }
    false
}

unsafe extern "system" fn low_level_mouse_hook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0
        && wparam == WM_LBUTTONDOWN as WPARAM
        && CLOCK_INTERCEPT_DESIRED.load(Ordering::Relaxed)
    {
        // Hold Shift or Ctrl to pass through to native Windows Notification Center / Clock
        let shift_down = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
        let ctrl_down = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
        if !shift_down && !ctrl_down {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            if is_point_on_windows_taskbar_clock(info.pt) {
                let raw = TRAY_HWND.load(Ordering::Relaxed);
                if raw != 0 {
                    let _ = PostMessageW(raw as HWND, WM_APP_TOGGLE_FLYOUT, 0, 0);
                    return 1; // Swallow click so Windows' built-in flyout stays closed
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// Immediately removes the Windows system tray icon, mouse hook & global hotkeys so
/// exiting DeskDo never leaves a ghost tray icon or hook behind.
pub fn cleanup_platform_services() {
    CLOCK_INTERCEPT_DESIRED.store(false, Ordering::SeqCst);
    let hook = MOUSE_HOOK.swap(0, Ordering::SeqCst);
    if hook != 0 {
        unsafe {
            let _ = UnhookWindowsHookEx(hook as HHOOK);
        }
    }
    let raw = TRAY_HWND.swap(0, Ordering::SeqCst);
    if raw != 0 {
        let hwnd = raw as HWND;
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = UnregisterHotKey(hwnd, HOTKEY_QUICK_ADD);
            let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_MAIN);
            let _ = UnregisterHotKey(hwnd, HOTKEY_TASKBAR_CALENDAR);
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
    }
    let icon_raw = TRAY_HICON.swap(0, Ordering::SeqCst);
    if icon_raw != 0 {
        unsafe {
            let _ = DestroyIcon(icon_raw as HICON);
        }
    }
    let mutex_raw = SINGLE_INSTANCE_MUTEX.swap(0, Ordering::SeqCst);
    if mutex_raw != 0 {
        unsafe {
            let _ = CloseHandle(mutex_raw as HANDLE);
        }
    }
}

/// Non-blocking tray hover tooltip update: posts `WM_APP_UPDATE_TIP` to the tray thread
/// so the Main UI thread NEVER blocks on synchronous `Shell_NotifyIconW` RPC to explorer.exe!
pub fn update_tray_tooltip(tip: &str) {
    if let Ok(mut guard) = PENDING_TOOLTIP.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(tip.to_string());
    }
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(raw as HWND, WM_APP_UPDATE_TIP, 0, 0);
        }
    }
}

/// Non-blocking Windows notification balloon via the tray thread.
pub fn send_desktop_notification(title: &str, body: &str) {
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    if let Ok(mut guard) = PENDING_NOTIFY.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some((title.to_string(), body.to_string()));
    }
    unsafe {
        let _ = PostMessageW(raw as HWND, WM_APP_NOTIFY, 0, 0);
    }
}

/// Plays the native subtle Windows notification chime (`MB_ICONASTERISK`) with 0 KB audio assets.
pub fn play_notification_chime() {
    unsafe {
        let _ = windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x0000_0040);
    }
}

/// Non-blocking dynamic global hotkey update (e.g. `"Ctrl+Alt+N"`, `"Ctrl+Alt+D"`, `"Alt+C"`).
pub fn update_global_hotkeys(quick_add: &str, toggle_main: &str, toggle_flyout: &str) {
    let tuple = (
        quick_add.to_string(),
        toggle_main.to_string(),
        toggle_flyout.to_string(),
    );
    if let Ok(mut active) = ACTIVE_HOTKEYS
        .get_or_init(|| Mutex::new(("Ctrl+Alt+N".into(), "Ctrl+Alt+D".into(), "Alt+C".into())))
        .lock()
    {
        *active = tuple.clone();
    }
    if let Ok(mut guard) = PENDING_HOTKEYS.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(tuple);
    }
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(raw as HWND, WM_APP_UPDATE_HOTKEYS, 0, 0);
        }
    }
}

fn parse_win32_hotkey(spec: &str) -> Option<(u32, u32)> {
    let mut mods: u32 = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;
    for raw in spec.split('+') {
        let tok = raw.trim().to_ascii_uppercase();
        match tok.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "SUPER" | "META" => mods |= MOD_WIN,
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_alphanumeric() {
                    vk = Some(b as u32);
                }
            }
            s if s.starts_with('F') && s.len() <= 3 => {
                if let Ok(n) = s[1..].parse::<u32>() {
                    if (1..=12).contains(&n) {
                        vk = Some(0x6F + n); // VK_F1 = 0x70
                    }
                }
            }
            "SPACE" => vk = Some(0x20),
            _ => {}
        }
    }
    vk.map(|k| (mods, k))
}

unsafe fn apply_hotkeys_on_tray_thread(
    hwnd: HWND,
    quick_add: &str,
    toggle_main: &str,
    toggle_flyout: &str,
) {
    let _ = UnregisterHotKey(hwnd, HOTKEY_QUICK_ADD);
    let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_MAIN);
    let _ = UnregisterHotKey(hwnd, HOTKEY_TASKBAR_CALENDAR);

    let reg = |id: i32, spec: &str, name: &str| -> u8 {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return crate::platform::HOTKEY_STATUS_DISABLED;
        }
        let Some((mods, vk)) = parse_win32_hotkey(trimmed) else {
            tracing::warn!("Invalid global hotkey format for {name}: '{trimmed}'");
            return crate::platform::HOTKEY_STATUS_INVALID;
        };
        if RegisterHotKey(hwnd, id, mods, vk) != 0 {
            crate::platform::HOTKEY_STATUS_OK
        } else {
            tracing::warn!(
                "Global hotkey conflict for {name} ('{trimmed}'): RegisterHotKey failed (err={})",
                GetLastError()
            );
            crate::platform::HOTKEY_STATUS_CONFLICT
        }
    };

    HOTKEY_QUICK_ADD_STATE.store(reg(HOTKEY_QUICK_ADD, quick_add, "quick_add"), Ordering::Release);
    HOTKEY_TOGGLE_MAIN_STATE.store(
        reg(HOTKEY_TOGGLE_MAIN, toggle_main, "toggle_main"),
        Ordering::Release,
    );
    HOTKEY_FLYOUT_STATE.store(
        reg(HOTKEY_TASKBAR_CALENDAR, toggle_flyout, "taskbar_calendar"),
        Ordering::Release,
    );
    if let Some(dispatch) = TRAY_DISPATCH.get() {
        (dispatch.repaint)();
    }
}

unsafe fn apply_tray_tooltip_on_tray_thread(hwnd: HWND, tip: &str) {
    if let Ok(mut last) = LAST_APPLIED_TOOLTIP
        .get_or_init(|| Mutex::new(MAIN_WINDOW_TITLE.to_string()))
        .lock()
    {
        *last = tip.to_string();
    }
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_TIP;
    let tip_w = to_wide_null(tip);
    for (dst, src) in nid.szTip.iter_mut().zip(tip_w.iter()) {
        *dst = *src;
    }
    if let Some(last) = nid.szTip.last_mut() {
        *last = 0;
    }
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn apply_tray_notification_on_tray_thread(hwnd: HWND, title: &str, body: &str) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_INFO;
    let title_w = to_wide_null(title);
    for (dst, src) in nid.szInfoTitle.iter_mut().zip(title_w.iter()) {
        *dst = *src;
    }
    if let Some(last) = nid.szInfoTitle.last_mut() {
        *last = 0;
    }
    let body_w = to_wide_null(body);
    for (dst, src) in nid.szInfo.iter_mut().zip(body_w.iter()) {
        *dst = *src;
    }
    if let Some(last) = nid.szInfo.last_mut() {
        *last = 0;
    }
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

/// Non-blocking update for the native `WS_CHILD` pill embedded inside `Shell_TrayWnd`.
pub fn update_embedded_taskbar_pill(state: &crate::platform::EmbeddedTaskbarState) {
    super::taskbar_embed::store_latest_state(state);
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(raw as HWND, WM_APP_SYNC_TASKBAR_PILL, 0, 0);
        }
    }
}

pub(super) fn emit_event(ev: PlatformEvent) {
    if let Some(d) = TRAY_DISPATCH.get() {
        let _ = d.tx.send(ev);
        (d.repaint)();
    }
}

pub fn spawn_platform_services(
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) -> mpsc::Receiver<PlatformEvent> {
    let (tx, rx) = mpsc::channel::<PlatformEvent>();
    let _ = TRAY_DISPATCH.set(TrayDispatch {
        tx,
        repaint: repaint_cb,
    });

    let _ = std::thread::Builder::new()
        .name("deskdo-win32-tray".to_string())
        .stack_size(256 * 1024)
        .spawn(|| unsafe {
            run_win32_message_loop();
        });

    rx
}

/// Builds a guaranteed-valid 32-bit BGRA GDI `HICON` directly in memory from `app_icon_data()`
/// so the Windows system tray & overflow panel can NEVER display a blank icon.
unsafe fn create_hicon_from_app_rgba() -> HICON {
    let icon = crate::ui::icon::app_icon_data();
    let w = icon.width as i32;
    let h = icon.height as i32;
    if w <= 0 || h <= 0 || icon.rgba.len() != (w * h * 4) as usize {
        return null_mut();
    }

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h; // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let hdc = GetDC(null_mut());
    let mut bits: *mut std::ffi::c_void = null_mut();
    let hbm_color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    ReleaseDC(null_mut(), hdc);
    if hbm_color.is_null() || bits.is_null() {
        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        return null_mut();
    }

    let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
    let (src_chunks, _) = icon.rgba.as_chunks::<4>();
    let (dst_chunks, _) = dst.as_chunks_mut::<4>();
    for (src_px, dst_px) in src_chunks.iter().zip(dst_chunks.iter_mut()) {
        // RGBA -> BGRA
        dst_px[0] = src_px[2];
        dst_px[1] = src_px[1];
        dst_px[2] = src_px[0];
        dst_px[3] = src_px[3];
    }

    let mask_bytes = vec![0u8; (((w + 15) / 16) * 2 * h) as usize];
    let hbm_mask = CreateBitmap(w, h, 1, 1, mask_bytes.as_ptr().cast());
    if hbm_mask.is_null() {
        DeleteObject(hbm_color);
        return null_mut();
    }

    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&ii);
    DeleteObject(hbm_color);
    DeleteObject(hbm_mask);
    hicon
}

unsafe fn load_or_build_tray_hicon(hinstance: windows_sys::Win32::Foundation::HINSTANCE) -> HICON {
    let existing = TRAY_HICON.load(Ordering::SeqCst);
    if existing != 0 {
        return existing as HICON;
    }

    let cx = GetSystemMetrics(SM_CXSMICON).max(16);
    let cy = GetSystemMetrics(SM_CYSMICON).max(16);
    #[allow(clippy::manual_dangling_ptr)]
    let mut hicon = LoadImageW(
        hinstance,
        1usize as *const u16,
        IMAGE_ICON,
        cx,
        cy,
        LR_DEFAULTCOLOR,
    ) as HICON;
    if hicon.is_null() {
        hicon = create_hicon_from_app_rgba();
    }
    if hicon.is_null() {
        hicon = LoadIconW(null_mut(), IDI_APPLICATION);
    } else {
        TRAY_HICON.store(hicon as usize, Ordering::SeqCst);
    }
    hicon
}

unsafe fn add_tray_icon_on_tray_thread(hwnd: HWND) {
    let hinstance = GetModuleHandleW(null());
    let hicon = load_or_build_tray_hicon(hinstance);
    let tip_text = LAST_APPLIED_TOOLTIP
        .get_or_init(|| Mutex::new(MAIN_WINDOW_TITLE.to_string()))
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_else(|| MAIN_WINDOW_TITLE.to_string());

    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = hicon;
    let tip = to_wide_null(&tip_text);
    for (dst, src) in nid.szTip.iter_mut().zip(tip.iter()) {
        *dst = *src;
    }
    if let Some(last) = nid.szTip.last_mut() {
        *last = 0;
    }
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn run_win32_message_loop() {
    let hinstance = GetModuleHandleW(null());
    let class_name = to_wide_null("DeskDoTrayHiddenWindowClass");

    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(tray_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: null_mut(),
        hCursor: null_mut(),
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class_name.as_ptr(),
    };
    RegisterClassW(&wc);

    let tb_msg_name = to_wide_null("TaskbarCreated");
    let tb_msg = RegisterWindowMessageW(tb_msg_name.as_ptr());
    TRAY_TASKBAR_CREATED_MSG.store(tb_msg, Ordering::SeqCst);

    // Must be an invisible top-level WS_OVERLAPPED window (NOT HWND_MESSAGE) so Explorer's
    // `TaskbarCreated` broadcast reaches us and rebuilds the tray icon after Explorer restarts.
    let title = to_wide_null("DeskDoTrayHost");
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class_name.as_ptr(),
        title.as_ptr(),
        WS_OVERLAPPED,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        hinstance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }

    TRAY_HWND.store(hwnd as usize, Ordering::SeqCst);

    // Apply any customized global hotkeys queued during startup before falling back to defaults!
    let initial_hotkeys = PENDING_HOTKEYS
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| {
            ACTIVE_HOTKEYS
                .get_or_init(|| {
                    Mutex::new(("Ctrl+Alt+N".into(), "Ctrl+Alt+D".into(), "Alt+C".into()))
                })
                .lock()
                .ok()
                .map(|g| g.clone())
                .unwrap_or_else(|| ("Ctrl+Alt+N".into(), "Ctrl+Alt+D".into(), "Alt+C".into()))
        });
    apply_hotkeys_on_tray_thread(
        hwnd,
        &initial_hotkeys.0,
        &initial_hotkeys.1,
        &initial_hotkeys.2,
    );

    sync_mouse_hook_on_tray_thread();
    super::taskbar_embed::sync_embedded_pill_on_tray_thread();

    SetTimer(hwnd, TIMER_DESKTOP_PIN, 1200, None);
    SetTimer(hwnd, TIMER_MEMORY_TRIM, 45_000, None);

    add_tray_icon_on_tray_thread(hwnd);
    if let Some(tip) = PENDING_TOOLTIP
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut g| g.take())
    {
        apply_tray_tooltip_on_tray_thread(hwnd, &tip);
    }

    let mut msg: MSG = std::mem::zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    KillTimer(hwnd, TIMER_DESKTOP_PIN);
    KillTimer(hwnd, TIMER_MEMORY_TRIM);
    cleanup_platform_services();
}

unsafe fn show_tray_context_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }

    let is_zh = TRAY_IS_ZH.load(Ordering::Relaxed);
    let (hk_qa, _hk_main, hk_flyout) = ACTIVE_HOTKEYS
        .get_or_init(|| Mutex::new(("Ctrl+Alt+N".into(), "Ctrl+Alt+D".into(), "Alt+C".into())))
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_else(|| ("Ctrl+Alt+N".into(), "Ctrl+Alt+D".into(), "Alt+C".into()));

    let add_item = |id: usize, label: &str| {
        let w = to_wide_null(label);
        AppendMenuW(menu, MF_STRING, id, w.as_ptr());
    };

    if is_zh {
        add_item(MENU_OPEN_MAIN, "打开 DeskDo 主窗口");
        add_item(MENU_TOGGLE_FLYOUT, &format!("任务栏日历面板 ({hk_flyout})"));
        add_item(MENU_QUICK_ADD, &format!("快速添加任务 ({hk_qa})"));
        add_item(MENU_TOGGLE_POMODORO, "开始 / 暂停番茄专注");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add_item(MENU_TOGGLE_WIDGET, "显示 / 隐藏桌面日历插件");
        add_item(MENU_TOGGLE_QUADRANT, "显示 / 隐藏桌面四象限插件");
        add_item(MENU_TOGGLE_MINI_POMO, "显示 / 隐藏迷你番茄浮条");
        add_item(MENU_TOGGLE_LOCK, "锁定 / 解锁全部桌面插件");
        add_item(MENU_SYNC_NOW, "立即同步云端");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add_item(MENU_QUIT, "退出 DeskDo");
    } else {
        add_item(MENU_OPEN_MAIN, "Open DeskDo");
        add_item(MENU_TOGGLE_FLYOUT, &format!("Taskbar Calendar ({hk_flyout})"));
        add_item(MENU_QUICK_ADD, &format!("Quick Add ({hk_qa})"));
        add_item(MENU_TOGGLE_POMODORO, "Start / Pause Pomodoro");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add_item(MENU_TOGGLE_WIDGET, "Toggle Calendar Widget");
        add_item(MENU_TOGGLE_QUADRANT, "Toggle Quadrant Widget");
        add_item(MENU_TOGGLE_MINI_POMO, "Toggle Mini Pomodoro Bar");
        add_item(MENU_TOGGLE_LOCK, "Lock / Unlock Widgets");
        add_item(MENU_SYNC_NOW, "Sync Now");
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        add_item(MENU_QUIT, "Quit DeskDo");
    }

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let tb_msg = TRAY_TASKBAR_CREATED_MSG.load(Ordering::Relaxed);
    if tb_msg != 0 && msg == tb_msg {
        tracing::info!("Explorer TaskbarCreated received — re-registering tray icon & taskbar pill");
        add_tray_icon_on_tray_thread(hwnd);
        super::taskbar_embed::sync_embedded_pill_on_tray_thread();
        if MAIN_WINDOW_CLOAKED.load(Ordering::Acquire) {
            emit_event(PlatformEvent::EnforceHiddenMain);
        }
        return 0;
    }

    match msg {
        WM_APP_UPDATE_TIP => {
            if let Some(tip) = PENDING_TOOLTIP
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take())
            {
                apply_tray_tooltip_on_tray_thread(hwnd, &tip);
            }
            0
        }
        WM_APP_NOTIFY => {
            if let Some((title, body)) = PENDING_NOTIFY
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take())
            {
                apply_tray_notification_on_tray_thread(hwnd, &title, &body);
            }
            0
        }
        WM_APP_ACTIVATE_MAIN => {
            let _ = restore_and_focus_main_window();
            emit_event(PlatformEvent::TrayOpenMain);
            0
        }
        WM_APP_UPDATE_HOTKEYS => {
            if let Some((qa, toggle, flyout)) = PENDING_HOTKEYS
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take())
            {
                apply_hotkeys_on_tray_thread(hwnd, &qa, &toggle, &flyout);
            }
            0
        }
        WM_APP_SET_CLOCK_HOOK => {
            sync_mouse_hook_on_tray_thread();
            0
        }
        WM_APP_TOGGLE_FLYOUT => {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            emit_event(PlatformEvent::ToggleTaskbarCalendar);
            0
        }
        WM_APP_SYNC_TASKBAR_PILL => {
            super::taskbar_embed::sync_embedded_pill_on_tray_thread();
            0
        }
        WM_TIMER => {
            if wparam == TIMER_DESKTOP_PIN {
                if WIDGET_PIN_ACTIVE.load(Ordering::Relaxed) {
                    ensure_widget_survives_show_desktop(WIDGET_WINDOW_TITLE, true);
                }
                if QUADRANT_PIN_ACTIVE.load(Ordering::Relaxed) {
                    ensure_widget_survives_show_desktop(QUADRANT_WIDGET_WINDOW_TITLE, true);
                }
                super::taskbar_embed::sync_embedded_pill_on_tray_thread();
            } else if wparam == TIMER_MEMORY_TRIM
                && (is_main_window_cloaked() || !is_main_window_visible())
            {
                trim_process_working_set();
            }
            0
        }
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_QUICK_ADD => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::HotkeyQuickAdd);
                }
                HOTKEY_TOGGLE_MAIN => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    if !is_main_window_visible() {
                        let _ = restore_and_focus_main_window();
                    }
                    emit_event(PlatformEvent::HotkeyToggleMain);
                }
                HOTKEY_TASKBAR_CALENDAR => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    emit_event(PlatformEvent::ToggleTaskbarCalendar);
                }
                _ => {}
            }
            0
        }
        WM_TRAYICON => {
            let mouse_msg = (lparam as u32) & 0xFFFF;
            match mouse_msg {
                WM_LBUTTONUP => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    if TRAY_CLICK_OPENS_FLYOUT.load(Ordering::Relaxed) {
                        emit_event(PlatformEvent::ToggleTaskbarCalendar);
                    } else {
                        let _ = restore_and_focus_main_window();
                        emit_event(PlatformEvent::TrayOpenMain);
                    }
                }
                WM_LBUTTONDBLCLK | NIN_BALLOONUSERCLICK => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::TrayOpenMain);
                }
                WM_RBUTTONUP => show_tray_context_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_POWERBROADCAST => {
            if wparam == PBT_APMRESUMEAUTOMATIC || wparam == PBT_APMRESUMESUSPEND {
                tracing::info!("Windows power resume received — triggering rollover & sync");
                emit_event(PlatformEvent::SystemPowerResumed);
            }
            1
        }
        WM_DISPLAYCHANGE => {
            tracing::info!("Windows display change received — refreshing taskbar pill & clamping widgets");
            super::taskbar_embed::mark_pill_dirty_on_display_change();
            super::taskbar_embed::sync_embedded_pill_on_tray_thread();
            emit_event(PlatformEvent::DisplayChanged);
            0
        }
        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            match cmd {
                MENU_OPEN_MAIN => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::TrayOpenMain);
                }
                MENU_TOGGLE_FLYOUT => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    emit_event(PlatformEvent::ToggleTaskbarCalendar);
                }
                MENU_TOGGLE_WIDGET => emit_event(PlatformEvent::TrayToggleWidget),
                MENU_TOGGLE_QUADRANT => emit_event(PlatformEvent::TrayToggleQuadrantWidget),
                MENU_TOGGLE_MINI_POMO => emit_event(PlatformEvent::TrayToggleMiniPomodoro),
                MENU_TOGGLE_LOCK => emit_event(PlatformEvent::TrayToggleWidgetLock),
                MENU_TOGGLE_POMODORO => emit_event(PlatformEvent::TrayTogglePomodoro),
                MENU_QUICK_ADD => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::TrayQuickAdd);
                }
                MENU_SYNC_NOW => emit_event(PlatformEvent::TraySyncNow),
                MENU_QUIT => {
                    emit_event(PlatformEvent::TrayQuit);
                    let _ = std::thread::Builder::new()
                        .name("deskdo-quit-watchdog".to_string())
                        .spawn(|| {
                            std::thread::sleep(std::time::Duration::from_millis(450));
                            cleanup_platform_services();
                            std::process::exit(0);
                        });
                }
                _ => {}
            }
            0
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                tracing::info!("Windows WM_ENDSESSION received — flushing drawers and saving data");
                emit_event(PlatformEvent::SystemShutdown);
            }
            0
        }
        WM_CLOSE => {
            super::taskbar_embed::destroy_embedded_pill_on_tray_thread();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            super::taskbar_embed::destroy_embedded_pill_on_tray_thread();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
