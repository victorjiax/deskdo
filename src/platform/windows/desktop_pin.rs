use super::to_wide_null;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos,
    GWLP_HWNDPARENT, GWL_EXSTYLE, HWND_BOTTOM, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT,
};

/// Locate the desktop shell window (`SHELLDLL_DefView`'s parent — either `Progman`
/// or a top-level `WorkerW`). Setting the widget's owner (`GWLP_HWNDPARENT`) to this
/// desktop host keeps the widget visible when the user presses `Win+D` (Show Desktop)
/// while keeping it below all regular application windows.
unsafe fn find_desktop_host_hwnd() -> HWND {
    let progman_cls = to_wide_null("Progman");
    let progman = FindWindowW(progman_cls.as_ptr(), null());
    let defview_cls = to_wide_null("SHELLDLL_DefView");

    if !progman.is_null() {
        let defview = FindWindowExW(progman, null_mut(), defview_cls.as_ptr(), null());
        if !defview.is_null() {
            return progman;
        }
    }

    // Search top-level WorkerW windows for the one containing SHELLDLL_DefView
    struct SearchCtx {
        defview_cls: Vec<u16>,
        found: HWND,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut SearchCtx);
        let child = FindWindowExW(hwnd, null_mut(), ctx.defview_cls.as_ptr(), null());
        if !child.is_null() {
            ctx.found = hwnd;
            return 0; // stop enumeration
        }
        1
    }

    let mut ctx = SearchCtx {
        defview_cls,
        found: null_mut(),
    };
    EnumWindows(Some(enum_proc), (&mut ctx as *mut SearchCtx) as LPARAM);

    if !ctx.found.is_null() {
        ctx.found
    } else {
        progman
    }
}

unsafe fn find_widget_hwnd(window_title: &str) -> HWND {
    let title_w = to_wide_null(window_title);
    FindWindowW(null(), title_w.as_ptr())
}

/// Applies DeskCal-style Windows desktop widget styles:
/// - Hides from Taskbar and Alt+Tab (`WS_EX_TOOLWINDOW`, removes `WS_EX_APPWINDOW`)
/// - Rounded corners via DWM (`DWMWCP_ROUND`)
/// - Optional click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT`)
/// - Desktop layer pinning (`GWLP_HWNDPARENT` -> desktop host + `HWND_BOTTOM`)
pub fn apply_desktop_widget_window_style(
    window_title: &str,
    pin_to_desktop: bool,
    click_through: bool,
) -> bool {
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return false;
        }

        // 1. Update extended styles: tool window, hide from taskbar, optional click-through
        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex_style |= (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
        ex_style &= !(WS_EX_APPWINDOW as isize);

        if click_through {
            ex_style |= (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
        } else {
            ex_style &= !(WS_EX_TRANSPARENT as isize);
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);

        // 2. Request Windows 11 rounded corners via DWM
        let pref = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        // 3. Pin behind normal windows and survive Win+D
        if pin_to_desktop {
            let desktop_host = find_desktop_host_hwnd();
            if !desktop_host.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, desktop_host as isize);
            }
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        } else {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        true
    }
}

/// Lightweight watchdog called periodically from the Win32 timer thread so the widget
/// stays cleanly at the bottom of the Z-order and remains visible after `Win+D`.
pub fn ensure_widget_survives_show_desktop(window_title: &str, pin_to_desktop: bool) {
    if !pin_to_desktop {
        return;
    }
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return;
        }
        SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Hints Windows to trim one-time startup/initialization pages (e.g. OpenGL shader compile
/// and font parsing temporaries) from the process working set to keep Task Manager RAM tiny.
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
