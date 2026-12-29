use super::desktop_pin::{ensure_widget_survives_show_desktop, trim_process_working_set};
use super::to_wide_null;
use crate::platform::{
    PlatformEvent, MAIN_WINDOW_TITLE, QUADRANT_WIDGET_WINDOW_TITLE, WIDGET_WINDOW_TITLE,
};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, BringWindowToTop, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyMenu, DispatchMessageW, FindWindowExW, FindWindowW, GetCursorPos,
    GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, KillTimer, LoadIconW, PostMessageW, RegisterClassW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    ShowWindowAsync, TrackPopupMenu, TranslateMessage, ASFW_ANY, GWL_EXSTYLE, HWND_BOTTOM,
    HWND_MESSAGE, HWND_TOP, IDI_APPLICATION, LWA_ALPHA, MF_SEPARATOR, MF_STRING, MSG,
    SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL,
    WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

const WM_TRAYICON: u32 = WM_APP + 10;
const WM_APP_UPDATE_TIP: u32 = WM_APP + 11;
const WM_APP_NOTIFY: u32 = WM_APP + 12;
const WM_APP_ACTIVATE_MAIN: u32 = WM_APP + 13;
const WM_APP_UPDATE_HOTKEYS: u32 = WM_APP + 14;

const HOTKEY_QUICK_ADD: i32 = 1001;
const HOTKEY_TOGGLE_MAIN: i32 = 1002;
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

struct TrayDispatch {
    tx: mpsc::Sender<PlatformEvent>,
    repaint: Arc<dyn Fn() + Send + Sync>,
}

static TRAY_DISPATCH: OnceLock<TrayDispatch> = OnceLock::new();
static TRAY_HWND: AtomicUsize = AtomicUsize::new(0);
static SINGLE_INSTANCE_MUTEX: AtomicUsize = AtomicUsize::new(0);
static WIDGET_PIN_ACTIVE: AtomicBool = AtomicBool::new(true);
static QUADRANT_PIN_ACTIVE: AtomicBool = AtomicBool::new(true);
static MAIN_WINDOW_CLOAKED: AtomicBool = AtomicBool::new(false);
static SAVED_MAIN_POS: OnceLock<Mutex<Option<(i32, i32)>>> = OnceLock::new();

static PENDING_TOOLTIP: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static PENDING_NOTIFY: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
static PENDING_HOTKEYS: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();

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
            // Prefer notifying the existing instance's message-only tray host so it cleanly
            // uncloaks and restores the main window on its own UI thread.
            let tray_class = to_wide_null("DeskDoTrayHiddenWindowClass");
            let tray_title = to_wide_null("DeskDoTrayHost");
            let tray_hwnd =
                FindWindowExW(HWND_MESSAGE, null_mut(), tray_class.as_ptr(), tray_title.as_ptr());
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

/// Immediately removes the Windows system tray icon & unregisters global hotkeys so
/// exiting DeskDo never leaves a ghost tray icon behind.
pub fn cleanup_platform_services() {
    let raw = TRAY_HWND.swap(0, Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = raw as HWND;
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = UnregisterHotKey(hwnd, HOTKEY_QUICK_ADD);
        let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_MAIN);
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
}

