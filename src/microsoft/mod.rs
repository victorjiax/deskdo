//! Pure-Rust Microsoft To Do (Outlook Tasks) OAuth 2.0 PKCE & Microsoft Graph v1.0 sync client.
//! Uses zero extra crates (reuses DeskDo's existing `reqwest`, `tokio`, `sha2`, `base64`, `url`).

use crate::google::auth::StoredTokens;
use crate::model::{
    PendingOp, PendingOpRecord, TaskItem, TaskList, TaskPriority, TaskQuadrant, TaskRecurrence,
    TaskStatus,
};
use crate::storage::{
    extract_quadrant_from_notes, extract_recurrence_from_notes, strip_metadata_from_notes,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Local, NaiveDate, NaiveTime, Utc};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const MS_LIST_PREFIX: &str = "ms-list::";
pub const MS_TASK_PREFIX: &str = "ms-task::";

const MS_AUTH_ENDPOINT: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
const MS_TOKEN_ENDPOINT: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
const MS_GRAPH_BASE: &str = "https://graph.microsoft.com/v1.0";
const MS_SCOPES: &str = "Tasks.ReadWrite User.Read offline_access";

pub fn is_ms_list_id(id: &str) -> bool {
    id.starts_with(MS_LIST_PREFIX)
}

pub fn is_ms_task_id(id: &str) -> bool {
    id.starts_with(MS_TASK_PREFIX)
}

pub fn wrap_ms_list_id(raw: &str) -> String {
    format!("{MS_LIST_PREFIX}{raw}")
}

pub fn unwrap_ms_list_id(id: &str) -> Option<&str> {
    id.strip_prefix(MS_LIST_PREFIX)
}

pub fn wrap_ms_task_id(raw_list: &str, raw_task: &str) -> String {
    format!("{MS_TASK_PREFIX}{raw_list}::{raw_task}")
}

pub fn unwrap_ms_task_id(id: &str) -> Option<(&str, &str)> {
    let rest = id.strip_prefix(MS_TASK_PREFIX)?;
    rest.split_once("::")
}

#[derive(Debug)]
pub struct MsSyncSnapshot {
    pub account_email: Option<String>,
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub remaining_ms_ops: Vec<PendingOpRecord>,
    pub synced_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct MsTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    scope: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

fn random_url_safe(len_bytes: usize) -> String {
    let mut bytes = vec![0u8; len_bytes];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    let hash = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash)
}

/// Interactive browser PKCE OAuth 2.0 flow for Microsoft personal (Outlook.com/Hotmail/Live)
/// and Microsoft 365 work/school accounts (`http://localhost:<port>/oauth2callback`).
pub async fn sign_in_interactive(http: &Client, client_id: &str) -> Result<StoredTokens, String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err(
            "缺少 Microsoft Azure Client ID：请在「设置 → 账号与同步 → Outlook / Microsoft To Do」填入应用 ID。"
                .to_string(),
        );
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("无法启动本地 OAuth 回调端口：{e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("获取回调端口失败：{e}"))?
        .port();
    let redirect_uri = format!("http://localhost:{port}");

    let verifier = random_url_safe(32);
    let challenge = pkce_challenge(&verifier);
    let state = random_url_safe(16);

    let mut auth_url = url::Url::parse(MS_AUTH_ENDPOINT).map_err(|e| e.to_string())?;
    auth_url
        .query_pairs_mut()
        .append_pair("client_id", cid)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_mode", "query")
        .append_pair("scope", MS_SCOPES)
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");

    open::that(auth_url.as_str()).map_err(|e| format!("打开浏览器失败：{e}"))?;

    let (mut stream, _) = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        listener.accept(),
    )
    .await
    .map_err(|_| "等待 Microsoft 登录回调超时（3 分钟），请重试。".to_string())?
    .map_err(|e| format!("接收回调失败：{e}"))?;

    let mut buf = vec![0u8; 4096];
    let n = stream.read(&mut buf).await.unwrap_or(0);
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("/");
    let parsed = url::Url::parse(&format!("http://localhost{path_and_query}"))
        .map_err(|e| format!("解析回调 URL 失败：{e}"))?;

    let mut code = None;
    let mut returned_state = None;
    let mut err_param = None;
    let mut err_desc = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => returned_state = Some(v.into_owned()),
            "error" => err_param = Some(v.into_owned()),
            "error_description" => err_desc = Some(v.into_owned()),
            _ => {}
        }
    }

    let ok_html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
        <html><body style='font-family:Segoe UI,sans-serif;background:#1D2026;color:#F1F5F9;display:flex;align-items:center;justify-content:center;height:100vh;margin:0'>\
        <div style='background:#262A32;padding:32px 40px;border-radius:18px;text-align:center;border:1px solid rgba(255,255,255,0.12)'>\
        <h2 style='margin:0 0 8px;color:#10B981'>DeskDo 授权成功</h2>\
        <p style='margin:0;color:#94A3B8'>Microsoft To Do 已连接，现在可以关闭此页面返回 DeskDo。</p>\
        </div></body></html>";
    let _ = stream.write_all(ok_html.as_bytes()).await;

    if let Some(err) = err_param {
        let desc = err_desc.unwrap_or_default();
        return Err(format!("Microsoft 授权被拒绝：{err} {desc}"));
    }
    if returned_state.as_deref() != Some(state.as_str()) {
        return Err("Microsoft OAuth state 校验失败，请重新登录。".to_string());
    }
    let code = code.ok_or_else(|| "Microsoft 回调中缺少授权码 code。".to_string())?;

    let params = [
        ("client_id", cid),
        ("scope", MS_SCOPES),
        ("code", code.as_str()),
        ("redirect_uri", redirect_uri.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier.as_str()),
    ];

    let resp = http
        .post(MS_TOKEN_ENDPOINT)
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("换取 Microsoft Token 失败：{e}"))?;
    let body: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析 Microsoft Token 响应失败：{e}"))?;
    if let Some(err) = body.error {
        return Err(format!(
            "Microsoft Token 错误：{err} ({})",
            body.error_description.unwrap_or_default()
        ));
    }

    let expires_at = Utc::now() + Duration::seconds(body.expires_in.unwrap_or(3600));
    Ok(StoredTokens {
        access_token: body.access_token,
        refresh_token: body.refresh_token,
        expires_at,
        scope: body.scope.unwrap_or_else(|| MS_SCOPES.to_string()),
        client_id: Some(cid.to_string()),
        client_secret: None,
    })
}

