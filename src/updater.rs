use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const GITHUB_REPO: &str = "victorjiax/deskdo";
pub const DEFAULT_GITHUB_PROXY: &str = "https://gh-proxy.com/";
pub const FALLBACK_GITHUB_PROXIES: &[&str] = &["https://gh-proxy.com/", "https://ghfast.top/"];
pub const RELEASE_ASSET_NAME: &str = "deskdo.exe";
const MIN_VALID_EXE_BYTES: u64 = 512 * 1024; // 512 KB sanity floor (rejects HTML error pages)

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub notes: String,
    pub html_url: String,
    pub download_url: String,
    pub asset_size: Option<u64>,
    pub expected_sha256: Option<String>,
    pub published_at: Option<String>,
    pub is_newer: bool,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate {
        checked_at: String,
    },
    Available(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        downloaded: u64,
        total: Option<u64>,
        via_proxy: bool,
    },
    ReadyToRestart {
        info: ReleaseInfo,
        staged_path: PathBuf,
    },
    Error(String),
}

impl UpdateState {
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. })
    }

    pub fn has_actionable_update(&self) -> bool {
        matches!(self, Self::Available(_) | Self::ReadyToRestart { .. })
    }
}

/// Parses a semantic version string such as `"v0.4.7"`, `"0.4.7"`, or `"0.4.7-beta.1"`
/// into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` when `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Rewrites a GitHub URL through an optional acceleration proxy prefix such as
/// `"https://gh-proxy.com/"` or a template containing `"{url}"`.
/// Returns `raw_url` unchanged when `proxy_prefix` is empty.
pub fn apply_github_proxy(raw_url: &str, proxy_prefix: &str) -> String {
    let p = proxy_prefix.trim();
    if p.is_empty() {
        return raw_url.to_string();
    }
    let normalized = if p.contains("://") {
        p.to_string()
    } else {
        format!("https://{p}")
    };
    if normalized.contains("{url}") {
        return normalized.replace("{url}", raw_url);
    }
    let trimmed = normalized.trim_end_matches('/');
    format!("{trimmed}/{raw_url}")
}

/// Extracts a 64-hex SHA-256 digest from release notes if present (e.g. `SHA256:`, `SHA-256`, `SHA 256`).
pub fn extract_sha256_from_notes(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    let tail_start = ["sha-256", "sha256", "sha 256"]
        .iter()
        .filter_map(|pat| lower.find(pat).map(|idx| idx + pat.len()))
        .min()?;
    let tail = &body[tail_start..];
    for token in tail.split(|c: char| !c.is_ascii_hexdigit()) {
        if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(token.to_ascii_lowercase());
        }
    }
    None
}

/// Extracts a GitHub release tag (`vX.Y.Z`) from a redirected URL or HTML body fallback.
pub fn extract_tag_from_release_page(final_url: &str, body: &str) -> Option<String> {
    if let Some(pos) = final_url.find("/releases/tag/") {
        let rest = &final_url[pos + "/releases/tag/".len()..];
        let tag = rest.split(['?', '#', '/']).next().unwrap_or("").trim();
        if parse_semver(tag).is_some() {
            return Some(tag.to_string());
        }
    }
    for needle in ["/releases/tag/", "/releases/expanded_assets/"] {
        if let Some(pos) = body.find(needle) {
            let rest = &body[pos + needle.len()..];
            let tag = rest
                .split(['"', '\'', '<', '>', '?', '#', '/', ' ', '\n', '\r'])
                .next()
                .unwrap_or("")
                .trim();
            if parse_semver(tag).is_some() {
                return Some(tag.to_string());
            }
        }
    }
    None
}

#[derive(Debug, Deserialize)]
struct GhReleaseApi {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GhReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct GhReleaseAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
}

