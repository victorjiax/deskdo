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

/// Ensures an existing autostart entry points to the current `deskdo.exe` AND carries `--minimized`
/// so rebooting after upgrading or moving the binary always launches silently to the tray.
pub fn ensure_autostart_command_current() {
    if !is_autostart_enabled() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let expected = format!("\"{}\" --minimized", exe.display());
    let current = unsafe {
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
            return;
        }
        let mut buf = [0u16; 512];
        let mut byte_len = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let st = RegQueryValueExW(
            hkey,
            value.as_ptr(),
            null(),
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut byte_len,
        );
        RegCloseKey(hkey);
        if st != ERROR_SUCCESS {
            return;
        }
        let u16_len = (byte_len as usize) / std::mem::size_of::<u16>();
        let trimmed = buf[..u16_len.min(buf.len())]
            .iter()
            .copied()
            .take_while(|&c| c != 0)
            .collect::<Vec<_>>();
        String::from_utf16_lossy(&trimmed)
    };

    if current.trim() != expected {
        tracing::info!("Refreshing DeskDo autostart registry command to: {expected}");
        let _ = set_autostart_enabled(true);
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
        let mut buf = vec![0u16; (srv_bytes as usize).div_ceil(2)];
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

    let low = chosen.to_ascii_lowercase();
    if low.starts_with("socks") {
        return None;
    }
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

/// Detects whether the Windows taskbar itself is dark (`SystemUsesLightTheme == 0`),
/// falling back to `AppsUseLightTheme` when unset. Cached for 5 seconds.
pub fn detect_taskbar_dark_mode() -> bool {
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
            let mut result: Option<bool> = None;
            for key_name in ["SystemUsesLightTheme", "AppsUseLightTheme"] {
                let val_name = to_wide_null(key_name);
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
                if st == ERROR_SUCCESS {
                    result = Some(val == 0);
                    break;
                }
            }
            RegCloseKey(hkey);
            result.unwrap_or(true)
        }
    };

    CACHED_DARK.store(is_dark, Ordering::Relaxed);
    LAST_CHECK_SECS.store(now_secs.max(1), Ordering::Relaxed);
    is_dark
}

/// Reads Windows DWM's precomputed wallpaper/system accent color directly from
/// `HKCU\Software\Microsoft\Windows\DWM\AccentColor` (falling back to `ColorizationColor`),
/// cached for 5 seconds. Uses 0 KB extra RAM and zero image decoding!
pub fn detect_system_accent_color() -> Option<(u8, u8, u8)> {
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static LAST_CHECK_SECS: AtomicU64 = AtomicU64::new(0);
    // Stored as 0x01RRGGBB when present, 0 when unavailable
    static CACHED_RGB: AtomicU32 = AtomicU32::new(0);

    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let prev = LAST_CHECK_SECS.load(Ordering::Relaxed);
    if prev != 0 && now_secs.saturating_sub(prev) < 5 {
        let v = CACHED_RGB.load(Ordering::Relaxed);
        return if v != 0 {
            Some((((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8))
        } else {
            None
        };
    }

    let rgb = unsafe {
        let subkey = to_wide_null("Software\\Microsoft\\Windows\\DWM");
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        ) != ERROR_SUCCESS
        {
            None
        } else {
            // 1. Try AccentColor (DWORD in 0xAABBGGRR format)
            let accent_name = to_wide_null("AccentColor");
            let mut val: u32 = 0;
            let mut size: u32 = std::mem::size_of::<u32>() as u32;
            let st1 = RegQueryValueExW(
                hkey,
                accent_name.as_ptr(),
                null(),
                null_mut(),
                (&mut val as *mut u32).cast(),
                &mut size,
            );
            let out = if st1 == ERROR_SUCCESS {
                let r = (val & 0xFF) as u8;
                let g = ((val >> 8) & 0xFF) as u8;
                let b = ((val >> 16) & 0xFF) as u8;
                Some((r, g, b))
            } else {
                // 2. Fallback: ColorizationColor (DWORD in 0xAARRGGBB format)
                let col_name = to_wide_null("ColorizationColor");
                let mut cval: u32 = 0;
                let mut csize: u32 = std::mem::size_of::<u32>() as u32;
                let st2 = RegQueryValueExW(
                    hkey,
                    col_name.as_ptr(),
                    null(),
                    null_mut(),
                    (&mut cval as *mut u32).cast(),
                    &mut csize,
                );
                if st2 == ERROR_SUCCESS {
                    let r = ((cval >> 16) & 0xFF) as u8;
                    let g = ((cval >> 8) & 0xFF) as u8;
                    let b = (cval & 0xFF) as u8;
                    Some((r, g, b))
                } else {
                    None
                }
            };
            RegCloseKey(hkey);
            out
        }
    };

    let packed = match rgb {
        Some((r, g, b)) => 0x0100_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32),
        None => 0,
    };
    CACHED_RGB.store(packed, Ordering::Relaxed);
    LAST_CHECK_SECS.store(now_secs.max(1), Ordering::Relaxed);
    rgb
}
