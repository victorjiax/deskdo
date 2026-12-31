use super::to_wide_null;
use crate::config::{MAIN_WINDOW_OPACITY_MIN, WIDGET_OPACITY_MIN};
use crate::platform::MAIN_WINDOW_TITLE;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, DeleteObject, RedrawWindow, SetWindowRgn, RDW_ALLCHILDREN, RDW_ERASE,
    RDW_FRAME, RDW_INVALIDATE,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, VK_LBUTTON, VK_MENU,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetCursorPos, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible,
    SendMessageW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync,
    SystemParametersInfoW, GWLP_HWNDPARENT, GWL_EXSTYLE, HTCAPTION, HWND_BOTTOM, HWND_TOPMOST,
    LWA_ALPHA, SPI_GETWORKAREA, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE, WM_NCLBUTTONDOWN, WS_EX_APPWINDOW, WS_EX_LAYERED,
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

/// Applies Win11 immersive dark/light titlebar + matching caption background color + rounded corners
/// to the main DeskDo window (0 KB RAM overhead, fails silently on older Win10 builds).
pub fn apply_main_window_chrome(is_dark: bool, bg_rgb: (u8, u8, u8)) -> bool {
    if super::tray::is_main_window_cloaked() {
        return false;
    }
    unsafe {
        let hwnd = find_widget_hwnd(MAIN_WINDOW_TITLE);
        if hwnd.is_null() {
            return false;
        }
        let dark_val: i32 = if is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        // Win32 COLORREF is 0x00BBGGRR
        let colorref: u32 =
            ((bg_rgb.2 as u32) << 16) | ((bg_rgb.1 as u32) << 8) | (bg_rgb.0 as u32);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR as u32,
            (&colorref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let pref = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        true
    }
}

/// Clips a borderless Win32 window to a true DPI-scaled rounded rectangle using `CreateRoundRectRgn`
/// and `SetWindowRgn` so desktop widgets & flyouts never display square corners on Win10/11.
/// Uses 0 KB extra RAM. Safe to call whenever widget dimensions change.
pub fn apply_window_round_region(window_title: &str, corner_radius_logical: f32) -> bool {
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return false;
        }
        apply_hwnd_round_region(hwnd, corner_radius_logical)
    }
}

unsafe fn apply_hwnd_round_region(hwnd: HWND, corner_radius_logical: f32) -> bool {
    let mut rect: RECT = std::mem::zeroed();
    if GetWindowRect(hwnd, &mut rect) == 0 {
        return false;
    }
    let w = (rect.right - rect.left).max(1);
    let h = (rect.bottom - rect.top).max(1);
    let dpi = GetDpiForWindow(hwnd);
    let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
    let diameter = ((corner_radius_logical * scale * 2.0).round() as i32).clamp(8, w.min(h));
    let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, diameter, diameter);
    if rgn.is_null() {
        return false;
    }
    if SetWindowRgn(hwnd, rgn, 1) == 0 {
        DeleteObject(rgn);
        return false;
    }
    // Ownership of `rgn` transferred to Windows upon successful SetWindowRgn
    true
}

/// Returns the primary monitor work area `(left, top, width, height)` in logical pixels
/// (excluding the Windows taskbar) so the Taskbar Calendar Flyout anchors cleanly above the clock.
pub fn primary_work_area_logical() -> Option<(f32, f32, f32, f32)> {
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            (&mut rect as *mut RECT).cast(),
            0,
        ) == 0
        {
            return None;
        }
        let dpi = GetDpiForSystem();
        let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
        Some((
            rect.left as f32 / scale,
            rect.top as f32 / scale,
            (rect.right - rect.left) as f32 / scale,
            (rect.bottom - rect.top) as f32 / scale,
        ))
    }
}

/// Initiates native Win32 caption dragging (`ReleaseCapture` + `WM_NCLBUTTONDOWN`/`HTCAPTION`)
/// for DeskDo's frameless unified top bar, preserving full Windows 11 Aero Snap and smooth drag.
pub fn begin_main_window_native_drag() -> bool {
    if super::tray::is_main_window_cloaked() {
        return false;
    }
    unsafe {
        let hwnd = find_widget_hwnd(MAIN_WINDOW_TITLE);
        if hwnd.is_null() {
            return false;
        }
        let _ = ReleaseCapture();
        let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
        true
    }
}

