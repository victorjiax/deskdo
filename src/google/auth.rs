use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

const AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const REVOKE_ENDPOINT: &str = "https://oauth2.googleapis.com/revoke";
pub const TASKS_API_BASE: &str = "https://tasks.googleapis.com/tasks/v1";
pub const CALENDAR_API_BASE: &str = "https://www.googleapis.com/calendar/v3";

/// Resolves an optional personal Google API reverse-proxy mirror (e.g. Cloudflare Worker)
/// into `(token_url, tasks_base, calendar_base)` routed via `/oauth2/token`, `/tasks/v1`, `/calendar/v3`.
pub fn resolve_google_endpoints(mirror_url: &str) -> Option<(String, String, String)> {
    let raw = mirror_url.trim().trim_end_matches('/');
    if raw.is_empty() {
        return None;
    }
    let base = if raw.starts_with("http://") || raw.starts_with("https://") {
        raw.to_string()
    } else {
        format!("https://{raw}")
    };
    Some((
        format!("{base}/oauth2/token"),
        format!("{base}/tasks/v1"),
        format!("{base}/calendar/v3"),
    ))
}

pub const GOOGLE_CLOUD_CREDENTIALS_URL: &str = "https://console.cloud.google.com/apis/credentials";
pub const GOOGLE_OAUTH_AUDIENCE_URL: &str = "https://console.cloud.google.com/auth/audience";
pub const GOOGLE_CALENDAR_API_URL: &str =
    "https://console.cloud.google.com/apis/library/calendar-json.googleapis.com";
pub const GOOGLE_TASKS_API_URL: &str =
    "https://console.cloud.google.com/apis/library/tasks.googleapis.com";

/// Optional build-time default Desktop OAuth Client ID/Secret (set via CI secrets
/// `DESKDO_DEFAULT_GOOGLE_CLIENT_ID` / `DESKDO_DEFAULT_GOOGLE_CLIENT_SECRET` so official
/// releases work with 0-config 1-click browser sign-in out of the box).
pub fn builtin_google_client_id() -> Option<&'static str> {
    option_env!("DESKDO_DEFAULT_GOOGLE_CLIENT_ID")
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub fn builtin_google_client_secret() -> Option<&'static str> {
    option_env!("DESKDO_DEFAULT_GOOGLE_CLIENT_SECRET")
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

#[derive(Debug, Deserialize)]
struct GoogleDesktopCredWrapper {
    installed: Option<GoogleDesktopCredInner>,
    web: Option<GoogleDesktopCredInner>,
}

#[derive(Debug, Deserialize)]
struct GoogleDesktopCredInner {
    client_id: String,
    client_secret: Option<String>,
}

/// Parses a Google Cloud Console downloaded `client_secret_*.json` payload
/// into `(client_id, client_secret)`.
pub fn parse_google_credentials_json(raw: &str) -> Option<(String, String)> {
    let parsed: GoogleDesktopCredWrapper = serde_json::from_str(raw.trim()).ok()?;
    let inner = parsed.installed.or(parsed.web)?;
    let id = inner.client_id.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let secret = inner.client_secret.unwrap_or_default().trim().to_string();
    Some((id, secret))
}

/// Scans legacy OS AppData config (`%APPDATA%\deskdo\DeskDo\data\config.json` etc.) for saved
/// Google OAuth Client ID & Secret from pre-portable DeskDo versions.
pub fn auto_detect_credentials_from_legacy_config() -> Option<(String, String)> {
    let proj = directories::ProjectDirs::from("io", "deskdo", "DeskDo")?;
    let candidates = [
        proj.data_dir().join("config.json"),
        proj.config_dir().join("config.json"),
    ];
    for path in candidates {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<crate::config::AppConfig>(&raw) {
                let id = cfg.google_client_id.trim().to_string();
                if !id.is_empty() {
                    return Some((id, cfg.google_client_secret.trim().to_string()));
                }
            }
        }
    }
    None
}

