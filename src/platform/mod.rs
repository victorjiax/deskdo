#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

use std::sync::{mpsc, Arc};

pub const MAIN_WINDOW_TITLE: &str = "DeskDo";
pub const WIDGET_WINDOW_TITLE: &str = "DeskDo Desktop Widget";
pub const QUADRANT_WIDGET_WINDOW_TITLE: &str = "DeskDo Quadrant Widget";
pub const FLYOUT_WINDOW_TITLE: &str = "DeskDo Taskbar Calendar";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedTaskbarState {
    pub enabled: bool,
    /// `false` = docked left of Windows system tray (`TrayLeft`, default); `true` = far left of taskbar (`TaskbarLeft`).
    pub dock_left: bool,
    pub offset_x: i32,
    pub is_dark: bool,
    pub is_zh: bool,
    pub dot_rgb: (u8, u8, u8),
    pub text: String,
    pub bg_rgb: (u8, u8, u8),
    pub border_rgb: (u8, u8, u8),
    pub text_rgb: (u8, u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    TrayOpenMain,
    TrayToggleWidget,
    TrayToggleQuadrantWidget,
    TrayToggleWidgetLock,
    TrayTogglePomodoro,
    TrayToggleMiniPomodoro,
    TrayQuickAdd,
    TraySyncNow,
    TrayQuit,
    HotkeyQuickAdd,
    HotkeyToggleMain,
    ToggleTaskbarCalendar,
    TaskbarCapsuleClicked,
    TaskbarCapsuleNextSlide,
    TaskbarCapsuleToggleDock,
    TaskbarCapsuleHide,
    EnforceHiddenMain,
    SystemPowerResumed,
    DisplayChanged,
    SystemShutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SnapFeedback {
    pub active: bool,
    /// Horizontal snapped edge (`-1` = left, `1` = right, `0` = none)
    pub snap_x_edge: i8,
    /// Vertical snapped edge (`-1` = top, `1` = bottom, `0` = none)
    pub snap_y_edge: i8,
    pub snapped_to_other_widget: bool,
    pub alt_bypassed: bool,
}

/// Pure integer-pixel magnetic snap calculation (0 KB allocation, DPI-scaled threshold & gap).
/// Snaps a dragged widget `(nx, ny, w, h)` to an optional peer widget `(ol, ot, or, ob)` and/or
/// primary screen work area `(wl, wt, wr, wb)`.
#[allow(clippy::too_many_arguments)]
pub fn compute_magnetic_widget_snap(
    nx: i32,
    ny: i32,
    w: i32,
    h: i32,
    other_rect: Option<(i32, i32, i32, i32)>,
    work_area: Option<(i32, i32, i32, i32)>,
    threshold: i32,
    gap: i32,
) -> (i32, i32, i8, i8, bool) {
    let mut best_x = nx;
    let mut best_x_dist = threshold + 1;
    let mut snap_x_edge: i8 = 0;
    let mut snapped_other = false;

    let mut best_y = ny;
    let mut best_y_dist = threshold + 1;
    let mut snap_y_edge: i8 = 0;

    if let Some((ol, ot, or, ob)) = other_rect {
        let x_candidates = [
            (ol, -1),           // align left edges
            (or - w, 1),        // align right edges
            (or + gap, -1),     // dock right of peer with clean gap
            (ol - gap - w, 1),  // dock left of peer with clean gap
            (or, -1),           // flush right of peer
            (ol - w, 1),        // flush left of peer
        ];
        for (cand, edge) in x_candidates {
            let d = (nx - cand).abs();
            if d < best_x_dist {
                best_x_dist = d;
                best_x = cand;
                snap_x_edge = edge;
            }
        }
        let y_candidates = [
            (ot, -1),           // align top edges
            (ob - h, 1),        // align bottom edges
            (ob + gap, -1),     // dock below peer with clean gap
            (ot - gap - h, 1),  // dock above peer with clean gap
            (ob, -1),           // flush below peer
            (ot - h, 1),        // flush above peer
        ];
        for (cand, edge) in y_candidates {
            let d = (ny - cand).abs();
            if d < best_y_dist {
                best_y_dist = d;
                best_y = cand;
                snap_y_edge = edge;
            }
        }
        if best_x_dist <= threshold || best_y_dist <= threshold {
            snapped_other = true;
        }
    }

    if let Some((wl, wt, wr, wb)) = work_area {
        if best_x_dist > threshold {
            let screen_x = [(wl + gap, -1), (wr - gap - w, 1)];
            for (cand, edge) in screen_x {
                let d = (nx - cand).abs();
                if d < best_x_dist {
                    best_x_dist = d;
                    best_x = cand;
                    snap_x_edge = edge;
                }
            }
        }
        if best_y_dist > threshold {
            let screen_y = [(wt + gap, -1), (wb - gap - h, 1)];
            for (cand, edge) in screen_y {
                let d = (ny - cand).abs();
                if d < best_y_dist {
                    best_y_dist = d;
                    best_y = cand;
                    snap_y_edge = edge;
                }
            }
        }
    }

    (best_x, best_y, snap_x_edge, snap_y_edge, snapped_other)
}

/// Ensures a saved desktop widget coordinate `(pos, size)` stays visible inside the current
/// multi-monitor virtual desktop; if an external display was unplugged and the widget would now
/// be off-screen, clamps it cleanly back into the primary work area.
pub fn clamp_widget_pos_to_screen(
    pos: [f32; 2],
    size: [f32; 2],
    virtual_bounds: Option<(f32, f32, f32, f32)>,
    primary_area: (f32, f32, f32, f32),
) -> [f32; 2] {
    let (pl, pt, pr, pb) = primary_area;
    let w = size[0].max(200.0);
    let h = size[1].max(200.0);
    let (vl, vt, vr, vb) = virtual_bounds.unwrap_or(primary_area);
    let margin = 48.0;

    let x_ok = pos[0].is_finite() && (pos[0] + w > vl + margin) && (pos[0] < vr - margin);
    let y_ok = pos[1].is_finite() && (pos[1] + h > vt + margin) && (pos[1] < vb - margin);
    if x_ok && y_ok {
        return pos;
    }

    let safe_x = if pos[0].is_finite() {
        pos[0].clamp(pl + 12.0, (pr - w - 12.0).max(pl + 12.0))
    } else {
        (pr - w - 24.0).max(pl + 12.0)
    };
    let safe_y = if pos[1].is_finite() {
        pos[1].clamp(pt + 12.0, (pb - h - 12.0).max(pt + 12.0))
    } else {
        pt + 24.0
    };
    [safe_x, safe_y]
}

use std::sync::atomic::{AtomicU8, Ordering};

// 0 = uninitialized, 1 = no tokens, 2 = tokens present
static SAVED_TOKENS_CACHE: AtomicU8 = AtomicU8::new(0);

#[cfg(windows)]
use self::windows as imp;
#[cfg(not(windows))]
use self::fallback as imp;

pub const HOTKEY_STATUS_DISABLED: u8 = 0;
pub const HOTKEY_STATUS_OK: u8 = 1;
pub const HOTKEY_STATUS_CONFLICT: u8 = 2;
pub const HOTKEY_STATUS_INVALID: u8 = 3;

pub use self::imp::{
    acquire_single_instance_or_activate, apply_desktop_widget_window_style,
    apply_flyout_window_style, apply_main_window_backdrop, apply_main_window_chrome,
    apply_main_window_opacity, apply_window_round_region, begin_main_window_native_drag,
    begin_widget_drag_anchor, cleanup_platform_services, delete_dav_password,
    detect_system_accent_color, detect_system_dark_mode, detect_system_proxy,
    detect_taskbar_dark_mode, ensure_autostart_command_current,
    ensure_widget_survives_show_desktop, global_hotkey_status, hide_main_window_to_tray,
    init_high_dpi, is_autostart_enabled, is_main_window_cloaked, is_main_window_visible,
    load_dav_password, load_font_bytes_shared, match_widget_height_to_peer, pick_open_file_path,
    play_notification_chime, primary_work_area_logical, restore_and_focus_main_window,
    save_dav_password, send_desktop_notification, set_autostart_enabled,
    set_quadrant_pin_watchdog, set_taskbar_clock_intercept, set_tray_click_opens_flyout,
    set_tray_language, set_widget_pin_watchdog, spawn_platform_services, trim_process_working_set,
    update_embedded_taskbar_pill, update_global_hotkeys, update_tray_tooltip,
    update_widget_drag_anchor, virtual_desktop_bounds_logical,
};

pub fn save_oauth_tokens(tokens: &crate::google::auth::StoredTokens) -> Result<(), String> {
    let res = imp::save_oauth_tokens(tokens);
    if res.is_ok() {
        SAVED_TOKENS_CACHE.store(2, Ordering::Release);
    }
    res
}

pub fn load_oauth_tokens() -> Result<Option<crate::google::auth::StoredTokens>, String> {
    let res = imp::load_oauth_tokens();
    if let Ok(ref opt) = res {
        SAVED_TOKENS_CACHE.store(if opt.is_some() { 2 } else { 1 }, Ordering::Release);
    }
    res
}

pub fn delete_oauth_tokens() -> Result<(), String> {
    let res = imp::delete_oauth_tokens();
    if res.is_ok() {
        SAVED_TOKENS_CACHE.store(1, Ordering::Release);
    }
    res
}

pub fn has_saved_tokens() -> bool {
    match SAVED_TOKENS_CACHE.load(Ordering::Acquire) {
        2 => true,
        1 => false,
        _ => load_oauth_tokens().ok().flatten().is_some(),
    }
}

pub fn platform_services_receiver(
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) -> mpsc::Receiver<PlatformEvent> {
    spawn_platform_services(repaint_cb)
}
