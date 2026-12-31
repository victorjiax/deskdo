//! Pure-Win32 native GDI child window (`WS_CHILD`) embedded directly inside `Shell_TrayWnd`
//! (the Windows taskbar). Zero OpenGL context (< 0.2 MB RAM), never floats above fullscreen
//! apps, never gets buried behind the taskbar on click, and auto-reattaches if explorer restarts.
//!
//! Critical Windows 11 22H2/23H2/24H2 invariants:
//! 1. Create as `WS_POPUP` first (cross-process `CreateWindowExW(..., WS_CHILD, Shell_TrayWnd)` is unreliable).
//! 2. Switch style to `WS_CHILD` and call `SetParent(hwnd, Shell_TrayWnd)` FIRST.
//! 3. Apply `WS_EX_LAYERED` + `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)` **AFTER** `SetParent`
//!    so DWM gives the child a redirection surface above `Windows.UI.Composition.DesktopWindowContentBridge`
//!    AND forwards all mouse hover/click input (missing `WS_EX_LAYERED` or wrong order kills all clicks!).
//! 4. Handle `WM_MOUSEACTIVATE => MA_NOACTIVATE` and `WM_GETOBJECT => 0` (avoids UIA cross-process hangs).

use super::to_wide_null;
use super::tray::{emit_event, restore_and_focus_main_window};
use crate::platform::{EmbeddedTaskbarState, PlatformEvent};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint,
    InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_MEDIUM, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID,
    SRCCOPY, TRANSPARENT, VARIABLE_PITCH,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, FindWindowExW, FindWindowW, GetClientRect, GetCursorPos, GetParent,
    GetWindow, GetWindowLongPtrW, GetWindowRect, IsWindow, LoadCursorW, PostMessageW,
    RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes, SetParent, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TrackPopupMenu, ASFW_ANY, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE,
    GWL_STYLE, GW_HWNDPREV, HWND_TOP, IDC_HAND, LWA_ALPHA, MA_NOACTIVATE, MF_SEPARATOR, MF_STRING,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_COMMAND, WM_ERASEBKGND, WM_GETOBJECT, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NULL, WM_PAINT, WM_RBUTTONUP,
    WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP, WS_VISIBLE,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const PILL_CLASS_NAME: &str = "DeskDoEmbeddedTaskbarPillClass";
const PILL_WIDTH_LOGICAL: f32 = 216.0;
const PILL_HEIGHT_LOGICAL: f32 = 30.0;

const PILL_MENU_OPEN_FLYOUT: usize = 4101;
const PILL_MENU_NEXT_SLIDE: usize = 4102;
const PILL_MENU_TOGGLE_DOCK: usize = 4103;
const PILL_MENU_OPEN_MAIN: usize = 4104;
const PILL_MENU_HIDE: usize = 4105;

static PILL_HWND: AtomicUsize = AtomicUsize::new(0);
static PILL_CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);
static PILL_HOVERED: AtomicBool = AtomicBool::new(false);
static PILL_PAINT_DIRTY: AtomicBool = AtomicBool::new(true);
static PILL_STATE: OnceLock<Mutex<EmbeddedTaskbarState>> = OnceLock::new();
type PillLayoutKey = (usize, i32, i32, i32, i32);
static LAST_LAYOUT: OnceLock<Mutex<PillLayoutKey>> = OnceLock::new();