pub async fn refresh_access_token(
    http: &Client,
    client_id: &str,
    prev: &StoredTokens,
) -> Result<StoredTokens, String> {
    let cid = if !client_id.trim().is_empty() {
        client_id.trim()
    } else {
        prev.client_id.as_deref().unwrap_or("").trim()
    };
    if cid.is_empty() {
        return Err("缺少 Microsoft Azure Client ID，无法刷新 Token。".to_string());
    }
    let rt = prev
        .refresh_token
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "缺少 Microsoft Refresh Token，请重新登录。".to_string())?;

    let params = [
        ("client_id", cid),
        ("scope", MS_SCOPES),
        ("refresh_token", rt),
        ("grant_type", "refresh_token"),
    ];
    let resp = http
        .post(MS_TOKEN_ENDPOINT)
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("刷新 Microsoft Token 失败：{e}"))?;
    let body: MsTokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("解析 Microsoft Refresh 响应失败：{e}"))?;
    if let Some(err) = body.error {
        return Err(format!(
            "Microsoft 刷新授权失败：{err} ({})",
            body.error_description.unwrap_or_default()
        ));
    }
    Ok(StoredTokens {
        access_token: body.access_token,
        refresh_token: body.refresh_token.or_else(|| prev.refresh_token.clone()),
        expires_at: Utc::now() + Duration::seconds(body.expires_in.unwrap_or(3600)),
        scope: body.scope.unwrap_or_else(|| prev.scope.clone()),
        client_id: Some(cid.to_string()),
        client_secret: None,
    })
}

