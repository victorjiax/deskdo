#[cfg(not(windows))]
mod fallback;
#[cfg(windows)]
mod windows;

use std::sync::{mpsc, Arc};

pub const WIDGET_WINDOW_TITLE: &str = "DeskDo Desktop Widget";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    TrayOpenMain,
    TrayToggleWidget,
    TrayToggleWidgetLock,
    TrayQuickAdd,
    TraySyncNow,
    TrayQuit,
    HotkeyQuickAdd,
    HotkeyToggleMain,
}

#[cfg(windows)]
pub use self::windows::{
    apply_desktop_widget_window_style, delete_oauth_tokens, ensure_widget_survives_show_desktop,
    is_autostart_enabled, load_oauth_tokens, save_oauth_tokens, set_autostart_enabled,
    set_widget_pin_watchdog, spawn_platform_services, trim_process_working_set,
};

#[cfg(not(windows))]
pub use self::fallback::{
    apply_desktop_widget_window_style, delete_oauth_tokens, ensure_widget_survives_show_desktop,
    is_autostart_enabled, load_oauth_tokens, save_oauth_tokens, set_autostart_enabled,
    set_widget_pin_watchdog, spawn_platform_services, trim_process_working_set,
};

pub fn has_saved_tokens() -> bool {
    load_oauth_tokens().ok().flatten().is_some()
}

pub fn platform_services_receiver(
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
) -> mpsc::Receiver<PlatformEvent> {
    spawn_platform_services(repaint_cb)
}