fn rgb_to_colorref(rgb: (u8, u8, u8)) -> u32 {
    ((rgb.2 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.0 as u32)
}

fn brighten(rgb: (u8, u8, u8), delta: i16) -> (u8, u8, u8) {
    (
        (rgb.0 as i16 + delta).clamp(0, 255) as u8,
        (rgb.1 as i16 + delta).clamp(0, 255) as u8,
        (rgb.2 as i16 + delta).clamp(0, 255) as u8,
    )
}

pub fn store_latest_state(state: &EmbeddedTaskbarState) {
    let lock = PILL_STATE.get_or_init(|| {
        PILL_PAINT_DIRTY.store(true, Ordering::Release);
        Mutex::new(state.clone())
    });
    if let Ok(mut g) = lock.lock() {
        if *g != *state {
            *g = state.clone();
            PILL_PAINT_DIRTY.store(true, Ordering::Release);
        }
    }
}

/// Invalidates cached taskbar pill rect & paint buffer after a monitor/DPI change.
pub fn mark_pill_dirty_on_display_change() {
    if let Some(lock) = LAST_LAYOUT.get() {
        if let Ok(mut g) = lock.lock() {
            *g = (0, 0, 0, 0, 0);
        }
    }
    PILL_PAINT_DIRTY.store(true, Ordering::Release);
}

fn current_state() -> Option<EmbeddedTaskbarState> {
    PILL_STATE.get().and_then(|m| m.lock().ok().map(|g| g.clone()))
}

unsafe fn find_shell_tray_hwnd() -> HWND {
    let cls = to_wide_null("Shell_TrayWnd");
    FindWindowW(cls.as_ptr(), null())
}

/// Computes target `(x, y, w, h)` in `Shell_TrayWnd` client coordinates.
unsafe fn compute_embedded_rect(
    shell_tray: HWND,
    dock_left: bool,
    offset_x_logical: i32,
) -> Option<(i32, i32, i32, i32)> {
    let mut tray_screen: RECT = std::mem::zeroed();
    let mut tray_client: RECT = std::mem::zeroed();
    if GetWindowRect(shell_tray, &mut tray_screen) == 0
        || GetClientRect(shell_tray, &mut tray_client) == 0
    {
        return None;
    }
    let tw = (tray_client.right - tray_client.left).max(1);
    let th = (tray_client.bottom - tray_client.top).max(1);
    // Only embed on horizontal taskbars
    if tw <= th || tw < 260 {
        return None;
    }

    let dpi = GetDpiForWindow(shell_tray);
    let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };

    let w = ((PILL_WIDTH_LOGICAL * scale).round() as i32).clamp(130, (tw / 3).max(130));
    let h = ((PILL_HEIGHT_LOGICAL * scale).round() as i32).clamp(20, (th - 6).max(20));
    let y = ((th - h) / 2).max(2);
    let offset_px = (offset_x_logical as f32 * scale).round() as i32;

    let base_x = if dock_left {
        (10.0 * scale).round() as i32
    } else {
        // Dock cleanly immediately to the left of Windows system tray (`TrayNotifyWnd`)
        let notify_cls = to_wide_null("TrayNotifyWnd");
        let notify = FindWindowExW(shell_tray, null_mut(), notify_cls.as_ptr(), null());
        let mut notify_left_rel: Option<i32> = None;
        if !notify.is_null() {
            let mut nr: RECT = std::mem::zeroed();
            if GetWindowRect(notify, &mut nr) != 0 && (nr.right - nr.left) >= 48 {
                let rel = nr.left - tray_screen.left;
                if rel > w + 16 && rel < tw {
                    notify_left_rel = Some(rel);
                }
            }
        }
        let anchor_right = notify_left_rel.unwrap_or_else(|| tw - (236.0 * scale).round() as i32);
        anchor_right - w - (8.0 * scale).round() as i32
    };

    let x = (base_x + offset_px).clamp(4, (tw - w - 4).max(4));
    Some((x, y, w, h))
}

/// Applies the Win11-required ordering: `SetParent(hwnd, shell_tray)` first, then `WS_EX_LAYERED`
/// and `SetLayeredWindowAttributes(..., 255, LWA_ALPHA)` so DWM composites above XAML taskbar and
/// forwards all mouse events cleanly.
unsafe fn attach_to_shell_tray_and_enable_layering(hwnd: HWND, shell_tray: HWND) {
    // 1. Switch style from WS_POPUP -> WS_CHILD before/during SetParent
    let mut style = GetWindowLongPtrW(hwnd, GWL_STYLE);
    style &= !(WS_POPUP as isize);
    style |= (WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS) as isize;
    SetWindowLongPtrW(hwnd, GWL_STYLE, style);

    // 2. Reparent into Shell_TrayWnd FIRST
    let prev = SetParent(hwnd, shell_tray);
    if prev.is_null() && GetParent(hwnd) != shell_tray {
        tracing::warn!(
            "SetParent(taskbar_pill, Shell_TrayWnd) failed (err={})",
            GetLastError()
        );
    }

    // 3. Apply WS_EX_LAYERED AFTER SetParent (mandatory on Win11 for visibility + mouse input!)
    let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    ex_style |= (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
    if SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) == 0 {
        tracing::warn!(
            "SetLayeredWindowAttributes(taskbar_pill) failed (err={})",
            GetLastError()
        );
    }
}

