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
    pub summary: String,
    pub synced_at: DateTime<Utc>,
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

/// Extracts all `<calendar-data>...</calendar-data>` payloads from a CalDAV `REPORT` XML response.
pub fn extract_caldav_ics_blocks(xml: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let mut cursor = 0usize;
    while let Some(rel_start) = lower[cursor..].find("calendar-data") {
        let tag_start = cursor + rel_start;
        let Some(gt_rel) = xml[tag_start..].find('>') else {
            break;
        };
        let content_start = tag_start + gt_rel + 1;
        let Some(end_rel) = lower[content_start..].find("calendar-data>") else {
            break;
        };
        // Step back to `<` of closing tag (`</cal:calendar-data>` or `</calendar-data>`)
        let raw_end = content_start + end_rel;
        let content_end = xml[content_start..raw_end]
            .rfind('<')
            .map(|p| content_start + p)
            .unwrap_or(raw_end);
        let raw = xml[content_start..content_end].trim();
        let unescaped = raw
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
            .replace("&quot;", "\"")
            .replace("&#13;", "\r");
        if unescaped.contains("BEGIN:VCALENDAR") || unescaped.contains("BEGIN:VEVENT") {
            blocks.push(unescaped);
        }
        cursor = raw_end + "calendar-data>".len();
    }
    blocks
}

fn webdav_snapshot_url(base: &str) -> String {
    let trimmed = base.trim().trim_end_matches('/');
    if trimmed.ends_with(".json") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/deskdo_sync.json")
    }
}

/// Performs two-way WebDAV snapshot sync or CalDAV calendar pull + local event push.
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
        // 2. CalDAV REPORT pull + PUT push for local calendar events + DELETE for tombstones
        let base_slash = server_url.trim_end_matches('/');

        // Propagate local deletions of previously pushed `local-ev-*` events to CalDAV
        for deleted_id in local_cache
            .deleted_event_ids
            .keys()
            .filter(|id| id.starts_with("local-ev-"))
        {
            let del_url = format!("{base_slash}/{deleted_id}.ics");
            let mut del_req = http.delete(&del_url);
            if !user.is_empty() {
                del_req = del_req.basic_auth(user, Some(pass));
            }
            let _ = del_req.send().await;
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
            .map_err(|e| format!("CalDAV REPORT 失败：{e}"))?;
        if !resp.status().is_success() {
            return Err(format!(
                "CalDAV REPORT 拒绝 (HTTP {})",
                resp.status().as_u16()
            ));
        }
        let xml = resp.text().await.unwrap_or_default();
        let color = if cfg.color_hex.starts_with('#') {
            cfg.color_hex.as_str()
        } else {
            "#8B5CF6"
        };
        let local_ev_ids: std::collections::HashSet<&str> = local_cache
            .events
            .iter()
            .map(|e| e.id.as_str())
            .collect();
        let local_ev_sigs: std::collections::HashSet<(&str, chrono::NaiveDate, Option<chrono::NaiveTime>)> =
            local_cache
                .events
                .iter()
                .filter(|e| e.id.starts_with("local-ev-"))
                .map(|e| (e.summary.as_str(), e.start_date, e.start_time))
                .collect();
        for ics_block in extract_caldav_ics_blocks(&xml) {
            for ev in crate::model::ics::parse_ics_events(&ics_block, "caldav:remote", color) {
                // Avoid showing duplicates of `local-ev-*` events already rendered from `cache.events`
                let is_dup_local = local_ev_ids.contains(ev.id.as_str())
                    || local_ev_sigs.contains(&(ev.summary.as_str(), ev.start_date, ev.start_time))
                    || local_cache.deleted_event_ids.contains_key(&ev.id);
                if !is_dup_local {
                    caldav_events.push(ev);
                }
            }
        }

        let mut pushed = 0usize;
        for ev in local_cache
            .events
            .iter()
            .filter(|e| e.id.starts_with("local-ev-"))
        {
            let put_url = format!("{base_slash}/{}.ics", ev.id);
            let ics_doc = crate::interop::format_single_event_ics(ev);
            let mut put_req = http
                .put(&put_url)
                .header("Content-Type", "text/calendar; charset=utf-8")
                .body(ics_doc);
            if !user.is_empty() {
                put_req = put_req.basic_auth(user, Some(pass));
            }
            if let Ok(r) = put_req.send().await {
                if r.status().is_success() {
                    pushed += 1;
                }
            }
        }
        parts.push(format!(
            "CalDAV 拉取 {} 日程 / 推送 {} 本地日程",
            caldav_events.len(),
            pushed
        ));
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
        summary: parts.join(" · "),
        synced_at: Utc::now(),
    })
}
