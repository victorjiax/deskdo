use super::desktop_pin::{ensure_widget_survives_show_desktop, trim_process_working_set};
use super::to_wide_null;
use crate::platform::{PlatformEvent, QUADRANT_WIDGET_WINDOW_TITLE, WIDGET_WINDOW_TITLE};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    FindWindowW, GetCursorPos, GetMessageW, KillTimer, LoadIconW, PostMessageW, RegisterClassW,
    SetForegroundWindow, SetTimer, ShowWindow, TrackPopupMenu, TranslateMessage, HWND_MESSAGE,
    IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, WM_APP, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

const WM_TRAYICON: u32 = WM_APP + 10;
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

/// Ensures only one DeskDo instance runs per Windows user session.
/// If an instance is already running, restores & focuses its main window and returns `false`.
pub fn acquire_single_instance_or_activate() -> bool {
    unsafe {
        let name = to_wide_null("Local\\DeskDoSingleInstanceMutex");
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        if handle.is_null() {
            return true;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let main_title = to_wide_null("DeskDo — Google Calendar & Tasks");
            let hwnd = FindWindowW(null(), main_title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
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

/// Dynamically updates the Windows system tray hover tooltip (e.g. today's task count & Pomodoro).
pub fn update_tray_tooltip(tip: &str) {
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = raw as HWND;
    unsafe {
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
}

/// Sends a native Windows notification balloon through our existing system tray icon
/// (zero extra crates or COM overhead).
pub fn send_desktop_notification(title: &str, body: &str) {
    let raw = TRAY_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = raw as HWND;
    unsafe {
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
    let tip = to_wide_null("DeskDo — Google Calendar & Tasks");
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
    DestroyMenu(menu);
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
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
                HOTKEY_QUICK_ADD => emit_event(PlatformEvent::HotkeyQuickAdd),
                HOTKEY_TOGGLE_MAIN => emit_event(PlatformEvent::HotkeyToggleMain),
                _ => {}
            }
            0
        }
        WM_TRAYICON => {
            let mouse_msg = (lparam as u32) & 0xFFFF;
            match mouse_msg {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => emit_event(PlatformEvent::TrayOpenMain),
                WM_RBUTTONUP => show_tray_context_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            match cmd {
                MENU_OPEN_MAIN => emit_event(PlatformEvent::TrayOpenMain),
                MENU_TOGGLE_WIDGET => emit_event(PlatformEvent::TrayToggleWidget),
                MENU_TOGGLE_QUADRANT => emit_event(PlatformEvent::TrayToggleQuadrantWidget),
                MENU_TOGGLE_LOCK => emit_event(PlatformEvent::TrayToggleWidgetLock),
                MENU_TOGGLE_POMODORO => emit_event(PlatformEvent::TrayTogglePomodoro),
                MENU_QUICK_ADD => emit_event(PlatformEvent::TrayQuickAdd),
                MENU_SYNC_NOW => emit_event(PlatformEvent::TraySyncNow),
                MENU_QUIT => {
                    emit_event(PlatformEvent::TrayQuit);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