/// Applies Win11 floating rounded topmost tool-window styling to the Taskbar Calendar Flyout.
pub fn apply_flyout_window_style(window_title: &str, is_dark: bool, corner_radius: f32) -> bool {
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return false;
        }
        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        ex_style |= WS_EX_TOOLWINDOW as isize;
        ex_style &= !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);

        let dark_val: i32 = if is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let pref = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = apply_hwnd_round_region(hwnd, corner_radius);

        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS,
        );
        let _ = windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
        true
    }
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
/// (`WIDGET_OPACITY_MIN` = `0.30` .. `1.0` opaque) and true `20px` Win32 rounded clipping
/// using pure `LWA_ALPHA` (never `LWA_COLORKEY`).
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
        // Apply true DPI-scaled rounded clipping so corners are smooth arcs on Win10 & Win11!
        let _ = apply_hwnd_round_region(hwnd, 20.0);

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
/// remains held, with optional zero-RAM magnetic snap to the peer desktop widget & screen margins.
/// Holding `Alt` temporarily bypasses snapping for pixel-free placement.
pub fn update_widget_drag_anchor(
    window_title: &str,
    other_window_title: Option<&str>,
    snap_enabled: bool,
    start_cx: i32,
    start_cy: i32,
    start_wx: i32,
    start_wy: i32,
) -> crate::platform::SnapFeedback {
    use crate::platform::{compute_magnetic_widget_snap, SnapFeedback};

    unsafe {
        if (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) == 0 {
            return SnapFeedback::default();
        }
        let hwnd = find_widget_hwnd(window_title);
        if hwnd.is_null() {
            return SnapFeedback::default();
        }
        let mut cursor: POINT = std::mem::zeroed();
        let mut cur_rect: RECT = std::mem::zeroed();
        if GetCursorPos(&mut cursor) == 0 || GetWindowRect(hwnd, &mut cur_rect) == 0 {
            return SnapFeedback::default();
        }
        let mut nx = start_wx + (cursor.x - start_cx);
        let mut ny = start_wy + (cursor.y - start_cy);
        let w = (cur_rect.right - cur_rect.left).max(1);
        let h = (cur_rect.bottom - cur_rect.top).max(1);

        let alt_held = (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
        let mut fb = SnapFeedback {
            active: true,
            snap_x_edge: 0,
            snap_y_edge: 0,
            snapped_to_other_widget: false,
            alt_bypassed: alt_held,
        };

        if snap_enabled && !alt_held {
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
            let threshold = (14.0 * scale).round() as i32;
            let gap = (12.0 * scale).round() as i32;

            let other_rect = other_window_title.and_then(|title| {
                let oh = find_widget_hwnd(title);
                if oh.is_null() || IsWindowVisible(oh) == 0 || IsIconic(oh) != 0 {
                    return None;
                }
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(oh, &mut r) == 0 || r.left <= -10_000 || r.top <= -10_000 {
                    return None;
                }
                Some((r.left, r.top, r.right, r.bottom))
            });

            let mut wa: RECT = std::mem::zeroed();
            let work_area = if SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                (&mut wa as *mut RECT).cast(),
                0,
            ) != 0
            {
                Some((wa.left, wa.top, wa.right, wa.bottom))
            } else {
                None
            };

            let (sx, sy, ex, ey, snapped_other) =
                compute_magnetic_widget_snap(nx, ny, w, h, other_rect, work_area, threshold, gap);
            nx = sx;
            ny = sy;
            fb.snap_x_edge = ex;
            fb.snap_y_edge = ey;
            fb.snapped_to_other_widget = snapped_other;
        }

        SetWindowPos(
            hwnd,
            null_mut(),
            nx,
            ny,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        fb
    }
}

/// Aligns `window_title`'s top edge and height to match `peer_window_title` (clamped to
/// `min_height_logical`), giving users 1-click dual-widget alignment from the ephemeral resize HUD.
pub fn match_widget_height_to_peer(
    window_title: &str,
    peer_window_title: &str,
    min_height_logical: f32,
) -> bool {
    unsafe {
        let hwnd = find_widget_hwnd(window_title);
        let peer = find_widget_hwnd(peer_window_title);
        if hwnd.is_null() || peer.is_null() || IsWindowVisible(peer) == 0 || IsIconic(peer) != 0 {
            return false;
        }
        let mut cur: RECT = std::mem::zeroed();
        let mut pr: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut cur) == 0 || GetWindowRect(peer, &mut pr) == 0 {
            return false;
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
        let min_h_px = (min_height_logical * scale).round() as i32;
        let target_h = (pr.bottom - pr.top).max(min_h_px);
        let cur_w = (cur.right - cur.left).max(1);
        SetWindowPos(
            hwnd,
            null_mut(),
            cur.left,
            pr.top,
            cur_w,
            target_h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = apply_hwnd_round_region(hwnd, 20.0);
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

/// Maps a system TrueType/OpenType font file read-only via Windows file mapping so large CJK
/// fonts (`msyh.ttc` ~20 MB) live in shared OS file cache pages instead of consuming private heap RAM.
/// Memoizes by path so toggling font settings never creates duplicate mappings.
pub fn load_font_bytes_shared(path: &str) -> Option<std::borrow::Cow<'static, [u8]>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileSizeEx, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY,
    };

    static CACHE: OnceLock<Mutex<HashMap<String, &'static [u8]>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(&slice) = guard.get(path) {
            return Some(std::borrow::Cow::Borrowed(slice));
        }
    }

    unsafe {
        let wide = to_wide_null(path);
        let file = CreateFileW(
            wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if file == INVALID_HANDLE_VALUE || file.is_null() {
            return None;
        }

        let mut size_i64: i64 = 0;
        let ok_size = GetFileSizeEx(file, &mut size_i64) != 0;
        if !ok_size || size_i64 <= 0 || size_i64 > 64 * 1024 * 1024 {
            let _ = CloseHandle(file);
            return None;
        }
        let len = size_i64 as usize;

        let mapping = CreateFileMappingW(
            file,
            std::ptr::null(),
            PAGE_READONLY,
            0,
            0,
            std::ptr::null(),
        );
        let _ = CloseHandle(file);
        if mapping.is_null() {
            return None;
        }

        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        let _ = CloseHandle(mapping);
        if view.Value.is_null() {
            return None;
        }

        let slice: &'static [u8] = std::slice::from_raw_parts(view.Value as *const u8, len);
        if let Ok(mut guard) = cache.lock() {
            guard.insert(path.to_string(), slice);
        }
        Some(std::borrow::Cow::Borrowed(slice))
    }
}

/// Opens a native Windows file-selection dialog via `GetOpenFileNameW` (0 KB idle RAM, 0 extra crates).
/// `filter_label` is e.g. `"DeskDo Import (*.txt;*.csv;*.ics)"`, `filter_pattern` is e.g. `"*.txt;*.csv;*.ics"`.
pub fn pick_open_file_path(
    title: &str,
    filter_label: &str,
    filter_pattern: &str,
) -> Option<std::path::PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };

    let mut filter_w: Vec<u16> = Vec::new();
    filter_w.extend(filter_label.encode_utf16());
    filter_w.push(0);
    filter_w.extend(filter_pattern.encode_utf16());
    filter_w.push(0);
    filter_w.extend("All Files (*.*)".encode_utf16());
    filter_w.push(0);
    filter_w.extend("*.*".encode_utf16());
    filter_w.push(0);
    filter_w.push(0);

    let title_w = to_wide_null(title);
    let mut file_buf: Vec<u16> = vec![0u16; 4096];

    unsafe {
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = find_widget_hwnd(MAIN_WINDOW_TITLE);
        ofn.lpstrFilter = filter_w.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title_w.as_ptr();
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

        if GetOpenFileNameW(&mut ofn) != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
            if len > 0 {
                let s = String::from_utf16_lossy(&file_buf[..len]);
                return Some(std::path::PathBuf::from(s));
            }
        }
    }
    None
}

