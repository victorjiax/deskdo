use super::to_wide_null;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWLP_HWNDPARENT, GWL_EXSTYLE, GW_HWNDNEXT, HWND_BOTTOM,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

unsafe fn find_widget_hwnd(window_title: &str) -> HWND {
    let title_w = to_wide_null(window_title);
    FindWindowW(null(), title_w.as_ptr())
}

unsafe fn is_shell_or_desktop_host(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if len <= 0 {
        return true;
    }
    let class_name = String::from_utf16_lossy(&buf[..len as usize]);
    matches!(
        class_name.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "EdgeUiInputTopWndClass"
            | "NativeHWNDHost"
            | "DummyDWMListenerWindow"
            | "ForegroundStaging"
            | "Windows.UI.Core.CoreWindow"
            | "Internet Explorer_Hidden"
    )
}

unsafe fn is_cloaked_uwp_window(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        std::mem::size_of::<u32>() as u32,
    );
    hr == 0 && cloaked != 0
}

/// Applies flicker-free Windows desktop widget styles:
/// - `WS_EX_TOOLWINDOW` + removes `WS_EX_APPWINDOW` (hides from Taskbar and Alt+Tab)
/// - Explicitly clears `WS_EX_NOACTIVATE` and keeps `GWLP_HWNDPARENT = 0` (NO cross-process
///   Progman reparenting!) so mouse clicks, buttons, TextEdit typing, and Chinese IME work 100%.
/// - Applies Windows 11 DWM rounded corners (`DWMWCP_ROUND`).
/// - Sends to `HWND_BOTTOM` ONCE on setup when `pin_to_desktop` is enabled.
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
        ex_style &= !(WS_EX_NOACTIVATE as isize);

        if click_through {
            ex_style |= (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
        } else {
            ex_style &= !(WS_EX_TRANSPARENT as isize);
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);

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
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
        } else {
            (
                null_mut(),
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            )
        };
        SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, flags);

        true
    }
}

/// Flicker-free desktop-layer watchdog:
/// - If `Win+D` minimized the widget (`IsIconic(hwnd) != 0`), restores it without stealing focus.
/// - While the user is actively interacting with the widget (`GetForegroundWindow() == hwnd`),
///   does NOTHING so clicks, buttons, and typing are never interrupted.
/// - Only calls `SetWindowPos(HWND_BOTTOM)` if a genuine, visible, uncloaked, titled, non-shell
///   window from ANOTHER process is currently behind `hwnd`. Desktop wallpaper hosts (`Progman`,
///   `WorkerW`), cloaked Windows 11 UWP windows, and our own process's windows are skipped —
///   completely eliminating periodic DWM recomposition flicker!
pub fn ensure_widget_survives_show_desktop(window_title: &str, pin_to_desktop: bool) {
    if !pin_to_desktop {
        return;
    }
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return;
        }

        // Restore cleanly if Win+D minimized the widget
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            return;
        }

        // Never push behind while user is interacting/typing inside this widget
        if GetForegroundWindow() == hwnd {
            return;
        }

        let my_pid = GetCurrentProcessId();
        let mut next = GetWindow(hwnd, GW_HWNDNEXT);
        let mut real_app_below = false;
        let mut hops = 0;
        while !next.is_null() && hops < 128 {
            hops += 1;
            if IsWindowVisible(next) != 0 && IsIconic(next) == 0 {
                let mut pid = 0u32;
                GetWindowThreadProcessId(next, &mut pid);
                if pid != 0 && pid != my_pid {
                    let ex = GetWindowLongPtrW(next, GWL_EXSTYLE);
                    let is_tool_or_noact = (ex & ((WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize)) != 0;
                    if !is_tool_or_noact
                        && GetWindowTextLengthW(next) > 0
                        && !is_shell_or_desktop_host(next)
                        && !is_cloaked_uwp_window(next)
                    {
                        let mut rc = RECT {
                            left: 0,
                            top: 0,
                            right: 0,
                            bottom: 0,
                        };
                        if GetWindowRect(next, &mut rc) != 0
                            && (rc.right - rc.left) > 16
                            && (rc.bottom - rc.top) > 16
                        {
                            real_app_below = true;
                            break;
                        }
                    }
                }
            }
            next = GetWindow(next, GW_HWNDNEXT);
        }

        if real_app_below {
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
