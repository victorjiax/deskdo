#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

use std::sync::{mpsc, Arc};

pub const MAIN_WINDOW_TITLE: &str = "DeskDo — Google Calendar & Tasks";
pub const WIDGET_WINDOW_TITLE: &str = "DeskDo Desktop Widget";
pub const QUADRANT_WIDGET_WINDOW_TITLE: &str = "DeskDo Quadrant Widget";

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
}

#[cfg(windows)]
pub use self::windows::{
    acquire_single_instance_or_activate, apply_desktop_widget_window_style,
    cleanup_platform_services, delete_oauth_tokens, detect_system_proxy,
    ensure_widget_survives_show_desktop, is_autostart_enabled, is_main_window_visible,
    load_oauth_tokens, restore_and_focus_main_window, save_oauth_tokens,
    send_desktop_notification, set_autostart_enabled, set_quadrant_pin_watchdog,
    set_widget_pin_watchdog, spawn_platform_services, trim_process_working_set,
    update_tray_tooltip,
};

#[cfg(not(windows))]
pub use self::fallback::{
    acquire_single_instance_or_activate, apply_desktop_widget_window_style,
    cleanup_platform_services, delete_oauth_tokens, detect_system_proxy,
    ensure_widget_survives_show_desktop, is_autostart_enabled, is_main_window_visible,
    load_oauth_tokens, restore_and_focus_main_window, save_oauth_tokens,
    send_desktop_notification, set_autostart_enabled, set_quadrant_pin_watchdog,
    set_widget_pin_watchdog, spawn_platform_services, trim_process_working_set,
    update_tray_tooltip,
};

pub fn has_saved_tokens() -> bool {
    load_oauth_tokens().ok().flatten().is_some()
}

pub fn platform_services_receiver(
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) -> mpsc::Receiver<PlatformEvent> {
    spawn_platform_services(repaint_cb)
}