/// Automatically scans DeskDo's data dir, executable folder, Downloads, and Desktop for the newest
/// Google Cloud `client_secret*.json` file so users don't have to copy-paste Client IDs manually.
pub fn auto_detect_credentials_in_downloads(
    extra_dir: Option<&std::path::Path>,
) -> Option<(String, String, std::path::PathBuf)> {
    let mut dirs = Vec::new();
    if let Some(d) = extra_dir {
        dirs.push(d.to_path_buf());
    }
    if let Some(exe_dir) = crate::storage::LocalStore::exe_dir() {
        if !dirs.contains(&exe_dir) {
            dirs.push(exe_dir);
        }
    }
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(dl) = user_dirs.download_dir() {
            dirs.push(dl.to_path_buf());
        }
        if let Some(desk) = user_dirs.desktop_dir() {
            dirs.push(desk.to_path_buf());
        }
    }

    let mut candidates: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_lowercase();
            if lower.ends_with(".json")
                && (lower.starts_with("client_secret") || lower.contains("google") || lower.contains("deskdo"))
            {
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                candidates.push((modified, path));
            }
        }
    }

    // Prefer newest downloaded credential file
    candidates.sort_by_key(|item| std::cmp::Reverse(item.0));
    for (_, path) in candidates {
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Some((id, secret)) = parse_google_credentials_json(&content) {
                return Some((id, secret, path));
            }
        }
    }
    None
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("Missing Google OAuth Client ID. Configure or import client_secret.json in Settings.")]
    MissingClientId,
    #[error("Network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("I/O error during local OAuth callback: {0}")]
    Io(#[from] std::io::Error),
    #[error("OAuth authorization failed: {0}")]
    OAuth(String),
    #[error("Token expired and no refresh token is available; please sign in again.")]
    RefreshUnavailable,
    #[error("Timed out waiting for Google sign-in in browser.")]
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub scope: String,
    /// Saved alongside tokens in Windows Credential Manager (DPAPI) so refreshing never
    /// loses the OAuth Client ID/Secret even if `deskdo.exe` is moved to a new portable folder.
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
}

impl StoredTokens {
    pub fn is_expired_or_expiring(&self) -> bool {
        Utc::now() + Duration::seconds(60) >= self.expires_at
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: i64,
    refresh_token: Option<String>,
    scope: Option<String>,
    #[allow(dead_code)]
    token_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OAuthErrorBody {
    error: Option<String>,
    error_description: Option<String>,
}

/// Generate PKCE verifier and S256 challenge per RFC 7636.
pub fn generate_pkce() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);
    (verifier, challenge)
}

fn generate_state() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn build_scopes(calendar_read_only: bool) -> &'static str {
    if calendar_read_only {
        "https://www.googleapis.com/auth/tasks https://www.googleapis.com/auth/calendar.calendarlist.readonly https://www.googleapis.com/auth/calendar.events.readonly"
    } else {
        "https://www.googleapis.com/auth/tasks https://www.googleapis.com/auth/calendar.calendarlist.readonly https://www.googleapis.com/auth/calendar.events"
    }
}

/// Runs the Google OAuth 2.0 Desktop Loopback PKCE flow:
/// 1. Starts a temporary HTTP server on `127.0.0.1:<ephemeral_port>`.
/// 2. Opens the Google authorization page in the user's default browser.
/// 3. Captures the `code` + `state` callback and exchanges it for tokens.
pub async fn sign_in_interactive_with_mirror(
    http: &Client,
    direct_http: Option<&Client>,
    client_id: &str,
    client_secret: &str,
    calendar_read_only: bool,
    mirror_url: &str,
) -> Result<StoredTokens, AuthError> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(AuthError::MissingClientId);
    }

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/oauth2callback");

    let (code_verifier, code_challenge) = generate_pkce();
    let state = generate_state();
    let scopes = build_scopes(calendar_read_only);

    let mut auth_url = Url::parse(AUTH_ENDPOINT).expect("valid auth endpoint");
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", scopes)
        .append_pair("code_challenge", &code_challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", &state)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent");

    if let Err(err) = open::that(auth_url.as_str()) {
        tracing::warn!("Could not automatically open browser ({err}); URL: {auth_url}");
    }

    // Wait up to 3 minutes for the browser redirect
    let code = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        await_loopback_code(listener, &state),
    )
    .await
    .map_err(|_| AuthError::Timeout)??;

    let res = exchange_code(
        http,
        TOKEN_ENDPOINT,
        client_id,
        client_secret.trim(),
        &code,
        &code_verifier,
        &redirect_uri,
        scopes,
    )
    .await;
    if let Err(AuthError::Http(_)) = &res {
        if let Some((mirror_token_url, _, _)) = resolve_google_endpoints(mirror_url) {
            tracing::warn!("Google token exchange failed via primary route; falling back to personal mirror");
            let fallback_client = direct_http.unwrap_or(http);
            return exchange_code(
                fallback_client,
                &mirror_token_url,
                client_id,
                client_secret.trim(),
                &code,
                &code_verifier,
                &redirect_uri,
                scopes,
            )
            .await;
        }
    }
    res
}

pub async fn sign_in_interactive(
    http: &Client,
    client_id: &str,
    client_secret: &str,
    calendar_read_only: bool,
) -> Result<StoredTokens, AuthError> {
    sign_in_interactive_with_mirror(http, None, client_id, client_secret, calendar_read_only, "").await
}

