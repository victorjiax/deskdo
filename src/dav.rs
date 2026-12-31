use crate::config::DavConfig;
use crate::model::{CachedData, CalendarEvent, HabitItem, TaskItem, TaskList};
use chrono::{DateTime, Utc};
use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Snapshot stored on a WebDAV server (`deskdo_sync.json`) for zero-vendor-lock-in cloud sync
/// across Jianguoyun, Nextcloud, OwnCloud, Synology, or any RFC 4918 WebDAV endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebDavSnapshot {
    pub version: u32,
    pub updated_at: DateTime<Utc>,
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub events: Vec<CalendarEvent>,
    #[serde(default)]
    pub habits: Vec<HabitItem>,
    #[serde(default)]
    pub deleted_event_ids: HashMap<String, DateTime<Utc>>,
}

/// Stable calendar_id used for bidirectional CalDAV events stored in `CachedData.events`.
pub const CALDAV_CALENDAR_ID: &str = "caldav:remote";

#[derive(Debug, Clone)]
pub struct DavSyncOutcome {
    pub is_caldav: bool,
    pub merged_snapshot: Option<WebDavSnapshot>,
    pub merged_task_lists: Option<Vec<TaskList>>,
    pub merged_tasks: Option<Vec<TaskItem>>,
    pub merged_events: Option<Vec<CalendarEvent>>,
    pub merged_habits: Option<Vec<HabitItem>>,
    pub merged_deleted_event_ids: Option<HashMap<String, DateTime<Utc>>>,
    pub caldav_events: Vec<CalendarEvent>,
    /// Fresh `(href, etag)` metadata keyed by `event.id` from the latest CalDAV sync.
    pub caldav_meta: HashMap<String, (String, Option<String>)>,
    /// Dirty CalDAV event IDs successfully `PUT` to the server (caller clears from `caldav_dirty_ids`).
    pub caldav_pushed_ids: Vec<String>,
    /// Pending CalDAV deletions confirmed deleted (`2xx`/`404`/`410`) remotely (caller clears from `caldav_pending_deletes`).
    pub caldav_deleted_ids: Vec<String>,
    pub summary: String,
    pub synced_at: DateTime<Utc>,
}

/// A single `<response>` entry parsed from a CalDAV `REPORT` XML body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalDavResource {
    pub href: String,
    pub etag: Option<String>,
    pub ics: String,
}

fn xml_unescape(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#13;", "\r")
}

/// Extracts the inner text of the first XML element whose local tag name matches `local_name`
/// (case-insensitive, supporting arbitrary namespace prefixes like `D:href` or `d:getetag`).
fn extract_xml_tag_text(fragment: &str, local_name: &str) -> Option<String> {
    let lower = fragment.to_ascii_lowercase();
    let needle = local_name.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(lt) = lower[pos..].find('<') {
        let tag_start = pos + lt;
        let rest = &lower[tag_start + 1..];
        if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
            pos = tag_start + 1;
            continue;
        }
        let Some(gt_rel) = fragment[tag_start..].find('>') else {
            break;
        };
        let open_end = tag_start + gt_rel;
        let header = &lower[tag_start + 1..open_end];
        let tag_token = header
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        let local = tag_token.rsplit(':').next().unwrap_or(tag_token);
        if local == needle {
            if header.trim_end().ends_with('/') {
                return None;
            }
            let content_start = open_end + 1;
            // Find matching closing tag `</...:needle>` or `</needle>`
            let mut search_from = content_start;
            while let Some(clt) = lower[search_from..].find("</") {
                let close_start = search_from + clt;
                let Some(cgt_rel) = lower[close_start..].find('>') else {
                    break;
                };
                let close_token = lower[close_start + 2..close_start + cgt_rel].trim();
                let close_local = close_token.rsplit(':').next().unwrap_or(close_token);
                if close_local == needle {
                    return Some(xml_unescape(fragment[content_start..close_start].trim()));
                }
                search_from = close_start + 2;
            }
            return None;
        }
        pos = open_end + 1;
    }
    None
}