#[derive(Deserialize)]
struct GraphUser {
    mail: Option<String>,
    #[serde(rename = "userPrincipalName")]
    user_principal_name: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct GraphListCollection<T> {
    value: Vec<T>,
}

#[derive(Deserialize)]
struct GraphTodoList {
    id: String,
    #[serde(rename = "displayName")]
    display_name: String,
}

#[derive(Deserialize, Serialize, Default)]
struct GraphItemBody {
    content: Option<String>,
    #[serde(rename = "contentType")]
    content_type: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct GraphDateTimeZone {
    #[serde(rename = "dateTime")]
    date_time: String,
    #[serde(rename = "timeZone")]
    time_zone: String,
}

#[derive(Deserialize)]
struct GraphTodoTask {
    id: String,
    title: String,
    status: Option<String>,
    importance: Option<String>,
    body: Option<GraphItemBody>,
    #[serde(rename = "dueDateTime")]
    due_date_time: Option<GraphDateTimeZone>,
    #[serde(rename = "lastModifiedDateTime")]
    last_modified_date_time: Option<String>,
}

#[derive(Serialize)]
struct GraphCreateTaskPayload {
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<GraphItemBody>,
    #[serde(rename = "dueDateTime", skip_serializing_if = "Option::is_none")]
    due_date_time: Option<GraphDateTimeZone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
}

/// Performs a full bidirectional Microsoft To Do sync (flushing queued MS ops + pulling lists/tasks).
pub async fn perform_ms_todo_sync(
    http: &Client,
    client_id: &str,
    tokens: StoredTokens,
    pending_ops: &[PendingOpRecord],
    local_priorities: &HashMap<String, TaskPriority>,
    local_quadrants: &HashMap<String, TaskQuadrant>,
    local_reminder_times: &HashMap<String, NaiveTime>,
) -> Result<MsSyncSnapshot, String> {
    let tokens = if tokens.is_expired_or_expiring() {
        let refreshed = refresh_access_token(http, client_id, &tokens).await?;
        let _ = crate::platform::save_ms_oauth_tokens(&refreshed);
        refreshed
    } else {
        tokens
    };
    let bearer = tokens.access_token.as_str();

    // 1. Flush queued MS To Do pending operations
    let mut remaining_ms_ops = Vec::new();
    for mut rec in pending_ops.iter().cloned() {
        let handled = match &rec.op {
            PendingOp::CreateTask {
                list_id,
                title,
                notes,
                due_date,
                ..
            } if is_ms_list_id(list_id) => {
                let raw_list = unwrap_ms_list_id(list_id).unwrap_or("");
                let payload = GraphCreateTaskPayload {
                    title: title.clone(),
                    body: notes.as_ref().map(|n| GraphItemBody {
                        content: Some(n.clone()),
                        content_type: Some("text".to_string()),
                    }),
                    due_date_time: due_date.map(|d| GraphDateTimeZone {
                        date_time: format!("{}T00:00:00", d.format("%Y-%m-%d")),
                        time_zone: "UTC".to_string(),
                    }),
                    status: None,
                };
                let url = format!("{MS_GRAPH_BASE}/me/todo/lists/{raw_list}/tasks");
                let r = http
                    .post(&url)
                    .bearer_auth(bearer)
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| e.to_string());
                match r {
                    Ok(resp) if resp.status().is_success() => Ok(()),
                    Ok(resp) => Err(format!("HTTP {}", resp.status())),
                    Err(e) => Err(e),
                }
            }
            PendingOp::UpdateTask {
                list_id,
                task_id,
                title,
                notes,
                due_date,
                status,
            } if is_ms_list_id(list_id) || is_ms_task_id(task_id) => {
                let (raw_list, raw_task) = unwrap_ms_task_id(task_id)
                    .map(|(l, t)| (l.to_string(), t.to_string()))
                    .unwrap_or_else(|| {
                        (
                            unwrap_ms_list_id(list_id).unwrap_or("").to_string(),
                            task_id.clone(),
                        )
                    });
                let payload = GraphCreateTaskPayload {
                    title: title.clone(),
                    body: notes.as_ref().map(|n| GraphItemBody {
                        content: Some(n.clone()),
                        content_type: Some("text".to_string()),
                    }),
                    due_date_time: due_date.map(|d| GraphDateTimeZone {
                        date_time: format!("{}T00:00:00", d.format("%Y-%m-%d")),
                        time_zone: "UTC".to_string(),
                    }),
                    status: Some(
                        if *status == TaskStatus::Completed {
                            "completed"
                        } else {
                            "notStarted"
                        }
                        .to_string(),
                    ),
                };
                let url = format!("{MS_GRAPH_BASE}/me/todo/lists/{raw_list}/tasks/{raw_task}");
                let r = http
                    .patch(&url)
                    .bearer_auth(bearer)
                    .json(&payload)
                    .send()
                    .await
                    .map_err(|e| e.to_string());
                match r {
                    Ok(resp) if resp.status().is_success() => Ok(()),
                    Ok(resp) => Err(format!("HTTP {}", resp.status())),
                    Err(e) => Err(e),
                }
            }
            PendingOp::DeleteTask { list_id, task_id }
                if is_ms_list_id(list_id) || is_ms_task_id(task_id) =>
            {
                let (raw_list, raw_task) = unwrap_ms_task_id(task_id)
                    .map(|(l, t)| (l.to_string(), t.to_string()))
                    .unwrap_or_else(|| {
                        (
                            unwrap_ms_list_id(list_id).unwrap_or("").to_string(),
                            task_id.clone(),
                        )
                    });
                let url = format!("{MS_GRAPH_BASE}/me/todo/lists/{raw_list}/tasks/{raw_task}");
                let r = http
                    .delete(&url)
                    .bearer_auth(bearer)
                    .send()
                    .await
                    .map_err(|e| e.to_string());
                match r {
                    Ok(resp) if resp.status().is_success() || resp.status().as_u16() == 404 => {
                        Ok(())
                    }
                    Ok(resp) => Err(format!("HTTP {}", resp.status())),
                    Err(e) => Err(e),
                }
            }
            _ => continue,
        };

        if let Err(e) = handled {
            rec.attempts += 1;
            rec.last_error = Some(e);
            if rec.attempts < 5 {
                remaining_ms_ops.push(rec);
            }
        }
    }