/// Must be called on the Win32 tray thread! Creates, updates, re-attaches, or destroys the
/// native `WS_CHILD` capsule window inside `Shell_TrayWnd`.
pub unsafe fn sync_embedded_pill_on_tray_thread() {
    let Some(state) = current_state() else {
        return;
    };

    if !state.enabled {
        destroy_embedded_pill_on_tray_thread();
        return;
    }

    let shell_tray = find_shell_tray_hwnd();
    if shell_tray.is_null() {
        return;
    }
    if windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible(shell_tray) == 0 {
        return;
    }

    let Some((x, y, w, h)) = compute_embedded_rect(shell_tray, state.dock_left, state.offset_x)
    else {
        return;
    };

    let hinstance = GetModuleHandleW(null());
    let cls_w = to_wide_null(PILL_CLASS_NAME);
    if !PILL_CLASS_REGISTERED.swap(true, Ordering::SeqCst) {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pill_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls_w.as_ptr(),
        };
        RegisterClassW(&wc);
    }

    let mut hwnd = PILL_HWND.load(Ordering::SeqCst) as HWND;
    if !hwnd.is_null() && IsWindow(hwnd) == 0 {
        PILL_HWND.store(0, Ordering::SeqCst);
        hwnd = null_mut();
    }

    let mut needs_attach = false;
    if hwnd.is_null() {
        let title_w = to_wide_null("DeskDoTaskbarPill");
        // Create top-level WS_POPUP first (NO WS_EX_LAYERED yet), then reparent + layer in exact Win11 order!
        hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cls_w.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP | WS_CLIPSIBLINGS,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            tracing::warn!(
                "CreateWindowExW(DeskDoTaskbarPill) failed (err={})",
                GetLastError()
            );
            return;
        }
        PILL_HWND.store(hwnd as usize, Ordering::SeqCst);
        needs_attach = true;
        tracing::info!(
            "Created embedded taskbar pill hwnd={:?} rect=({x},{y},{w}x{h})",
            hwnd
        );
    } else if GetParent(hwnd) != shell_tray {
        needs_attach = true;
    }

    if needs_attach {
        attach_to_shell_tray_and_enable_layering(hwnd, shell_tray);
        if let Ok(mut g) = LAST_LAYOUT
            .get_or_init(|| Mutex::new((0, 0, 0, 0, 0)))
            .lock()
        {
            *g = (0, 0, 0, 0, 0);
        }
    }

    let layout_key = (shell_tray as usize, x, y, w, h);
    let mut layout_changed = false;
    if let Ok(mut g) = LAST_LAYOUT
        .get_or_init(|| Mutex::new((0, 0, 0, 0, 0)))
        .lock()
    {
        if *g != layout_key {
            *g = layout_key;
            layout_changed = true;
        }
    }

    if layout_changed {
        SetWindowPos(
            hwnd,
            HWND_TOP,
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, h, h);
        if !rgn.is_null() && SetWindowRgn(hwnd, rgn, 1) == 0 {
            DeleteObject(rgn);
        }
    } else if !GetWindow(hwnd, GW_HWNDPREV).is_null() {
        // Keep pill above Win11's DesktopWindowContentBridge if Explorer re-ordered children
        SetWindowPos(
            hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }

    if needs_attach || layout_changed || PILL_PAINT_DIRTY.swap(false, Ordering::AcqRel) {
        let _ = InvalidateRect(hwnd, null(), 0);
    }
}

pub unsafe fn destroy_embedded_pill_on_tray_thread() {
    let raw = PILL_HWND.swap(0, Ordering::SeqCst);
    if raw != 0 {
        let hwnd = raw as HWND;
        if IsWindow(hwnd) != 0 {
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = SetParent(hwnd, null_mut());
            let _ = DestroyWindow(hwnd);
        }
    }
    PILL_HOVERED.store(false, Ordering::Relaxed);
}