/// Extracts all CalDAV resources (`href`, `etag`, `calendar-data`) from a `REPORT` multi-status XML body.
pub fn extract_caldav_resources(xml: &str) -> Vec<CalDavResource> {
    let mut resources = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut pos = 0usize;

    while let Some(lt) = lower[pos..].find('<') {
        let tag_start = pos + lt;
        let rest = &lower[tag_start + 1..];
        if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
            pos = tag_start + 1;
            continue;
        }
        let Some(gt_rel) = xml[tag_start..].find('>') else {
            break;
        };
        let open_end = tag_start + gt_rel;
        let tag_token = lower[tag_start + 1..open_end]
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        let local = tag_token.rsplit(':').next().unwrap_or(tag_token);
        if local == "response" {
            let body_start = open_end + 1;
            let mut close_pos = None;
            let mut scan = body_start;
            while let Some(clt) = lower[scan..].find("</") {
                let cs = scan + clt;
                let Some(cgt_rel) = lower[cs..].find('>') else {
                    break;
                };
                let ctok = lower[cs + 2..cs + cgt_rel].trim();
                if ctok.rsplit(':').next().unwrap_or(ctok) == "response" {
                    close_pos = Some((cs, cs + cgt_rel + 1));
                    break;
                }
                scan = cs + 2;
            }
            if let Some((body_end, next_pos)) = close_pos {
                let frag = &xml[body_start..body_end];
                if let Some(ics) = extract_xml_tag_text(frag, "calendar-data") {
                    if ics.contains("BEGIN:VCALENDAR") || ics.contains("BEGIN:VEVENT") {
                        let href = extract_xml_tag_text(frag, "href").unwrap_or_default();
                        let etag = extract_xml_tag_text(frag, "getetag")
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty());
                        resources.push(CalDavResource { href, etag, ics });
                    }
                }
                pos = next_pos;
                continue;
            }
        }
        pos = open_end + 1;
    }

    // Fallback for bare XML fragments lacking `<response>` wrappers
    if resources.is_empty() {
        if let Some(ics) = extract_xml_tag_text(xml, "calendar-data") {
            if ics.contains("BEGIN:VCALENDAR") || ics.contains("BEGIN:VEVENT") {
                resources.push(CalDavResource {
                    href: String::new(),
                    etag: None,
                    ics,
                });
            }
        }
    }
    resources
}

/// Extracts all `<calendar-data>...</calendar-data>` payloads from a CalDAV `REPORT` XML response.
pub fn extract_caldav_ics_blocks(xml: &str) -> Vec<String> {
    extract_caldav_resources(xml)
        .into_iter()
        .map(|r| r.ics)
        .collect()
}

/// Resolves a CalDAV `<D:href>` (absolute URL, root-relative `/path`, or filename) against `server_url`.
pub fn resolve_caldav_href(server_url: &str, href: &str) -> String {
    let h = href.trim();
    if h.starts_with("http://") || h.starts_with("https://") {
        return h.to_string();
    }
    if h.starts_with('/') {
        if let Ok(parsed) = url::Url::parse(server_url.trim()) {
            let mut origin = format!("{}://{}", parsed.scheme(), parsed.host_str().unwrap_or(""));
            if let Some(port) = parsed.port() {
                origin.push_str(&format!(":{port}"));
            }
            return format!("{origin}{h}");
        }
    }
    let base = server_url.trim().trim_end_matches('/');
    format!("{base}/{}", h.trim_start_matches('/'))
}

pub fn friendly_caldav_http_error(status: u16, url: &str) -> String {
    match status {
        401 => "CalDAV 认证失败 (401)：请检查用户名，iCloud / Nextcloud / 群晖需使用「应用专用密码」而非账号登录密码。".to_string(),
        403 => "CalDAV 权限不足 (403)：当前账号对该日历无读写权限，请确认使用的是自己的可写日历 URL。".to_string(),
        404 | 405 => format!(
            "CalDAV 路径无效 (HTTP {status})：请填写具体日历集合 URL（如 Nextcloud: .../remote.php/dav/calendars/用户名/personal/）。当前地址：{url}"
        ),
        412 => "CalDAV 远端日程版本冲突 (412)：已跳过覆盖，稍后将自动拉取最新版本。".to_string(),
        other => format!("CalDAV 请求被拒绝 (HTTP {other})"),
    }
}

