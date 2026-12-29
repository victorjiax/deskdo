use super::to_wide_null;
use crate::config::{MAIN_WINDOW_OPACITY_MIN, WIDGET_OPACITY_MIN};
use crate::platform::MAIN_WINDOW_TITLE;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE,
};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetWindowLongPtrW, GetWindowRect, IsIconic,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, GWLP_HWNDPARENT,
    GWL_EXSTYLE, HWND_BOTTOM, LWA_ALPHA, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// Enables Per-Monitor V2 DPI awareness before any Win32 window is created so Windows 10/11
/// NEVER bitmap-stretches DeskDo at 125%/150%/175%/200% scaling.
pub fn init_high_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

unsafe fn find_widget_hwnd(window_title: &str) -> HWND {
    let title_w = to_wide_null(window_title);
    FindWindowW(null(), title_w.as_ptr())
}

unsafe fn refresh_layered_frame(hwnd: HWND) {
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN,
    );
}

/// Applies safe hardware-accelerated DWM transparency to the DeskDo main window
/// (`MAIN_WINDOW_OPACITY_MIN` = `0.50` .. `1.0` opaque).
/// - Guards against interfering while the window is cloaked to tray.
/// - Issues `SWP_FRAMECHANGED` + `RedrawWindow` whenever `WS_EX_LAYERED` is toggled so DWM
///   immediately composites the WGL surface instead of leaving an invisible layered frame.
/// - Automatically rolls back `WS_EX_LAYERED` if `SetLayeredWindowAttributes` ever fails.
pub fn apply_main_window_opacity(opacity: f32) -> bool {
    if super::tray::is_main_window_cloaked() {
        return false;
    }
    unsafe {
        let hwnd = find_widget_hwnd(MAIN_WINDOW_TITLE);
        if hwnd.is_null() {
            return false;
        }
        let clamped = if opacity.is_finite() {
            opacity.clamp(MAIN_WINDOW_OPACITY_MIN, 1.0)
        } else {
            1.0
        };
        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let had_layered = (ex_style & (WS_EX_LAYERED as isize)) != 0;

        if clamped >= 0.995 {
            if had_layered {
                let _ = SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                ex_style &= !(WS_EX_LAYERED as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
                refresh_layered_frame(hwnd);
            }
        } else {
            let alpha = (clamped * 255.0).round().clamp(128.0, 255.0) as u8;
            if !had_layered {
                ex_style |= WS_EX_LAYERED as isize;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
            }
            if SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA) == 0 {
                // Roll back WS_EX_LAYERED immediately so the window can NEVER turn invisible
                ex_style &= !(WS_EX_LAYERED as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
                refresh_layered_frame(hwnd);
                return false;
            }
            if !had_layered {
                refresh_layered_frame(hwnd);
            }
        }
        true
    }
}

/// Applies 100% flicker-free Windows desktop widget styles with safe DWM translucency
/// (`WIDGET_OPACITY_MIN` = `0.30` .. `1.0` opaque) using pure `LWA_ALPHA` (never `LWA_COLORKEY`,
/// which turns hardware WGL OpenGL windows invisible on Windows 10/11 DWM).
pub fn apply_desktop_widget_window_style(
    window_title: &str,
    pin_to_desktop: bool,
    click_through: bool,
    opacity: f32,
    _is_dark: bool,
) -> bool {
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return false;
        }

        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex_style |= (WS_EX_TOOLWINDOW | WS_EX_LAYERED) as isize;
        ex_style &= !(WS_EX_APPWINDOW as isize);
        ex_style &= !(WS_EX_NOACTIVATE as isize);

        if click_through {
            ex_style |= WS_EX_TRANSPARENT as isize;
        } else {
            ex_style &= !(WS_EX_TRANSPARENT as isize);
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);

        let clamped = if opacity.is_finite() {
            opacity.clamp(WIDGET_OPACITY_MIN, 1.0)
        } else {
            0.90
        };
        let alpha = (clamped * 255.0).round().clamp(77.0, 255.0) as u8;
        if SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA) == 0 {
            ex_style &= !(WS_EX_LAYERED as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
        }

        // Keep window unowned so explorer.exe never breaks our input/IME queue or causes flicker.
        SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);

        let pref = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let (insert_after, flags) = if pin_to_desktop {
            (
                HWND_BOTTOM,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS,
            )
        } else {
            (
                null_mut(),
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOACTIVATE
                    | SWP_NOZORDER
                    | SWP_FRAMECHANGED
                    | SWP_ASYNCWINDOWPOS,
            )
        };
        SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, flags);

        true
    }
}

/// Captures the starting physical screen cursor & window top-left position for silky-smooth,
/// DPI-exact Win32 widget dragging.
///
/// Bypasses `egui-winit`'s `if window.has_focus()` drop and `winit 0.30`'s stuck `guard.dragging`
/// bug where clicking a drag area without entering `WM_EXITSIZEMOVE` permanently disables dragging.
pub fn begin_widget_drag_anchor(window_title: &str) -> Option<(i32, i32, i32, i32)> {
    unsafe {
        if (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) == 0 {
            return None;
        }
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return None;
        }
        let mut cursor: POINT = std::mem::zeroed();
        let mut rect: RECT = std::mem::zeroed();
        if GetCursorPos(&mut cursor) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
        Some((cursor.x, cursor.y, rect.left, rect.top))
    }
}

/// Updates the widget window position in physical screen coordinates while the left mouse button
/// remains held. Returns `false` as soon as the mouse button is released so dragging never sticks.
pub fn update_widget_drag_anchor(
    window_title: &str,
    start_cx: i32,
    start_cy: i32,
    start_wx: i32,
    start_wy: i32,
) -> bool {
    unsafe {
        if (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) == 0 {
            return false;
        }
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return false;
        }
        let mut cursor: POINT = std::mem::zeroed();
        if GetCursorPos(&mut cursor) == 0 {
            return false;
        }
        let nx = start_wx + (cursor.x - start_cx);
        let ny = start_wy + (cursor.y - start_cy);
        SetWindowPos(
            hwnd,
            null_mut(),
            nx,
            ny,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        true
    }
}

/// Flicker-free & deadlock-free Win+D recovery watchdog (runs on the background tray thread).
/// Uses `ShowWindowAsync` and `SWP_ASYNCWINDOWPOS` so it NEVER blocks on the UI thread!
pub fn ensure_widget_survives_show_desktop(window_title: &str, pin_to_desktop: bool) {
    if !pin_to_desktop {
        return;
    }
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return;
        }

        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

pub fn trim_process_working_set() {
    unsafe {
        let proc = windows_sys::Win32::System::Threading::GetCurrentProcess();
        let _ = windows_sys::Win32::System::Memory::SetProcessWorkingSetSizeEx(
            proc,
            usize::MAX,
            usize::MAX,
            0,
        );
    }
}