fn release_info_from_api(api: GhReleaseApi, current_version: &str) -> ReleaseInfo {
    let tag = api.tag_name.trim().to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let notes = api.body.unwrap_or_default();
    let expected_sha256 = extract_sha256_from_notes(&notes);
    let html_url = api
        .html_url
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"));

    let asset = api
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(RELEASE_ASSET_NAME))
        .or_else(|| {
            api.assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        });

    let (download_url, asset_size) = match asset {
        Some(a) => (a.browser_download_url.clone(), a.size),
        None => (
            format!("https://github.com/{GITHUB_REPO}/releases/download/{tag}/{RELEASE_ASSET_NAME}"),
            None,
        ),
    };

    let is_newer = is_newer_version(current_version, &version);
    ReleaseInfo {
        tag_name: tag,
        version,
        notes,
        html_url,
        download_url,
        asset_size,
        expected_sha256,
        published_at: api.published_at,
        is_newer,
    }
}

/// Builds a deduplicated ordered list of GitHub proxy mirrors to try when proxy acceleration is enabled.
/// Returns an empty list when `preferred` is blank (respecting user opt-out of proxy mirrors).
pub fn build_update_proxy_candidates(preferred: &str) -> Vec<String> {
    let pref = preferred.trim();
    if pref.is_empty() {
        return Vec::new();
    }
    let norm = |s: &str| s.trim().trim_end_matches('/').to_ascii_lowercase();
    let mut out = vec![pref.to_string()];
    let mut seen = vec![norm(pref)];
    for &fallback in FALLBACK_GITHUB_PROXIES {
        let key = norm(fallback);
        if !seen.contains(&key) {
            seen.push(key);
            out.push(fallback.to_string());
        }
    }
    out
}

/// Checks GitHub Releases for the latest DeskDo version.
/// Tries direct GitHub API first (8s timeout); if unreachable (e.g., restricted network) and a GitHub
/// proxy prefix is configured, automatically falls back across the configured proxy and built-in mirrors.
pub async fn check_latest_release(
    http: &Client,
    github_proxy_url: &str,
    current_version: &str,
) -> Result<ReleaseInfo, String> {
    let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let mut errors: Vec<String> = Vec::new();

    // 1. Direct GitHub API (honors system/manual HTTP proxy configured on `http`)
    match http
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(8))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => match resp.json::<GhReleaseApi>().await {
            Ok(parsed) => return Ok(release_info_from_api(parsed, current_version)),
            Err(e) => errors.push(format!("GitHub API parse error: {e}")),
        },
        Ok(resp) => errors.push(format!("GitHub API HTTP {}", resp.status().as_u16())),
        Err(e) => errors.push(format!("GitHub API: {e}")),
    }

    // 2. Fallback across configured GitHub proxy URL + built-in mirrors (if enabled)
    let latest_page = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    for proxy in build_update_proxy_candidates(github_proxy_url) {
        // 2a. Try proxied GitHub API (some custom Cloudflare workers support api.github.com)
        let proxied_api = apply_github_proxy(&api_url, &proxy);
        if let Ok(resp) = http
            .get(&proxied_api)
            .header("Accept", "application/vnd.github+json")
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(parsed) = resp.json::<GhReleaseApi>().await {
                    return Ok(release_info_from_api(parsed, current_version));
                }
            }
        }

        // 2b. Try proxied github.com/releases/latest page/redirect to extract latest tag
        let proxied_page = apply_github_proxy(&latest_page, &proxy);
        match http
            .get(&proxied_page)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                let final_url = resp.url().to_string();
                let body = resp.text().await.unwrap_or_default();
                if let Some(tag) = extract_tag_from_release_page(&final_url, &body) {
                    let version = tag.trim_start_matches(['v', 'V']).to_string();
                    let is_newer = is_newer_version(current_version, &version);
                    return Ok(ReleaseInfo {
                        tag_name: tag.clone(),
                        version,
                        notes: String::new(),
                        html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"),
                        download_url: format!(
                            "https://github.com/{GITHUB_REPO}/releases/download/{tag}/{RELEASE_ASSET_NAME}"
                        ),
                        asset_size: None,
                        expected_sha256: None,
                        published_at: None,
                        is_newer,
                    });
                }
                errors.push(format!("Proxy {proxy}: no release tag"));
            }
            Ok(resp) => errors.push(format!("Proxy {proxy} HTTP {}", resp.status().as_u16())),
            Err(e) => errors.push(format!("Proxy {proxy}: {e}")),
        }
    }

    Err(errors.join(" | "))
}