/// Merges local and remote WebDAV snapshots using Last-Write-Wins (`updated_at`) per task/list,
/// union-by-date for habits, and 30-day tombstones for deleted events & archived soft-deleted tasks
/// so deleted items never resurrect and `deskdo_sync.json` stays compact.
pub fn merge_webdav_snapshot(local: &CachedData, remote: &WebDavSnapshot) -> WebDavSnapshot {
    let now = Utc::now();
    let prune_cutoff = now - chrono::Duration::days(30);

    let mut lists_map: HashMap<String, TaskList> = HashMap::new();
    for l in &remote.task_lists {
        lists_map.insert(l.id.clone(), l.clone());
    }
    for l in &local.task_lists {
        match lists_map.get(&l.id) {
            Some(r) if r.updated > l.updated => {}
            _ => {
                lists_map.insert(l.id.clone(), l.clone());
            }
        }
    }

    let mut tasks_map: HashMap<String, TaskItem> = HashMap::new();
    for t in &remote.tasks {
        tasks_map.insert(t.id.clone(), t.clone());
    }
    for t in &local.tasks {
        match tasks_map.get(&t.id) {
            Some(r) if r.updated_at > t.updated_at => {}
            _ => {
                tasks_map.insert(t.id.clone(), t.clone());
            }
        }
    }
    // Prune ancient (>30d) soft-deleted task tombstones to keep snapshot lightweight
    tasks_map.retain(|_, t| !t.deleted || t.updated_at >= prune_cutoff);

    // Merge event deletion tombstones (keep latest timestamp, prune entries older than 30 days)
    let mut tombstones: HashMap<String, DateTime<Utc>> = HashMap::new();
    for (id, ts) in remote
        .deleted_event_ids
        .iter()
        .chain(local.deleted_event_ids.iter())
    {
        if *ts >= prune_cutoff {
            tombstones
                .entry(id.clone())
                .and_modify(|cur| {
                    if *ts > *cur {
                        *cur = *ts;
                    }
                })
                .or_insert(*ts);
        }
    }

    let mut events_map: HashMap<String, CalendarEvent> = HashMap::new();
    for e in &remote.events {
        if !tombstones.contains_key(&e.id) {
            events_map.insert(e.id.clone(), e.clone());
        }
    }
    for e in &local.events {
        if !tombstones.contains_key(&e.id) {
            events_map.insert(e.id.clone(), e.clone());
        }
    }

    let mut habits_map: HashMap<String, HabitItem> = HashMap::new();
    for h in &remote.habits {
        habits_map.insert(h.id.clone(), h.clone());
    }
    for h in &local.habits {
        habits_map
            .entry(h.id.clone())
            .and_modify(|existing| {
                existing.name = h.name.clone();
                existing.color_hex = h.color_hex.clone();
                for d in &h.completed_dates {
                    if !existing.completed_dates.contains(d) {
                        existing.completed_dates.push(*d);
                    }
                }
                existing.completed_dates.sort();
            })
            .or_insert_with(|| h.clone());
    }

    let mut task_lists: Vec<_> = lists_map.into_values().collect();
    task_lists.sort_by(|a, b| a.title.cmp(&b.title));
    let mut tasks: Vec<_> = tasks_map.into_values().collect();
    tasks.sort_by_key(|a| a.updated_at);
    let mut events: Vec<_> = events_map.into_values().collect();
    events.sort_by_key(|a| a.start_date);
    let mut habits: Vec<_> = habits_map.into_values().collect();
    habits.sort_by(|a, b| a.name.cmp(&b.name));

    WebDavSnapshot {
        version: 1,
        updated_at: now,
        task_lists,
        tasks,
        events,
        habits,
        deleted_event_ids: tombstones,
    }
}

fn webdav_snapshot_url(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if trimmed.ends_with(".json") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/deskdo_sync.json")
    }
}