async fn await_loopback_code(listener: TcpListener, expected_state: &str) -> Result<String, AuthError> {
    loop {
        let (mut socket, _) = listener.accept().await?;
        let mut buf = vec![0u8; 4096];
        let n = socket.read(&mut buf).await?;
        if n == 0 {
            continue;
        }
        let req = String::from_utf8_lossy(&buf[..n]);
        let first_line = req.lines().next().unwrap_or_default();
        let path = first_line.split_whitespace().nth(1).unwrap_or("/");
        if !path.starts_with("/oauth2callback") {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found";
            let _ = socket.write_all(resp.as_bytes()).await;
            continue;
        }

        let parsed = Url::parse(&format!("http://localhost{path}"))
            .map_err(|e| AuthError::OAuth(e.to_string()))?;

        let mut code = None;
        let mut state = None;
        let mut error = None;
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "code" => code = Some(v.into_owned()),
                "state" => state = Some(v.into_owned()),
                "error" => error = Some(v.into_owned()),
                _ => {}
            }
        }

        if let Some(err_val) = error {
            let (title, detail) = if err_val == "access_denied" {
                (
                    "Google 授权被拒绝 (403 access_denied)",
                    "OAuth 应用处于「测试 (Testing)」状态时，必须在 Google Cloud Console → Google Auth Platform → 目标对象 (Audience) → 测试用户 (Test users) 中添加你的 Gmail 邮箱后再登录。",
                )
            } else {
                (
                    "Google 授权已取消 / Authorization Cancelled",
                    "You can close this tab and retry in DeskDo.",
                )
            };
            let html = callback_html(false, title, &format!("{detail} (error={err_val})"));
            send_html(&mut socket, &html).await;
            if err_val == "access_denied" {
                return Err(AuthError::OAuth(
                    "403 access_denied：请在 Google Cloud Console → Audience → 测试用户(Test users) 中添加你的 Gmail 邮箱".into(),
                ));
            }
            return Err(AuthError::OAuth(err_val));
        }

        if state.as_deref() != Some(expected_state) {
            let html = callback_html(
                false,
                "安全校验失败 / State Mismatch",
                "OAuth state mismatch. Please retry from DeskDo.",
            );
            send_html(&mut socket, &html).await;
            return Err(AuthError::OAuth("state mismatch".into()));
        }

        let Some(auth_code) = code else {
            let html = callback_html(
                false,
                "缺少授权码 / Missing Code",
                "No authorization code received.",
            );
            send_html(&mut socket, &html).await;
            return Err(AuthError::OAuth("missing code parameter".into()));
        };

        let html = callback_html(
            true,
            "已连接到 DeskDo / Connected to DeskDo",
            "授权成功！你可以关闭此浏览器标签并返回 DeskDo。",
        );
        send_html(&mut socket, &html).await;
        return Ok(auth_code);
    }
}

async fn send_html(socket: &mut tokio::net::TcpStream, html: &str) {
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = socket.write_all(response.as_bytes()).await;
    let _ = socket.shutdown().await;
}