/// Validates a downloaded DeskDo binary before staging/applying:
/// - Must be at least `MIN_VALID_EXE_BYTES` (rejects HTML error pages)
/// - When `require_pe_header` is true, first 2 bytes must be `"MZ"` (Windows PE executable)
/// - When `expected_sha256` is provided, SHA-256 digest must match exactly
pub fn validate_downloaded_binary(
    path: &Path,
    expected_sha256: Option<&str>,
    require_pe_header: bool,
) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Stat downloaded file failed: {e}"))?;
    if meta.len() < MIN_VALID_EXE_BYTES {
        return Err(format!(
            "Downloaded file is too small ({} bytes); proxy may have returned an error page",
            meta.len()
        ));
    }

    let mut file =
        std::fs::File::open(path).map_err(|e| format!("Open downloaded file failed: {e}"))?;
    let mut header = [0u8; 2];
    file.read_exact(&mut header)
        .map_err(|e| format!("Read file header failed: {e}"))?;
    if require_pe_header && &header != b"MZ" {
        return Err(
            "Downloaded file is not a valid Windows executable (missing MZ header)".to_string(),
        );
    }

    if let Some(expected) = expected_sha256 {
        let mut hasher = Sha256::new();
        hasher.update(header);
        let mut buf = [0u8; 32 * 1024];
        loop {
            let n = file
                .read(&mut buf)
                .map_err(|e| format!("Hash read failed: {e}"))?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        let actual = format!("{:x}", hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err(format!(
                "SHA256 mismatch (expected {}, got {actual})",
                expected.trim()
            ));
        }
    }

    Ok(())
}

/// Returns `true` when the directory containing the currently running `deskdo.exe` is writable
/// (i.e. in-place atomic self-update will succeed without admin privileges).
pub fn is_exe_dir_writable() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let probe = parent.join(".deskdo_write_probe");
            if std::fs::write(&probe, b"ok").is_ok() {
                let _ = std::fs::remove_file(&probe);
                return true;
            }
        }
    }
    false
}

/// Builds ordered download URL candidates:
/// 1. User's configured `github_proxy_url` (when non-empty)
/// 2. Any distinct backup mirror from `FALLBACK_GITHUB_PROXIES` (when proxy mode is active)
/// 3. Direct GitHub URL as final automatic fallback
pub fn build_download_candidates(download_url: &str, github_proxy_url: &str) -> Vec<(String, bool)> {
    let mut candidates: Vec<(String, bool)> = Vec::new();
    let trimmed = github_proxy_url.trim();
    if !trimmed.is_empty() {
        let primary = apply_github_proxy(download_url, trimmed);
        candidates.push((primary.clone(), true));
        for &mirror in FALLBACK_GITHUB_PROXIES {
            let alt = apply_github_proxy(download_url, mirror);
            if alt != primary && !candidates.iter().any(|(u, _)| u == &alt) {
                candidates.push((alt, true));
            }
        }
    }
    candidates.push((download_url.to_string(), false));
    candidates
}

/// Determines the preferred directory for staging downloaded updates:
/// prefers the current executable's directory (for atomic same-volume rename),
/// falling back to `fallback_dir/updates` if the exe directory is read-only.
pub fn resolve_staging_dir(fallback_dir: &Path) -> PathBuf {
    if is_exe_dir_writable() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                return parent.to_path_buf();
            }
        }
    }
    let dir = fallback_dir.join("updates");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Streams the latest `deskdo.exe` release asset into `staging_dir`, preferring `github_proxy_url`