/// Performs two-way WebDAV snapshot sync or full bidirectional CalDAV (`DELETE` + incremental `PUT` + `REPORT`).
pub async fn sync_dav(
    http: &Client,
    cfg: &DavConfig,
    local_cache: &CachedData,
) -> Result<DavSyncOutcome, String> {
    if !cfg.enabled {
        return Err("WebDAV / CalDAV 尚未启用".to_string());
    }

    let server_url = cfg.server_url.trim();
    if server_url.is_empty() {
        return Err("请先填写 WebDAV 或 CalDAV 服务器地址".to_string());
    }

    let user = cfg.username.trim();
    let pass = cfg.password.trim();
    let is_caldav = cfg.mode.eq_ignore_ascii_case("caldav");
    let mut parts = Vec::new();
    let mut merged_snapshot = None;
    let mut merged_task_lists = None;
    let mut merged_tasks = None;
    let mut merged_events = None;
    let mut merged_habits = None;
    let mut merged_deleted_event_ids = None;
    let mut caldav_events = Vec::new();
    let mut caldav_meta: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut caldav_pushed_ids = Vec::new();
    let mut caldav_deleted_ids = Vec::new();

    if !is_caldav {
        // 1. WebDAV JSON two-way sync (tasks, lists, events, habits)
        let target_url = webdav_snapshot_url(server_url);
        let mut get_req = http.get(&target_url);
        if !user.is_empty() {
            get_req = get_req.basic_auth(user, Some(pass));
        }
        let remote_snap: Option<WebDavSnapshot> = match get_req.send().await {
            Ok(resp) if resp.status().is_success() => {
                let raw_text = resp
                    .text()
                    .await
                    .map_err(|e| format!("WebDAV 读取远端响应失败：{e}"))?;
                if raw_text.trim().is_empty() {
                    None
                } else {
                    let parsed = serde_json::from_str::<WebDavSnapshot>(&raw_text).map_err(|e| {
                        format!(
                            "WebDAV 远端快照解析失败（已中止上传以防覆盖云端数据）：{e}"
                        )
                    })?;
                    Some(parsed)
                }
            }
            Ok(resp) if resp.status().as_u16() == 404 => None,
            Ok(resp) => {
                return Err(format!("WebDAV GET 失败 (HTTP {})", resp.status().as_u16()));
            }
            Err(e) => return Err(format!("WebDAV 连接失败：{e}")),
        };

        let merged = if let Some(remote) = remote_snap {
            merge_webdav_snapshot(local_cache, &remote)
        } else {
            WebDavSnapshot {
                version: 1,
                updated_at: Utc::now(),
                task_lists: local_cache.task_lists.clone(),
                tasks: local_cache.tasks.clone(),
                events: local_cache.events.clone(),
                habits: local_cache.habits.clone(),
                deleted_event_ids: local_cache.deleted_event_ids.clone(),
            }
        };

        let body = serde_json::to_vec_pretty(&merged).map_err(|e| e.to_string())?;
        let mut put_req = http
            .put(&target_url)
            .header("Content-Type", "application/json; charset=utf-8")
            .body(body);
        if !user.is_empty() {
            put_req = put_req.basic_auth(user, Some(pass));
        }
        let put_resp = put_req
            .send()
            .await
            .map_err(|e| format!("WebDAV PUT 失败：{e}"))?;
        if !put_resp.status().is_success() {
            return Err(format!(
                "WebDAV PUT 拒绝 (HTTP {})",
                put_resp.status().as_u16()
            ));
        }

        parts.push(format!(
            "WebDAV 已同步 ({} 任务 / {} 习惯)",
            merged.tasks.iter().filter(|t| !t.deleted).count(),
            merged.habits.len()
        ));
        merged_snapshot = Some(merged.clone());
        merged_task_lists = Some(merged.task_lists);
        merged_tasks = Some(merged.tasks);
        merged_events = Some(merged.events);
        merged_habits = Some(merged.habits);
        merged_deleted_event_ids = Some(merged.deleted_event_ids);
    } else {
        // 2. Full bidirectional CalDAV:
        //    (a) Flush pending remote DELETEs by exact stored `href` (cleared once 2xx/404/410)
        //    (b) Incremental PUT for dirty CalDAV events only (new or edited, with `If-Match: ETag`)
        //    (c) REPORT pull capturing `(href, etag, calendar-data)`
        let base_slash = server_url.trim_end_matches('/');

        let safe_ics_filename = |id: &str| -> String {
            let clean: String = id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            format!("{clean}.ics")
        };

        for (deleted_id, stored_href) in &local_cache.caldav_pending_deletes {
            let del_url = if stored_href.trim().is_empty() {
                format!("{base_slash}/{}", safe_ics_filename(deleted_id))
            } else {
                resolve_caldav_href(server_url, stored_href)
            };
            let mut del_req = http.delete(&del_url);
            if !user.is_empty() {
                del_req = del_req.basic_auth(user, Some(pass));
            }
            if let Ok(r) = del_req.send().await {
                let code = r.status().as_u16();
                if r.status().is_success() || code == 404 || code == 410 {
                    caldav_deleted_ids.push(deleted_id.clone());
                } else {
                    tracing::warn!("CalDAV DELETE {del_url} returned HTTP {code}");
                }
            }
        }

        let mut pushed = 0usize;
        for ev in local_cache
            .events
            .iter()
            .filter(|e| e.calendar_id.starts_with("caldav:") && local_cache.caldav_dirty_ids.contains(&e.id))
        {
            let existing_meta = local_cache.caldav_meta.get(&ev.id);
            let put_url = match existing_meta {
                Some((href, _)) if !href.trim().is_empty() => resolve_caldav_href(server_url, href),
                _ => format!("{base_slash}/{}", safe_ics_filename(&ev.id)),
            };
            let ics_doc = crate::interop::format_single_event_ics(ev);
            let mut put_req = http
                .put(&put_url)
                .header("Content-Type", "text/calendar; charset=utf-8")
                .body(ics_doc);
            if let Some((_, Some(etag))) = existing_meta {
                if !etag.trim().is_empty() {
                    put_req = put_req.header("If-Match", etag.trim());
                }
            }
            if !user.is_empty() {
                put_req = put_req.basic_auth(user, Some(pass));
            }
            match put_req.send().await {
                Ok(r) if r.status().is_success() => {
                    pushed += 1;
                    caldav_pushed_ids.push(ev.id.clone());
                    let new_etag = r
                        .headers()
                        .get("etag")
                        .and_then(|v| v.to_str().ok())
                        .map(|s| s.trim().to_string());
                    let stored_href = existing_meta
                        .map(|(h, _)| h.clone())
                        .filter(|h| !h.is_empty())
                        .unwrap_or_else(|| put_url.clone());
                    caldav_meta.insert(ev.id.clone(), (stored_href, new_etag));
                }
                Ok(r) => {
                    let code = r.status().as_u16();
                    tracing::warn!("CalDAV PUT {put_url} failed: HTTP {code}");
                    if code == 412 {
                        // Remote modified concurrently — clear dirty flag so fresh REPORT wins cleanly
                        caldav_pushed_ids.push(ev.id.clone());
                    }
                }
                Err(e) => {
                    tracing::warn!("CalDAV PUT {put_url} network error: {e}");
                }
            }
        }

        let report_method =
            Method::from_bytes(b"REPORT").map_err(|e| format!("Invalid REPORT method: {e}"))?;
        let report_body = r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:getetag/>
    <C:calendar-data/>
  </D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT"/>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>"#;
        let mut req = http
            .request(report_method, server_url)
            .header("Depth", "1")
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(report_body);
        if !user.is_empty() {
            req = req.basic_auth(user, Some(pass));
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("CalDAV 连接失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(friendly_caldav_http_error(resp.status().as_u16(), server_url));
        }
        let xml = resp.text().await.unwrap_or_default();
        let color = if cfg.color_hex.starts_with('#') {
            cfg.color_hex.as_str()
        } else {
            "#8B5CF6"
        };
        let still_pending_delete: std::collections::HashSet<&str> = local_cache
            .caldav_pending_deletes
            .keys()
            .map(String::as_str)
            .filter(|id| !caldav_deleted_ids.iter().any(|d| d == id))
            .collect();
        for res in extract_caldav_resources(&xml) {
            for ev in crate::model::ics::parse_ics_events(&res.ics, CALDAV_CALENDAR_ID, color) {
                if still_pending_delete.contains(ev.id.as_str()) {
                    continue;
                }
                if !res.href.is_empty() {
                    caldav_meta.insert(ev.id.clone(), (res.href.clone(), res.etag.clone()));
                }
                caldav_events.push(ev);
            }
        }

        let del_cnt = caldav_deleted_ids.len();
        if pushed > 0 || del_cnt > 0 {
            parts.push(format!(
                "CalDAV 双向已同步（拉取 {} · 推送 {} · 删除 {}）",
                caldav_events.len(),
                pushed,
                del_cnt
            ));
        } else {
            parts.push(format!("CalDAV 双向已同步（{} 条日程）", caldav_events.len()));
        }
    }

    Ok(DavSyncOutcome {
        is_caldav,
        merged_snapshot,
        merged_task_lists,
        merged_tasks,
        merged_events,
        merged_habits,
        merged_deleted_event_ids,
        caldav_events,
        caldav_meta,
        caldav_pushed_ids,
        caldav_deleted_ids,
        summary: parts.join(" · "),
        synced_at: Utc::now(),
    })
}