/// Non-blocking tray hover tooltip update: posts `WM_APP_UPDATE_TIP` to the tray thread
/// so the Main UI thread NEVER blocks on synchronous `Shell_NotifyIconW` RPC to explorer.exe!
pub fn update_tray_tooltip(tip: &str) {
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    if let Ok(mut guard) = PENDING_TOOLTIP.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some(tip.to_string());
    }
    unsafe {
        let _ = PostMessageW(raw as HWND, WM_APP_UPDATE_TIP, 0, 0);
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

/// Non-blocking dynamic global hotkey update (e.g. `"Ctrl+Alt+N"`, `"Ctrl+Alt+D"`).
pub fn update_global_hotkeys(quick_add: &str, toggle_main: &str) {
    if let Ok(mut guard) = PENDING_HOTKEYS.get_or_init(|| Mutex::new(None)).lock() {
        *guard = Some((quick_add.to_string(), toggle_main.to_string()));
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

unsafe fn apply_hotkeys_on_tray_thread(hwnd: HWND, quick_add: &str, toggle_main: &str) {
    let _ = UnregisterHotKey(hwnd, HOTKEY_QUICK_ADD);
    let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_MAIN);
    if let Some((mods, vk)) = parse_win32_hotkey(quick_add) {
        let _ = RegisterHotKey(hwnd, HOTKEY_QUICK_ADD, mods, vk);
    }
    if let Some((mods, vk)) = parse_win32_hotkey(toggle_main) {
        let _ = RegisterHotKey(hwnd, HOTKEY_TOGGLE_MAIN, mods, vk);
    }
}

unsafe fn apply_tray_tooltip_on_tray_thread(hwnd: HWND, tip: &str) {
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
    let body_w = to_wide_null(body);
    for (dst, src) in nid.szInfo.iter_mut().zip(body_w.iter()) {
        *dst = *src;
    }
    Shell_NotifyIconW(NIM_MODIFY, &nid);
}

fn emit_event(ev: PlatformEvent) {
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

    let title = to_wide_null("DeskDoTrayHost");
    let hwnd = CreateWindowExW(
        0,
        class_name.as_ptr(),
        title.as_ptr(),
        0,
        0,
        0,
        0,
        0,
        HWND_MESSAGE,
        null_mut(),
        hinstance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }

    TRAY_HWND.store(hwnd as usize, Ordering::SeqCst);

    let _ = RegisterHotKey(
        hwnd,
        HOTKEY_QUICK_ADD,
        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
        0x4E, // 'N'
    );
    let _ = RegisterHotKey(
        hwnd,
        HOTKEY_TOGGLE_MAIN,
        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
        0x44, // 'D'
    );

    SetTimer(hwnd, TIMER_DESKTOP_PIN, 1200, None);
    SetTimer(hwnd, TIMER_MEMORY_TRIM, 45_000, None);

    let mut hicon = LoadIconW(hinstance, 1usize as *const u16);
    if hicon.is_null() {
        hicon = LoadIconW(null_mut(), IDI_APPLICATION);
    }

    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = hicon;
    let tip = to_wide_null(MAIN_WINDOW_TITLE);
    for (dst, src) in nid.szTip.iter_mut().zip(tip.iter()) {
        *dst = *src;
    }
    Shell_NotifyIconW(NIM_ADD, &nid);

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

    let add_item = |id: usize, label: &str| {
        let w = to_wide_null(label);
        AppendMenuW(menu, MF_STRING, id, w.as_ptr());
    };

    add_item(MENU_OPEN_MAIN, "打开主窗口 / Open DeskDo");
    add_item(MENU_QUICK_ADD, "快速添加任务 / Quick Add (Ctrl+Alt+N)");
    add_item(MENU_TOGGLE_POMODORO, "开始/暂停番茄专注 / Toggle Pomodoro");
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add_item(MENU_TOGGLE_WIDGET, "显示/隐藏日历桌面插件 / Calendar Widget");
    add_item(MENU_TOGGLE_QUADRANT, "显示/隐藏四象限桌面插件 / Quadrant Widget");
    add_item(MENU_TOGGLE_LOCK, "锁定/解锁全部插件 / Lock Widgets");
    add_item(MENU_SYNC_NOW, "立即同步 Google / Sync Now");
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add_item(MENU_QUIT, "退出 DeskDo / Quit");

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
            if let Some((qa, toggle)) = PENDING_HOTKEYS
                .get_or_init(|| Mutex::new(None))
                .lock()
                .ok()
                .and_then(|mut g| g.take())
            {
                apply_hotkeys_on_tray_thread(hwnd, &qa, &toggle);
            }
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
            } else if wparam == TIMER_MEMORY_TRIM {
                trim_process_working_set();
            }
            0
        }
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_QUICK_ADD => {
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::HotkeyQuickAdd);
                }
                HOTKEY_TOGGLE_MAIN => {
                    if !is_main_window_visible() {
                        let _ = restore_and_focus_main_window();
                    }
                    emit_event(PlatformEvent::HotkeyToggleMain);
                }
                _ => {}
            }
            0
        }
        WM_TRAYICON => {
            let mouse_msg = (lparam as u32) & 0xFFFF;
            match mouse_msg {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::TrayOpenMain);
                }
                WM_RBUTTONUP => show_tray_context_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            match cmd {
                MENU_OPEN_MAIN => {
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::TrayOpenMain);
                }
                MENU_TOGGLE_WIDGET => emit_event(PlatformEvent::TrayToggleWidget),
                MENU_TOGGLE_QUADRANT => emit_event(PlatformEvent::TrayToggleQuadrantWidget),
                MENU_TOGGLE_LOCK => emit_event(PlatformEvent::TrayToggleWidgetLock),
                MENU_TOGGLE_POMODORO => emit_event(PlatformEvent::TrayTogglePomodoro),
                MENU_QUICK_ADD => {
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
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