    // 2. Fetch account profile
    let account_email = match http
        .get(format!("{MS_GRAPH_BASE}/me"))
        .bearer_auth(bearer)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => resp
            .json::<GraphUser>()
            .await
            .ok()
            .and_then(|u| u.mail.or(u.user_principal_name).or(u.display_name)),
        _ => None,
    };

    // 3. Fetch Microsoft To Do lists
    let lists_resp = http
        .get(format!("{MS_GRAPH_BASE}/me/todo/lists"))
        .bearer_auth(bearer)
        .send()
        .await
        .map_err(|e| format!("拉取 Microsoft To Do 清单失败：{e}"))?;
    if !lists_resp.status().is_success() {
        return Err(format!("Microsoft To Do API 错误：HTTP {}", lists_resp.status()));
    }
    let raw_lists: GraphListCollection<GraphTodoList> = lists_resp
        .json()
        .await
        .map_err(|e| format!("解析 Microsoft To Do 清单失败：{e}"))?;

    let today = Local::now().date_naive();
    let mut task_lists = Vec::new();
    let mut tasks = Vec::new();

    for gl in raw_lists.value {
        let wrapped_list_id = wrap_ms_list_id(&gl.id);
        task_lists.push(TaskList {
            id: wrapped_list_id.clone(),
            title: gl.display_name.clone(),
            updated: Some(Utc::now()),
            is_local_only: false,
        });

        let tasks_url = format!("{MS_GRAPH_BASE}/me/todo/lists/{}/tasks?$top=100", gl.id);
        if let Ok(tresp) = http.get(&tasks_url).bearer_auth(bearer).send().await {
            if tresp.status().is_success() {
                if let Ok(col) = tresp.json::<GraphListCollection<GraphTodoTask>>().await {
                    for gt in col.value {
                        let wrapped_task_id = wrap_ms_task_id(&gl.id, &gt.id);
                        let raw_notes = gt.body.and_then(|b| b.content);
                        let clean_notes = strip_metadata_from_notes(raw_notes.as_deref());
                        let decoded_q = extract_quadrant_from_notes(raw_notes.as_deref());
                        let decoded_rec = extract_recurrence_from_notes(raw_notes.as_deref());
                        let due_date = gt.due_date_time.as_ref().and_then(|dt| {
                            dt.date_time
                                .get(0..10)
                                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                        });
                        let priority = local_priorities
                            .get(&wrapped_task_id)
                            .copied()
                            .unwrap_or_else(|| match gt.importance.as_deref() {
                                Some("high") => TaskPriority::High,
                                Some("low") => TaskPriority::Low,
                                _ => TaskPriority::Medium,
                            });
                        let quadrant = decoded_q
                            .or_else(|| local_quadrants.get(&wrapped_task_id).copied())
                            .unwrap_or_else(|| TaskQuadrant::infer(priority, due_date, today));
                        let status = match gt.status.as_deref() {
                            Some("completed") => TaskStatus::Completed,
                            _ => TaskStatus::NeedsAction,
                        };
                        let updated_at = gt
                            .last_modified_date_time
                            .as_deref()
                            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                            .map(|d| d.with_timezone(&Utc))
                            .unwrap_or_else(Utc::now);

                        tasks.push(TaskItem {
                            id: wrapped_task_id.clone(),
                            list_id: wrapped_list_id.clone(),
                            title: gt.title,
                            notes: clean_notes,
                            due_date,
                            reminder_time: local_reminder_times.get(&wrapped_task_id).copied(),
                            status,
                            completed_at: if status == TaskStatus::Completed {
                                Some(updated_at)
                            } else {
                                None
                            },
                            updated_at,
                            parent_id: None,
                            position: None,
                            priority,
                            quadrant,
                            recurrence: decoded_rec.unwrap_or(TaskRecurrence::None),
                            assignment_source: Some("Microsoft To Do".to_string()),
                            deleted: false,
                            is_local_only: false,
                        });
                    }
                }
            }
        }
    }

    Ok(MsSyncSnapshot {
        account_email,
        task_lists,
        tasks,
        remaining_ms_ops,
        synced_at: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ms_id_wrapping_roundtrips() {
        let lid = wrap_ms_list_id("AQMk123");
        assert!(is_ms_list_id(&lid));
        assert_eq!(unwrap_ms_list_id(&lid), Some("AQMk123"));

        let tid = wrap_ms_task_id("AQMk123", "Task999");
        assert!(is_ms_task_id(&tid));
        assert_eq!(unwrap_ms_task_id(&tid), Some(("AQMk123", "Task999")));
    }
}
