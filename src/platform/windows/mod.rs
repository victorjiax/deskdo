mod autostart;
mod credentials;
mod desktop_pin;
mod taskbar_embed;
mod tray;

pub use autostart::{
    detect_system_accent_color, detect_system_dark_mode, detect_system_proxy,
    detect_taskbar_dark_mode, ensure_autostart_command_current, is_autostart_enabled,
    set_autostart_enabled,
};
pub use credentials::{
    delete_dav_password, delete_oauth_tokens, load_dav_password, load_oauth_tokens,
    save_dav_password, save_oauth_tokens,
};
pub use desktop_pin::{
    apply_desktop_widget_window_style, apply_flyout_window_style, apply_main_window_backdrop,
    apply_main_window_chrome, apply_main_window_opacity, apply_window_round_region,
    begin_main_window_native_drag, begin_widget_drag_anchor, ensure_widget_survives_show_desktop,
    init_high_dpi, load_font_bytes_shared, match_widget_height_to_peer, pick_open_file_path,
    primary_work_area_logical, trim_process_working_set, update_widget_drag_anchor,
    virtual_desktop_bounds_logical,
};
pub use tray::{
    acquire_single_instance_or_activate, cleanup_platform_services, global_hotkey_status,
    hide_main_window_to_tray, is_main_window_cloaked, is_main_window_visible,
    play_notification_chime, restore_and_focus_main_window, send_desktop_notification,
    set_quadrant_pin_watchdog, set_taskbar_clock_intercept, set_tray_click_opens_flyout,
    set_tray_language, set_widget_pin_watchdog, spawn_platform_services,
    update_embedded_taskbar_pill, update_global_hotkeys, update_tray_tooltip,
};

pub(crate) fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