fn callback_html(ok: bool, title: &str, subtitle: &str) -> String {
    let color = if ok { "#10b981" } else { "#ef4444" };
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>DeskDo OAuth</title>
<style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#0f172a;color:#f8fafc;font-family:system-ui,-apple-system,Segoe UI,sans-serif}}
.card{{max-width:440px;padding:32px;border-radius:16px;background:#1e293b;border:1px solid #334155;text-align:center;box-shadow:0 20px 50px rgba(0,0,0,.4)}}
.dot{{width:48px;height:48px;border-radius:999px;background:{color};margin:0 auto 16px;display:grid;place-items:center;font-size:24px;font-weight:700}}
h1{{font-size:20px;margin:0 0 8px}}p{{color:#cbd5e1;font-size:14px;line-height:1.6;margin:0}}</style></head>
<body><div class="card"><div class="dot">{icon}</div><h1>{title}</h1><p>{subtitle}</p></div></body></html>"#,
        icon = if ok { "✓" } else { "!" }
    )
}

#[allow(clippy::too_many_arguments)]
async fn exchange_code(
    http: &Client,
    token_endpoint: &str,
    client_id: &str,
    client_secret: &str,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
    default_scope: &str,
) -> Result<StoredTokens, AuthError> {
    let mut form: Vec<(&str, &str)> = vec![
        ("client_id", client_id),
        ("code", code),
        ("code_verifier", code_verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];
    if !client_secret.is_empty() {
        form.push(("client_secret", client_secret));
    }

    let resp = http.post(token_endpoint).form(&form).send().await?;
    if !resp.status().is_success() {
        let err_body: OAuthErrorBody = resp.json().await.unwrap_or(OAuthErrorBody {
            error: Some("token_exchange_failed".into()),
            error_description: None,
        });
        return Err(AuthError::OAuth(format!(
            "{}: {}",
            err_body.error.unwrap_or_default(),
            err_body.error_description.unwrap_or_default()
        )));
    }

    let body: TokenResponse = resp.json().await?;
    Ok(StoredTokens {
        access_token: body.access_token,
        refresh_token: body.refresh_token,
        expires_at: Utc::now() + Duration::seconds(body.expires_in.max(60)),
        scope: body.scope.unwrap_or_else(|| default_scope.to_string()),
        client_id: Some(client_id.to_string()),
        client_secret: if client_secret.is_empty() {
            None
        } else {
            Some(client_secret.to_string())
        },
    })
}

pub async fn refresh_access_token(
    http: &Client,
    client_id: &str,
    client_secret: &str,
    tokens: &StoredTokens,
) -> Result<StoredTokens, AuthError> {
    refresh_access_token_with_url(http, TOKEN_ENDPOINT, client_id, client_secret, tokens).await
}

pub async fn refresh_access_token_with_url(
    http: &Client,
    token_endpoint: &str,
    client_id: &str,
    client_secret: &str,
    tokens: &StoredTokens,
) -> Result<StoredTokens, AuthError> {
    let mut eff_id = client_id.trim().to_string();
    let mut eff_secret = client_secret.trim().to_string();

    if eff_id.is_empty() {
        if let Some(saved_id) = tokens.client_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            eff_id = saved_id.to_string();
            if eff_secret.is_empty() {
                eff_secret = tokens.client_secret.clone().unwrap_or_default();
            }
        } else if let Some((id, sec)) = auto_detect_credentials_from_legacy_config() {
            eff_id = id;
            eff_secret = sec;
        } else if let Some((id, sec, _)) = auto_detect_credentials_in_downloads(None) {
            eff_id = id;
            eff_secret = sec;
        }
    }

    if eff_id.is_empty() {
        return Err(AuthError::MissingClientId);
    }
    let Some(refresh_token) = tokens.refresh_token.as_deref() else {
        return Err(AuthError::RefreshUnavailable);
    };

    let mut form: Vec<(&str, &str)> = vec![
        ("client_id", eff_id.as_str()),
        ("refresh_token", refresh_token),
        ("grant_type", "refresh_token"),
    ];
    if !eff_secret.is_empty() {
        form.push(("client_secret", eff_secret.as_str()));
    }

    let resp = http.post(token_endpoint).form(&form).send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(AuthError::OAuth(format!("Refresh failed ({status}): {text}")));
    }

    let body: TokenResponse = resp.json().await?;
    Ok(StoredTokens {
        access_token: body.access_token,
        refresh_token: body.refresh_token.or_else(|| tokens.refresh_token.clone()),
        expires_at: Utc::now() + Duration::seconds(body.expires_in.max(60)),
        scope: body.scope.unwrap_or_else(|| tokens.scope.clone()),
        client_id: Some(eff_id),
        client_secret: if eff_secret.is_empty() {
            None
        } else {
            Some(eff_secret)
        },
    })
}

pub async fn revoke_token(http: &Client, token: &str) {
    let _ = http
        .post(REVOKE_ENDPOINT)
        .form(&[("token", token)])
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_verifier_and_challenge_are_url_safe() {
        let (verifier, challenge) = generate_pkce();
        assert!(verifier.len() >= 43);
        assert!(challenge.len() >= 43);
        assert!(!verifier.contains('='));
        assert!(!challenge.contains('='));
    }

    #[test]
    fn parses_google_desktop_client_secret_json() {
        let json = r#"{"installed":{"client_id":"123-abc.apps.googleusercontent.com","client_secret":"GOCSPX-xyz"}}"#;
        let (id, secret) = parse_google_credentials_json(json).unwrap();
        assert_eq!(id, "123-abc.apps.googleusercontent.com");
        assert_eq!(secret, "GOCSPX-xyz");
    }

    #[test]
    fn stored_tokens_client_id_backcompat_roundtrip() {
        // Legacy token JSON saved by older builds (without client_id/client_secret fields)
        let legacy = r#"{"access_token":"at","refresh_token":"rt","expires_at":"2026-12-28T00:00:00Z","scope":"tasks"}"#;
        let parsed: StoredTokens = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.access_token, "at");
        assert_eq!(parsed.client_id, None);
        assert_eq!(parsed.client_secret, None);

        // New token JSON preserves client_id & client_secret across portable exe moves
        let modern = StoredTokens {
            access_token: "at2".into(),
            refresh_token: Some("rt2".into()),
            expires_at: Utc::now(),
            scope: "tasks".into(),
            client_id: Some("cid-123.apps.googleusercontent.com".into()),
            client_secret: Some("sec-456".into()),
        };
        let ser = serde_json::to_string(&modern).unwrap();
        let back: StoredTokens = serde_json::from_str(&ser).unwrap();
        assert_eq!(back.client_id.as_deref(), Some("cid-123.apps.googleusercontent.com"));
        assert_eq!(back.client_secret.as_deref(), Some("sec-456"));
    }
}
