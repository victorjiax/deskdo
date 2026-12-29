#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

use std::sync::{mpsc, Arc};

pub const MAIN_WINDOW_TITLE: &str = "DeskDo";
pub const WIDGET_WINDOW_TITLE: &str = "DeskDo Desktop Widget";
pub const QUADRANT_WIDGET_WINDOW_TITLE: &str = "DeskDo Quadrant Widget";
pub const FLYOUT_WINDOW_TITLE: &str = "DeskDo Taskbar Calendar";
pub const TASKBAR_CAPSULE_WINDOW_TITLE: &str = "DeskDo Taskbar Capsule";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    TrayOpenMain,
    TrayToggleWidget,
    TrayToggleQuadrantWidget,
    TrayToggleWidgetLock,
    TrayTogglePomodoro,
    TrayQuickAdd,
    TraySyncNow,
    TrayQuit,
    HotkeyQuickAdd,
    HotkeyToggleMain,
    ToggleTaskbarCalendar,
}

use std::sync::atomic::{AtomicU8, Ordering};

// 0 = uninitialized, 1 = no tokens, 2 = tokens present
static SAVED_TOKENS_CACHE: AtomicU8 = AtomicU8::new(0);
static SAVED_MS_TOKENS_CACHE: AtomicU8 = AtomicU8::new(0);

#[cfg(windows)]
use self::windows as imp;
#[cfg(not(windows))]
use self::fallback as imp;

pub use self::imp::{
    acquire_single_instance_or_activate, apply_desktop_widget_window_style,
    apply_flyout_window_style, apply_main_window_chrome, apply_main_window_opacity,
    apply_taskbar_capsule_style, apply_window_round_region, begin_main_window_native_drag,
    begin_widget_drag_anchor, cleanup_platform_services, detect_system_accent_color,
    detect_system_dark_mode, detect_system_proxy, ensure_widget_survives_show_desktop,
    hide_main_window_to_tray, init_high_dpi, is_autostart_enabled, is_main_window_visible,
    primary_taskbar_rect_logical, primary_work_area_logical, restore_and_focus_main_window,
    send_desktop_notification, set_autostart_enabled, set_quadrant_pin_watchdog,
    set_taskbar_clock_intercept, set_tray_click_opens_flyout, set_widget_pin_watchdog,
    spawn_platform_services, trim_process_working_set, update_global_hotkeys, update_tray_tooltip,
    update_widget_drag_anchor,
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

pub fn save_ms_oauth_tokens(tokens: &crate::google::auth::StoredTokens) -> Result<(), String> {
    let res = imp::save_ms_oauth_tokens(tokens);
    if res.is_ok() {
        SAVED_MS_TOKENS_CACHE.store(2, Ordering::Release);
    }
    res
}

pub fn load_ms_oauth_tokens() -> Result<Option<crate::google::auth::StoredTokens>, String> {
    let res = imp::load_ms_oauth_tokens();
    if let Ok(ref opt) = res {
        SAVED_MS_TOKENS_CACHE.store(if opt.is_some() { 2 } else { 1 }, Ordering::Release);
    }
    res
}

pub fn delete_ms_oauth_tokens() -> Result<(), String> {
    let res = imp::delete_ms_oauth_tokens();
    if res.is_ok() {
        SAVED_MS_TOKENS_CACHE.store(1, Ordering::Release);
    }
    res
}

pub fn has_ms_saved_tokens() -> bool {
    match SAVED_MS_TOKENS_CACHE.load(Ordering::Acquire) {
        2 => true,
        1 => false,
        _ => load_ms_oauth_tokens().ok().flatten().is_some(),
    }
}

pub fn platform_services_receiver(
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) -> mpsc::Receiver<PlatformEvent> {
    spawn_platform_services(repaint_cb)
}