/// Returns the combined multi-monitor virtual desktop bounding box `(left, top, right, bottom)`
/// in logical coordinates so widgets on secondary monitors are preserved, while widgets orphaned
/// by a disconnected external monitor can be clamped cleanly back onto a visible display.
pub fn virtual_desktop_bounds_logical() -> Option<(f32, f32, f32, f32)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if vw <= 0 || vh <= 0 {
            return None;
        }
        let dpi = GetDpiForSystem();
        let scale = if dpi >= 72 { dpi as f32 / 96.0 } else { 1.0 };
        Some((
            vx as f32 / scale,
            vy as f32 / scale,
            (vx + vw) as f32 / scale,
            (vy + vh) as f32 / scale,
        ))
    }
}

/// Applies native Windows 11 22H2+ DWM system backdrop (`DWMWA_SYSTEMBACKDROP_TYPE = 38`)
/// with `DwmExtendFrameIntoClientArea` so Mica / Acrylic shows cleanly through the frameless
/// OpenGL surface (0 KB heap RAM; returns `false` on Windows 10 so UI keeps opaque Solid fill).
/// `mode`: `0` = Standard solid, `1` = Mica (`DWMSBT_MAINWINDOW`), `2` = Acrylic (`DWMSBT_TRANSIENTWINDOW`).
pub fn apply_main_window_backdrop(mode: u8, is_dark: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
    use windows_sys::Win32::UI::Controls::MARGINS;

    if super::tray::is_main_window_cloaked() {
        return false;
    }
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    // DWMSBT_NONE = 1, DWMSBT_MAINWINDOW (Mica) = 2, DWMSBT_TRANSIENTWINDOW (Acrylic) = 3
    let backdrop: i32 = match mode {
        1 => 2,
        2 => 3,
        _ => 1,
    };
    unsafe {
        let hwnd = find_widget_hwnd(MAIN_WINDOW_TITLE);
        if hwnd.is_null() {
            return false;
        }
        let dark_val: i32 = if is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_val as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let active = mode != 0 && hr == 0;
        let margins = if active {
            MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            }
        } else {
            MARGINS {
                cxLeftWidth: 0,
                cxRightWidth: 0,
                cyTopHeight: 0,
                cyBottomHeight: 0,
            }
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        let _ = SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        active
    }
}


