use crate::google::auth::StoredTokens;
use crate::platform::PlatformEvent;
use crate::storage::LocalStore;
use std::fs;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};

fn token_file_path() -> PathBuf {
    LocalStore::default_dir().join("credentials.json")
}

pub fn save_oauth_tokens(tokens: &StoredTokens) -> Result<(), String> {
    let path = token_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(tokens).map_err(|e| e.to_string())?;
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn load_oauth_tokens() -> Result<Option<StoredTokens>, String> {
    let path = token_file_path();
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let tokens = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(Some(tokens))
}

pub fn delete_oauth_tokens() -> Result<(), String> {
    let path = token_file_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn is_autostart_enabled() -> bool {
    false
}

pub fn set_autostart_enabled(_enabled: bool) -> Result<(), String> {
    Err("Start with Windows is only supported on Windows.".to_string())
}

pub fn spawn_platform_services(
    _repaint_cb: Arc<dyn Fn() + Send + Sync>,
) -> mpsc::Receiver<PlatformEvent> {
    let (_tx, rx) = mpsc::channel();
    rx
}

pub fn cleanup_platform_services() {}

pub fn init_high_dpi() {}

pub fn apply_main_window_chrome(_is_dark: bool, _bg_rgb: (u8, u8, u8)) -> bool {
    false
}

pub fn apply_window_round_region(_window_title: &str, _corner_radius_logical: f32) -> bool {
    false
}

pub fn apply_flyout_window_style(
    _window_title: &str,
    _is_dark: bool,
    _corner_radius: f32,
) -> bool {
    false
}

pub fn primary_work_area_logical() -> Option<(f32, f32, f32, f32)> {
    Some((0.0, 0.0, 1280.0, 760.0))
}

pub fn begin_main_window_native_drag() -> bool {
    false
}

pub fn update_embedded_taskbar_pill(_state: &crate::platform::EmbeddedTaskbarState) {}

pub fn apply_main_window_opacity(_opacity: f32) -> bool {
    false
}

pub fn apply_desktop_widget_window_style(
    _window_title: &str,
    _pin_to_desktop: bool,
    _click_through: bool,
    _opacity: f32,
    _is_dark: bool,
) -> bool {
    false
}

pub fn ensure_widget_survives_show_desktop(_window_title: &str, _pin_to_desktop: bool) {}

pub fn begin_widget_drag_anchor(_window_title: &str) -> Option<(i32, i32, i32, i32)> {
    None
}

pub fn update_widget_drag_anchor(
    _window_title: &str,
    _other_window_title: Option<&str>,
    _snap_enabled: bool,
    _start_cx: i32,
    _start_cy: i32,
    _start_wx: i32,
    _start_wy: i32,
) -> crate::platform::SnapFeedback {
    crate::platform::SnapFeedback::default()
}

pub fn match_widget_height_to_peer(
    _window_title: &str,
    _peer_window_title: &str,
    _min_height_logical: f32,
) -> bool {
    false
}

pub fn set_widget_pin_watchdog(_enabled: bool) {}

pub fn set_quadrant_pin_watchdog(_enabled: bool) {}

pub fn set_taskbar_clock_intercept(_enabled: bool) {}

pub fn set_tray_click_opens_flyout(_enabled: bool) {}

pub fn set_tray_language(_is_zh: bool) {}

pub fn send_desktop_notification(title: &str, body: &str) {
    tracing::info!("[DeskDo Reminder] {title}: {body}");
}

pub fn trim_process_working_set() {}

pub fn acquire_single_instance_or_activate() -> bool {
    true
}

pub fn hide_main_window_to_tray() -> bool {
    false
}

pub fn restore_and_focus_main_window() -> bool {
    false
}

pub fn is_main_window_visible() -> bool {
    false
}

pub fn update_tray_tooltip(_tip: &str) {}

pub fn update_global_hotkeys(_quick_add: &str, _toggle_main: &str, _toggle_flyout: &str) {}

pub fn global_hotkey_status() -> (u8, u8, u8) {
    (1, 1, 1)
}

pub fn detect_system_dark_mode() -> bool {
    true
}

pub fn detect_taskbar_dark_mode() -> bool {
    true
}

pub fn detect_system_accent_color() -> Option<(u8, u8, u8)> {
    None
}

pub fn detect_system_proxy() -> Option<String> {
    for key in [
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "HTTP_PROXY",
        "http_proxy",
    ] {
        if let Ok(val) = std::env::var(key) {
            let t = val.trim();
            if !t.is_empty() {
                if t.contains("://") {
                    return Some(t.to_string());
                } else {
                    return Some(format!("http://{t}"));
                }
            }
        }
    }
    None
}

pub fn load_font_bytes_shared(path: &str) -> Option<std::borrow::Cow<'static, [u8]>> {
    std::fs::read(path)
        .ok()
        .filter(|b| !b.is_empty())
        .map(std::borrow::Cow::Owned)
}

pub fn ensure_autostart_command_current() {}

pub fn is_main_window_cloaked() -> bool {
    false
}

pub fn play_notification_chime() {}

pub fn pick_open_file_path(
    _title: &str,
    _filter_label: &str,
    _filter_pattern: &str,
) -> Option<std::path::PathBuf> {
    None
}

fn dav_secret_path() -> PathBuf {
    LocalStore::default_dir().join("dav_secret.key")
}

pub fn save_dav_password(password: &str) -> Result<(), String> {
    let path = dav_secret_path();
    if password.is_empty() {
        return delete_dav_password();
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, password.as_bytes()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn load_dav_password() -> Result<Option<String>, String> {
    let path = dav_secret_path();
    if !path.exists() {
        return Ok(None);
    }
    fs::read_to_string(&path).map(Some).map_err(|e| e.to_string())
}

pub fn delete_dav_password() -> Result<(), String> {
    let path = dav_secret_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn virtual_desktop_bounds_logical() -> Option<(f32, f32, f32, f32)> {
    Some((0.0, 0.0, 1280.0, 760.0))
}

pub fn apply_main_window_backdrop(_mode: u8, _is_dark: bool) -> bool {
    false
}


