use super::to_wide_null;
use crate::platform::{widget_transparent_colorkey_rgb, MAIN_WINDOW_TITLE};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetWindowLongPtrW, GetWindowRect, IsIconic,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, GWLP_HWNDPARENT,
    GWL_EXSTYLE, HWND_BOTTOM, LWA_ALPHA, LWA_COLORKEY, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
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

/// Applies native hardware-accelerated DWM transparency to the DeskDo main window
/// (`0.20` translucent .. `1.0` completely opaque). When `>= 0.995`, removes `WS_EX_LAYERED`
/// so standard opaque rendering has zero compositor overhead.
pub fn apply_main_window_opacity(opacity: f32) -> bool {
    unsafe {
        let hwnd = find_widget_hwnd(MAIN_WINDOW_TITLE);
        if hwnd.is_null() {
            return false;
        }
        let clamped = opacity.clamp(0.20, 1.0);
        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if clamped >= 0.995 {
            if (ex_style & (WS_EX_LAYERED as isize)) != 0 {
                ex_style &= !(WS_EX_LAYERED as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
            }
        } else {
            if (ex_style & (WS_EX_LAYERED as isize)) == 0 {
                ex_style |= WS_EX_LAYERED as isize;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
            }
            let alpha = (clamped * 255.0).round() as u8;
            let _ = SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
        }
        true
    }
}

/// Applies 100% flicker-free Windows desktop widget styles with full `0%`–`100%` opacity:
/// - `opacity <= 0.02`: Pure Transparent Backdrop Mode via hardware `LWA_COLORKEY` (punches out ONLY
///   the theme-matched backdrop to 100% transparent while keeping all text, dates & tasks crisp and
///   100% opaque — zero OpenGL/WGL alpha-buffer flicker!).
/// - `0.02 < opacity <= 1.0`: Smooth hardware DWM translucency via `LWA_ALPHA` (`5%` .. `100%`).
pub fn apply_desktop_widget_window_style(
    window_title: &str,
    pin_to_desktop: bool,
    click_through: bool,
    opacity: f32,
    is_dark: bool,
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

        let clamped = opacity.clamp(0.0, 1.0);
        if clamped <= 0.02 {
            let (r, g, b) = widget_transparent_colorkey_rgb(is_dark);
            let colorref = (r as u32) | ((g as u32) << 8) | ((b as u32) << 16);
            let _ = SetLayeredWindowAttributes(hwnd, colorref, 255, LWA_COLORKEY | LWA_ALPHA);
        } else {
            let alpha = (clamped.clamp(0.06, 1.0) * 255.0).round() as u8;
            let _ = SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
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