/// when configured, failing over across backup mirrors, and falling back to direct GitHub.
pub async fn download_release_binary<F>(
    http: &Client,
    info: &ReleaseInfo,
    github_proxy_url: &str,
    staging_dir: &Path,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u64, Option<u64>, bool),
{
    let _ = std::fs::create_dir_all(staging_dir);
    let safe_tag: String = info
        .tag_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let part_path = staging_dir.join(format!("deskdo_update_{safe_tag}.exe.part"));
    let final_path = staging_dir.join(format!("deskdo_update_{safe_tag}.new.exe"));

    let candidates = build_download_candidates(&info.download_url, github_proxy_url);

    let mut errors: Vec<String> = Vec::new();
    for (url, via_proxy) in candidates {
        let _ = std::fs::remove_file(&part_path);
        tracing::info!(
            "Downloading DeskDo {} (via_proxy={}): {}",
            info.tag_name,
            via_proxy,
            url
        );

        let resp = match http
            .get(&url)
            .timeout(Duration::from_secs(180))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => {
                errors.push(format!(
                    "{} HTTP {}",
                    if via_proxy { "Proxy" } else { "GitHub" },
                    r.status().as_u16()
                ));
                continue;
            }
            Err(e) => {
                errors.push(format!("{}: {e}", if via_proxy { "Proxy" } else { "GitHub" }));
                continue;
            }
        };

        let total = resp.content_length().or(info.asset_size);
        let mut resp = resp;
        let mut file = match std::fs::File::create(&part_path) {
            Ok(f) => f,
            Err(e) => {
                return Err(format!(
                    "Cannot create update file {}: {e}",
                    part_path.display()
                ));
            }
        };

        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let mut stream_err: Option<String> = None;

        on_progress(0, total, via_proxy);
        loop {
            match resp.chunk().await {
                Ok(Some(chunk)) => {
                    if let Err(e) = file.write_all(&chunk) {
                        stream_err = Some(format!("Disk write failed: {e}"));
                        break;
                    }
                    downloaded += chunk.len() as u64;
                    if last_emit.elapsed() >= Duration::from_millis(80) {
                        last_emit = Instant::now();
                        on_progress(downloaded, total, via_proxy);
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    stream_err = Some(format!(
                        "{} stream error: {e}",
                        if via_proxy { "Proxy" } else { "GitHub" }
                    ));
                    break;
                }
            }
        }

        let _ = file.flush();
        drop(file);

        if let Some(err) = stream_err {
            let _ = std::fs::remove_file(&part_path);
            errors.push(err);
            continue;
        }

        on_progress(downloaded, total, via_proxy);

        if let Err(verr) = validate_downloaded_binary(
            &part_path,
            info.expected_sha256.as_deref(),
            true,
        ) {
            let _ = std::fs::remove_file(&part_path);
            errors.push(format!(
                "{} validation failed: {verr}",
                if via_proxy { "Proxy" } else { "GitHub" }
            ));
            continue;
        }

        let _ = std::fs::remove_file(&final_path);
        std::fs::rename(&part_path, &final_path)
            .map_err(|e| format!("Failed to finalize update file: {e}"))?;
        tracing::info!("DeskDo update staged cleanly at {}", final_path.display());
        return Ok(final_path);
    }

    Err(errors.join(" | "))
}

/// Computes the temporary backup path used when swapping the running executable in-place.
pub fn old_exe_backup_path(current_exe: &Path) -> PathBuf {
    let stem = current_exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("deskdo");
    let ext = current_exe
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let file_name = if ext.is_empty() {
        format!("{stem}.old")
    } else {
        format!("{stem}.old.{ext}")
    };
    current_exe.with_file_name(file_name)
}

