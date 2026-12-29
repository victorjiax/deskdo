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

fn ms_token_file_path() -> PathBuf {
    LocalStore::default_dir().join("ms_credentials.json")
}

pub fn save_ms_oauth_tokens(tokens: &StoredTokens) -> Result<(), String> {
    let path = ms_token_file_path();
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

pub fn load_ms_oauth_tokens() -> Result<Option<StoredTokens>, String> {
    let path = ms_token_file_path();
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let tokens = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    Ok(Some(tokens))
}

pub fn delete_ms_oauth_tokens() -> Result<(), String> {
    let path = ms_token_file_path();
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

pub fn primary_taskbar_rect_logical() -> Option<(f32, f32, f32, f32)> {
    Some((0.0, 760.0, 1280.0, 40.0))
}

pub fn begin_main_window_native_drag() -> bool {
    false
}

pub fn apply_taskbar_capsule_style(
    _window_title: &str,
    _is_dark: bool,
    _corner_radius: f32,
) -> bool {
    false
}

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
    _start_cx: i32,
    _start_cy: i32,
    _start_wx: i32,
    _start_wy: i32,
) -> bool {
    false
}

pub fn set_widget_pin_watchdog(_enabled: bool) {}

pub fn set_quadrant_pin_watchdog(_enabled: bool) {}

pub fn set_taskbar_clock_intercept(_enabled: bool) {}

pub fn set_tray_click_opens_flyout(_enabled: bool) {}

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

pub fn detect_system_dark_mode() -> bool {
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
