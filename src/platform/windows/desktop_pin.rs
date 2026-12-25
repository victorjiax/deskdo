use super::to_wide_null;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetForegroundWindow, GetWindowLongPtrW,
    SetWindowLongPtrW, SetWindowPos, GWLP_HWNDPARENT, GWL_EXSTYLE, HWND_BOTTOM, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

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

    struct SearchCtx {
        defview_cls: Vec<u16>,
        found: HWND,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut SearchCtx);
        let child = FindWindowExW(hwnd, null_mut(), ctx.defview_cls.as_ptr(), null());
        if !child.is_null() {
            ctx.found = hwnd;
            return 0;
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
/// - **Removes `WS_EX_NOACTIVATE`** so clicking inside the widget's task input box properly
///   receives keyboard focus and Chinese IME input!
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

        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex_style |= WS_EX_TOOLWINDOW as isize;
        ex_style &= !(WS_EX_APPWINDOW as isize);
        // Critical: do NOT set WS_EX_NOACTIVATE, otherwise TextEdit cannot accept typing/IME!
        ex_style &= !(WS_EX_NOACTIVATE as isize);

        if click_through {
            ex_style |= (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
        } else {
            ex_style &= !(WS_EX_TRANSPARENT as isize);
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);

        let pref = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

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

/// Keeps the widget at the bottom of the Z-order and visible after `Win+D`,
/// while pausing Z-order pushing while the user is actively typing in the widget!
pub fn ensure_widget_survives_show_desktop(window_title: &str, pin_to_desktop: bool) {
    if !pin_to_desktop {
        return;
    }
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return;
        }
        // Do not push behind while user has clicked the widget to type a task
        if GetForegroundWindow() == hwnd {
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