/// Atomically swaps `current_exe` with `staged_path` (keeping `old_exe` temporarily until the new
/// process deletes it), with automatic rollback if anything fails.
pub fn swap_executable_in_place(current_exe: &Path, staged_path: &Path) -> Result<PathBuf, String> {
    if !staged_path.exists() {
        return Err(format!(
            "Staged update file not found: {}",
            staged_path.display()
        ));
    }
    let old_exe = old_exe_backup_path(current_exe);
    if old_exe.exists() {
        let _ = std::fs::remove_file(&old_exe);
    }

    // If staged_path lives on a different directory/volume than current_exe, copy it next to
    // current_exe first so the final swap is an atomic same-volume rename.
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Cannot determine current executable directory".to_string())?;
    let local_staged = if staged_path.parent() == Some(exe_dir) {
        staged_path.to_path_buf()
    } else {
        let temp_local = exe_dir.join("deskdo_update_staged.tmp.exe");
        std::fs::copy(staged_path, &temp_local).map_err(|e| {
            format!(
                "Cannot write to application directory {} (try running from a writable folder): {e}",
                exe_dir.display()
            )
        })?;
        let _ = std::fs::remove_file(staged_path);
        temp_local
    };

    // On Windows, renaming a running executable on the same volume is permitted even while open.
    std::fs::rename(current_exe, &old_exe).map_err(|e| {
        format!(
            "Cannot rename current binary {} -> {}: {e}",
            current_exe.display(),
            old_exe.display()
        )
    })?;

    if let Err(e) = std::fs::rename(&local_staged, current_exe) {
        // Immediate rollback so the user is never left without deskdo.exe
        let _ = std::fs::rename(&old_exe, current_exe);
        return Err(format!(
            "Cannot move updated binary into place (rolled back): {e}"
        ));
    }

    Ok(old_exe)
}

/// Applies the staged update in-place and launches the updated binary with `--cleanup-old-exe`
/// so the new version immediately deletes the previous executable once this process exits.
pub fn apply_staged_update_and_spawn(
    staged_path: &Path,
    data_dir_override: Option<&Path>,
) -> Result<(), String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot resolve current executable: {e}"))?;
    let old_exe = swap_executable_in_place(&current_exe, staged_path)?;

    let mut cmd = std::process::Command::new(&current_exe);
    if let Some(dir) = data_dir_override {
        cmd.arg("--data-dir").arg(dir);
    }
    cmd.arg("--cleanup-old-exe").arg(&old_exe);

    match cmd.spawn() {
        Ok(_) => {
            tracing::info!(
                "Spawned updated DeskDo binary {}; old binary {} scheduled for deletion",
                current_exe.display(),
                old_exe.display()
            );
            Ok(())
        }
        Err(e) => {
            // Rollback if spawning failed
            let failed_new = current_exe.with_file_name("deskdo_failed_update.exe");
            let _ = std::fs::rename(&current_exe, &failed_new);
            let _ = std::fs::rename(&old_exe, &current_exe);
            let _ = std::fs::remove_file(&failed_new);
            Err(format!("Failed to launch updated DeskDo (rolled back): {e}"))
        }
    }
}

/// Removes the previous executable passed via `--cleanup-old-exe` (retrying briefly while the
/// exiting old process releases its Windows file lock) and sweeps any stale `.old.exe` / `.part`
/// update files from the executable directory.
pub fn cleanup_old_binaries_on_startup(explicit_old_exe: Option<&Path>) {
    if let Some(old_path) = explicit_old_exe {
        for attempt in 0..25 {
            if !old_path.exists() {
                break;
            }
            match std::fs::remove_file(old_path) {
                Ok(()) => {
                    tracing::info!(
                        "Deleted previous DeskDo version after update: {}",
                        old_path.display()
                    );
                    break;
                }
                Err(_) if attempt < 24 => {
                    std::thread::sleep(Duration::from_millis(120));
                }
                Err(e) => {
                    tracing::warn!(
                        "Could not immediately delete previous binary {}: {e}",
                        old_path.display()
                    );
                }
            }
        }
    }

    // Best-effort sweep for any leftover `.old.exe`, `.part`, or `.new.exe` in the exe directory
    if let Ok(exe) = std::env::current_exe() {
        let default_old = old_exe_backup_path(&exe);
        if default_old.exists() && explicit_old_exe != Some(default_old.as_path()) {
            let _ = std::fs::remove_file(&default_old);
        }
        if let Some(dir) = exe.parent() {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if name.starts_with("deskdo_update_")
                        && (name.ends_with(".part") || name.ends_with(".tmp.exe"))
                    {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
    }
}
