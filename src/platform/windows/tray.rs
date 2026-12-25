use super::desktop_pin::{ensure_widget_survives_show_desktop, trim_process_working_set};
use super::to_wide_null;
use crate::platform::{PlatformEvent, WIDGET_WINDOW_TITLE};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetMessageW, KillTimer, LoadIconW, RegisterClassW, SetForegroundWindow, SetTimer,
    TrackPopupMenu, TranslateMessage, HWND_MESSAGE, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK,
    WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
};

const WM_TRAYICON: u32 = WM_APP + 10;
const HOTKEY_QUICK_ADD: i32 = 1001;
const HOTKEY_TOGGLE_MAIN: i32 = 1002;
const TIMER_DESKTOP_PIN: usize = 3001;
const TIMER_MEMORY_TRIM: usize = 3002;

const MENU_OPEN_MAIN: usize = 2001;
const MENU_TOGGLE_WIDGET: usize = 2002;
const MENU_TOGGLE_LOCK: usize = 2003;
const MENU_QUICK_ADD: usize = 2004;
const MENU_SYNC_NOW: usize = 2005;
const MENU_QUIT: usize = 2006;

struct TrayDispatch {
    tx: mpsc::Sender<PlatformEvent>,
    repaint: Arc<dyn Fn() + Send + Sync>,
}

static TRAY_DISPATCH: OnceLock<TrayDispatch> = OnceLock::new();
static WIDGET_PIN_ACTIVE: AtomicBool = AtomicBool::new(true);

pub fn set_widget_pin_watchdog(enabled: bool) {
    WIDGET_PIN_ACTIVE.store(enabled, Ordering::Relaxed);
}

fn emit_event(ev: PlatformEvent) {
    if let Some(d) = TRAY_DISPATCH.get() {
        let _ = d.tx.send(ev);
        (d.repaint)();
    }
}

/// Spawns a dedicated ultra-light Win32 message-only window thread providing:
/// 1. Native Windows System Tray icon (`Shell_NotifyIconW`) loaded from embedded PE resource ID 1.
/// 2. Global hotkeys (`Ctrl+Alt+N` Quick Add, `Ctrl+Alt+D` Toggle Main Window).
/// 3. Off-GPU `WM_TIMER` watchdog keeping the desktop widget pinned after `Win+D` without waking OpenGL.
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

    // Register global hotkeys: Ctrl+Alt+N (Quick Add) & Ctrl+Alt+D (Toggle Main)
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

    // Lightweight Win32 timers: keep widget pinned after Win+D & trim idle RAM without waking GPU
    SetTimer(hwnd, TIMER_DESKTOP_PIN, 1200, None);
    SetTimer(hwnd, TIMER_MEMORY_TRIM, 45_000, None);

    // Load custom embedded DeskDo icon (resource ID 1 from assets/deskdo.rc), fallback to default
    let mut hicon = LoadIconW(hinstance, 1usize as *const u16);
    if hicon.is_null() {
        hicon = LoadIconW(null_mut(), IDI_APPLICATION);
    }

    // Add system tray icon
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
    let _ = UnregisterHotKey(hwnd, HOTKEY_QUICK_ADD);
    let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_MAIN);
    Shell_NotifyIconW(NIM_DELETE, &nid);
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
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add_item(MENU_TOGGLE_WIDGET, "显示/隐藏桌面插件 / Toggle Widget");
    add_item(MENU_TOGGLE_LOCK, "锁定/解锁插件位置 / Lock Widget");
    add_item(MENU_SYNC_NOW, "立即同步 Google / Sync Now");
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add_item(MENU_QUIT, "退出 / Quit");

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
            if wparam == TIMER_DESKTOP_PIN && WIDGET_PIN_ACTIVE.load(Ordering::Relaxed) {
                ensure_widget_survives_show_desktop(WIDGET_WINDOW_TITLE, true);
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
                MENU_TOGGLE_LOCK => emit_event(PlatformEvent::TrayToggleWidgetLock),
                MENU_QUICK_ADD => emit_event(PlatformEvent::TrayQuickAdd),
                MENU_SYNC_NOW => emit_event(PlatformEvent::TraySyncNow),
                MENU_QUIT => emit_event(PlatformEvent::TrayQuit),
                _ => {}
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
