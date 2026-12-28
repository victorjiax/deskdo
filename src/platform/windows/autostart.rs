use super::to_wide_null;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "DeskDo";

/// Checks whether DeskDo is registered in HKCU\...\Run (no administrator privileges required).
pub fn is_autostart_enabled() -> bool {
    unsafe {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value = to_wide_null(VALUE_NAME);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return false;
        }
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            value.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        status == ERROR_SUCCESS && size > 0
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
    unsafe {
        let subkey = to_wide_null(RUN_SUBKEY);
        let value = to_wide_null(VALUE_NAME);
        let mut hkey: HKEY = null_mut();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status != ERROR_SUCCESS {
            return Err(format!("Failed to open HKCU Run registry key (code {status})"));
        }

        let res = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            let wide = to_wide_null(&cmd);
            let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
            let st = RegSetValueExW(
                hkey,
                value.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr().cast(),
                byte_len,
            );
            if st == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("RegSetValueExW failed (code {st})"))
            }
        } else {
            let _ = RegDeleteValueW(hkey, value.as_ptr());
            Ok(())
        };

        RegCloseKey(hkey);
        res
    }
}

/// Automatically detects the Windows System Proxy from
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings` (`ProxyEnable` & `ProxyServer`),
/// or falls back to standard `HTTPS_PROXY`/`HTTP_PROXY`/`ALL_PROXY` env vars.
/// Supports Clash/v2ray/Shadowsocks/corporate HTTP proxies with zero extra crates!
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
            if let Some(norm) = normalize_proxy_string(&val) {
                return Some(norm);
            }
        }
    }

    unsafe {
        let subkey = to_wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            return None;
        }

        // Check ProxyEnable (REG_DWORD)
        let enable_name = to_wide_null("ProxyEnable");
        let mut enable_val: u32 = 0;
        let mut enable_len: u32 = std::mem::size_of::<u32>() as u32;
        let ok_enable = RegQueryValueExW(
            hkey,
            enable_name.as_ptr(),
            null(),
            null_mut(),
            (&mut enable_val as *mut u32).cast(),
            &mut enable_len,
        );
        if ok_enable != ERROR_SUCCESS || enable_val == 0 {
            RegCloseKey(hkey);
            return None;
        }

        // Read ProxyServer (REG_SZ)
        let srv_name = to_wide_null("ProxyServer");
        let mut srv_bytes: u32 = 0;
        let ok_sz = RegQueryValueExW(
            hkey,
            srv_name.as_ptr(),
            null(),
            null_mut(),
            null_mut(),
            &mut srv_bytes,
        );
        if ok_sz != ERROR_SUCCESS || srv_bytes == 0 || srv_bytes > 4096 {
            RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (srv_bytes as usize + 1) / 2];
        let ok_read = RegQueryValueExW(
            hkey,
            srv_name.as_ptr(),
            null(),
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut srv_bytes,
        );
        RegCloseKey(hkey);
        if ok_read != ERROR_SUCCESS {
            return None;
        }
        let nul_pos = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let raw = String::from_utf16_lossy(&buf[..nul_pos]);
        normalize_proxy_string(&raw)
    }
}

fn normalize_proxy_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Windows ProxyServer can be "http=127.0.0.1:7890;https=127.0.0.1:7890" or "127.0.0.1:7890"
    let chosen = if trimmed.contains('=') {
        let mut https_val = None;
        let mut http_val = None;
        for part in trimmed.split(';') {
            let mut kv = part.splitn(2, '=');
            let k = kv.next().unwrap_or("").trim().to_ascii_lowercase();
            let v = kv.next().unwrap_or("").trim();
            if v.is_empty() {
                continue;
            }
            if k == "https" {
                https_val = Some(v);
            } else if k == "http" {
                http_val = Some(v);
            }
        }
        https_val.or(http_val)?
    } else {
        trimmed
    };

    if chosen.contains("://") {
        Some(chosen.to_string())
    } else {
        Some(format!("http://{chosen}"))
    }
}

/// Detects whether Windows 10/11 is using Dark Mode (`AppsUseLightTheme == 0`),
/// cached for 5 seconds so calling `Palette::from_config(ThemePreset::System, ...)`
/// every frame has zero registry overhead.
pub fn detect_system_dark_mode() -> bool {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static LAST_CHECK_SECS: AtomicU64 = AtomicU64::new(0);
    static CACHED_DARK: AtomicBool = AtomicBool::new(true);

    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let prev = LAST_CHECK_SECS.load(Ordering::Relaxed);
    if prev != 0 && now_secs.saturating_sub(prev) < 5 {
        return CACHED_DARK.load(Ordering::Relaxed);
    }

    let is_dark = unsafe {
        let subkey =
            to_wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            true
        } else {
            let val_name = to_wide_null("AppsUseLightTheme");
            let mut val: u32 = 0;
            let mut size: u32 = std::mem::size_of::<u32>() as u32;
            let st = RegQueryValueExW(
                hkey,
                val_name.as_ptr(),
                null(),
                null_mut(),
                (&mut val as *mut u32).cast(),
                &mut size,
            );
            RegCloseKey(hkey);
            if st == ERROR_SUCCESS {
                val == 0
            } else {
                true
            }
        }
    };

    CACHED_DARK.store(is_dark, Ordering::Relaxed);
    LAST_CHECK_SECS.store(now_secs.max(1), Ordering::Relaxed);
    is_dark
}