unsafe fn show_pill_context_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let (dock_left, is_zh) = current_state()
        .map(|s| (s.dock_left, s.is_zh))
        .unwrap_or((false, true));
    let add_item = |id: usize, label: &str| {
        let w = to_wide_null(label);
        AppendMenuW(menu, MF_STRING, id, w.as_ptr());
    };
    add_item(
        PILL_MENU_OPEN_FLYOUT,
        if is_zh {
            "展开日历与待办面板"
        } else {
            "Open Calendar & Tasks Flyout"
        },
    );
    add_item(
        PILL_MENU_NEXT_SLIDE,
        if is_zh { "切换到下一条" } else { "Next Item" },
    );
    add_item(
        PILL_MENU_TOGGLE_DOCK,
        match (dock_left, is_zh) {
            (true, true) => "移动到系统托盘左侧",
            (false, true) => "移动到任务栏左侧",
            (true, false) => "Dock Left of System Tray",
            (false, false) => "Dock at Left of Taskbar",
        },
    );
    add_item(
        PILL_MENU_OPEN_MAIN,
        if is_zh {
            "打开 DeskDo 主窗口"
        } else {
            "Open DeskDo Main Window"
        },
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    add_item(
        PILL_MENU_HIDE,
        if is_zh {
            "关闭内嵌任务栏胶囊"
        } else {
            "Hide Embedded Taskbar Pill"
        },
    );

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

unsafe fn paint_embedded_pill(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    if hdc.is_null() {
        return;
    }

    let mut rc: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut rc);
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);

    let state = current_state().unwrap_or(EmbeddedTaskbarState {
        enabled: true,
        dock_left: false,
        offset_x: 0,
        is_dark: true,
        is_zh: true,
        dot_rgb: (16, 185, 129),
        text: "DeskDo".to_string(),
        bg_rgb: (32, 36, 44),
        border_rgb: (56, 62, 74),
        text_rgb: (238, 242, 248),
    });

    // Double-buffered GDI paint for 100% flicker-free rendering
    let mem_dc = CreateCompatibleDC(hdc);
    let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
    let old_bmp = SelectObject(mem_dc, mem_bmp);

    let hovered = PILL_HOVERED.load(Ordering::Relaxed);
    let bg_rgb = if hovered {
        brighten(state.bg_rgb, if state.is_dark { 14 } else { -10 })
    } else {
        state.bg_rgb
    };
    let bg_brush = CreateSolidBrush(rgb_to_colorref(bg_rgb));
    let border_pen = CreatePen(PS_SOLID, 1, rgb_to_colorref(state.border_rgb));
    let old_brush = SelectObject(mem_dc, bg_brush);
    let old_pen = SelectObject(mem_dc, border_pen);
    RoundRect(mem_dc, 0, 0, w, h, h, h);

    // Status indicator dot on the left
    let dpi = GetDpiForWindow(hwnd);
    let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
    let dot_r = (4.0 * scale).round() as i32;
    let dot_cx = (13.0 * scale).round() as i32;
    let dot_cy = h / 2;
    let dot_brush = CreateSolidBrush(rgb_to_colorref(state.dot_rgb));
    let dot_pen = CreatePen(PS_SOLID, 1, rgb_to_colorref(state.dot_rgb));
    SelectObject(mem_dc, dot_brush);
    SelectObject(mem_dc, dot_pen);
    Ellipse(
        mem_dc,
        dot_cx - dot_r,
        dot_cy - dot_r,
        dot_cx + dot_r,
        dot_cy + dot_r,
    );

    // Crisp ClearType text (vertically centered, single-line ellipsis)
    let font_h = -((12.0 * scale).round() as i32).max(11);
    let face = to_wide_null("Microsoft YaHei UI");
    let hfont = CreateFontW(
        font_h,
        0,
        0,
        0,
        FW_MEDIUM as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        VARIABLE_PITCH as u32,
        face.as_ptr(),
    );
    let old_font = SelectObject(mem_dc, hfont);
    SetBkMode(mem_dc, TRANSPARENT as i32);
    SetTextColor(mem_dc, rgb_to_colorref(state.text_rgb));

    let mut text_rc = RECT {
        left: dot_cx + dot_r + (7.0 * scale).round() as i32,
        top: 0,
        right: w - (10.0 * scale).round() as i32,
        bottom: h,
    };
    let mut text_w: Vec<u16> = state.text.encode_utf16().collect();
    if !text_w.is_empty() {
        DrawTextW(
            mem_dc,
            text_w.as_mut_ptr(),
            text_w.len() as i32,
            &mut text_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }

    BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);

    // Clean up every GDI object (0 handle leaks)
    SelectObject(mem_dc, old_font);
    SelectObject(mem_dc, old_brush);
    SelectObject(mem_dc, old_pen);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(hfont);
    DeleteObject(dot_brush);
    DeleteObject(dot_pen);
    DeleteObject(bg_brush);
    DeleteObject(border_pen);
    DeleteObject(mem_bmp);
    DeleteDC(mem_dc);

    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn pill_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_GETOBJECT => 0,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_PAINT => {
            paint_embedded_pill(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            if !PILL_HOVERED.swap(true, Ordering::Relaxed) {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                let _ = InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            if PILL_HOVERED.swap(false, Ordering::Relaxed) {
                let _ = InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => 0,
        WM_LBUTTONUP => {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            tracing::info!("Embedded taskbar pill left-clicked");
            emit_event(PlatformEvent::TaskbarCapsuleClicked);
            0
        }
        WM_MBUTTONUP => {
            emit_event(PlatformEvent::TaskbarCapsuleNextSlide);
            0
        }
        WM_RBUTTONUP => {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            show_pill_context_menu(hwnd);
            0
        }
        WM_COMMAND => {
            match wparam & 0xFFFF {
                PILL_MENU_OPEN_FLYOUT => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    emit_event(PlatformEvent::TaskbarCapsuleClicked);
                }
                PILL_MENU_NEXT_SLIDE => emit_event(PlatformEvent::TaskbarCapsuleNextSlide),
                PILL_MENU_TOGGLE_DOCK => emit_event(PlatformEvent::TaskbarCapsuleToggleDock),
                PILL_MENU_OPEN_MAIN => {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                    let _ = restore_and_focus_main_window();
                    emit_event(PlatformEvent::TrayOpenMain);
                }
                PILL_MENU_HIDE => emit_event(PlatformEvent::TaskbarCapsuleHide),
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
