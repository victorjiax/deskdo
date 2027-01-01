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
    /// Auto-discovered concrete CalDAV calendar collection URL (when user entered a root/well-known URL).
    pub discovered_server_url: Option<String>,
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

/// Extracts the raw inner XML of the first element whose local tag name matches `local_name`
/// (case-insensitive, supporting arbitrary namespace prefixes like `D:href` or `d:getetag`).
fn extract_xml_tag_raw<'a>(fragment: &'a str, local_name: &str) -> Option<&'a str> {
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
            let mut search_from = content_start;
            while let Some(clt) = lower[search_from..].find("</") {
                let close_start = search_from + clt;
                let Some(cgt_rel) = lower[close_start..].find('>') else {
                    break;
                };
                let close_token = lower[close_start + 2..close_start + cgt_rel].trim();
                let close_local = close_token.rsplit(':').next().unwrap_or(close_token);
                if close_local == needle {
                    return Some(fragment[content_start..close_start].trim());
                }
                search_from = close_start + 2;
            }
            return None;
        }
        pos = open_end + 1;
    }
    None
}

/// Extracts the unescaped inner text of the first XML element matching `local_name`.
fn extract_xml_tag_text(fragment: &str, local_name: &str) -> Option<String> {
    extract_xml_tag_raw(fragment, local_name).map(xml_unescape)
}

/// Extracts `<href>` nested inside a wrapper element (such as `current-user-principal` or
/// `calendar-home-set`), avoiding the enclosing `<response>`'s own `<href>`.
pub fn extract_xml_href_inside(xml: &str, wrapper_local_name: &str) -> Option<String> {
    let inner = extract_xml_tag_raw(xml, wrapper_local_name)?;
    extract_xml_tag_text(inner, "href")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Splits a WebDAV/CalDAV multi-status XML document into the inner bodies of every `<response>` block.
fn extract_xml_response_blocks(xml: &str) -> Vec<&str> {
    let mut blocks = Vec::new();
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
                blocks.push(&xml[body_start..body_end]);
                pos = next_pos;
                continue;
            }
        }
        pos = open_end + 1;
    }
    blocks
}

/// Extracts all CalDAV resources (`href`, `etag`, `calendar-data`) from a `REPORT` multi-status XML body.
pub fn extract_caldav_resources(xml: &str) -> Vec<CalDavResource> {
    let mut resources = Vec::new();
    for frag in extract_xml_response_blocks(xml) {
        if let Some(ics) = extract_xml_tag_text(frag, "calendar-data") {
            if ics.contains("BEGIN:VCALENDAR") || ics.contains("BEGIN:VEVENT") {
                let href = extract_xml_tag_text(frag, "href").unwrap_or_default();
                let etag = extract_xml_tag_text(frag, "getetag")
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                resources.push(CalDavResource { href, etag, ics });
            }
        }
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

/// Builds a CalDAV `REPORT` query body bounded to `-90 days .. +365 days` around `now`,
/// matching DeskDo's Google Calendar sync window so multi-year accounts stay fast and light.
pub fn build_caldav_report_body(now: DateTime<Utc>) -> String {
    let start = (now - chrono::Duration::days(90)).format("%Y%m%dT000000Z");
    let end = (now + chrono::Duration::days(365)).format("%Y%m%dT235959Z");
    format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<C:calendar-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:getetag/>
    <C:calendar-data/>
  </D:prop>
  <C:filter>
    <C:comp-filter name="VCALENDAR">
      <C:comp-filter name="VEVENT">
        <C:time-range start="{start}" end="{end}"/>
      </C:comp-filter>
    </C:comp-filter>
  </C:filter>
</C:calendar-query>"#
    )
}

/// A discovered writable VEVENT CalDAV calendar collection returned by 3-step `PROPFIND`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalDavCalendarChoice {
    pub display_name: String,
    pub url: String,
}

/// Parses a `PROPFIND Depth: 1` response on a `calendar-home-set` and returns ALL writable
/// VEVENT calendar collections (explicit `VEVENT` calendars first, skipping inbox/outbox and
/// VTODO-only Reminders collections).
pub fn extract_vevent_calendars(xml: &str, base_url: &str) -> Vec<CalDavCalendarChoice> {
    let mut explicit = Vec::new();
    let mut implicit = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();
    for frag in extract_xml_response_blocks(xml) {
        let Some(rt_raw) = extract_xml_tag_raw(frag, "resourcetype") else {
            continue;
        };
        let rt_lower = rt_raw.to_ascii_lowercase();
        let is_calendar = rt_lower.contains(":calendar")
            || rt_lower.contains("<calendar ")
            || rt_lower.contains("<calendar/")
            || rt_lower.contains("<calendar>");
        if !is_calendar
            || rt_lower.contains("schedule-inbox")
            || rt_lower.contains("schedule-outbox")
            || rt_lower.contains("subscribed")
        {
            continue;
        }
        let Some(href) = extract_xml_tag_text(frag, "href")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let lower_href = href.to_ascii_lowercase();
        if lower_href.contains("/inbox")
            || lower_href.contains("/outbox")
            || lower_href.contains("/notification")
            || lower_href.contains("contact_birthdays")
        {
            continue;
        }
        let resolved = resolve_caldav_href(base_url, &href);
        if !seen_urls.insert(resolved.clone()) {
            continue;
        }
        let display_name = extract_xml_tag_text(frag, "displayname")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                href.trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Calendar")
                    .to_string()
            });
        let choice = CalDavCalendarChoice {
            display_name,
            url: resolved,
        };
        if let Some(comp_set) = extract_xml_tag_raw(frag, "supported-calendar-component-set") {
            let cu = comp_set.to_ascii_uppercase();
            if cu.contains("VEVENT") {
                explicit.push(choice);
            }
            // Explicitly VTODO/VJOURNAL-only (e.g. iCloud Reminders) -> skip!
            continue;
        }
        implicit.push(choice);
    }
    explicit.extend(implicit);
    explicit
}

/// Parses a `PROPFIND Depth: 1` response on a `calendar-home-set` and returns the first
/// writable VEVENT calendar collection URL (skipping inbox/outbox and VTODO-only Reminders).
pub fn extract_first_vevent_calendar_href(xml: &str, base_url: &str) -> Option<String> {
    extract_vevent_calendars(xml, base_url)
        .into_iter()
        .next()
        .map(|c| c.url)
}

/// Heuristic: returns `true` when `url` is a root/well-known/principal/home endpoint where
/// CalDAV `PROPFIND` discovery should run before attempting `PUT`/`DELETE`/`REPORT`.
pub fn looks_like_caldav_root_url(raw_url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw_url.trim()) else {
        return false;
    };
    let path = parsed.path().trim_end_matches('/');
    path.is_empty()
        || path.eq_ignore_ascii_case("/.well-known/caldav")
        || path.eq_ignore_ascii_case("/dav")
        || path.eq_ignore_ascii_case("/caldav")
        || path.eq_ignore_ascii_case("/remote.php/dav")
        || path.eq_ignore_ascii_case("/calendars")
}

/// 3-step RFC 4791 / RFC 6764 CalDAV auto-discovery returning ALL writable VEVENT calendar
/// collections under the user's `calendar-home-set` so Settings can offer a 1-click picker.
pub async fn discover_caldav_calendars(
    http: &Client,
    root_url: &str,
    user: &str,
    pass: &str,
) -> Result<Vec<CalDavCalendarChoice>, String> {
    let trimmed = root_url.trim();
    if trimmed.is_empty() {
        return Err("请先填写 CalDAV 服务器地址".to_string());
    }
    let propfind =
        Method::from_bytes(b"PROPFIND").map_err(|e| format!("Invalid PROPFIND method: {e}"))?;

    let send_propfind = |target: String, depth: &'static str, body: &'static str| {
        let method = propfind.clone();
        let mut req = http
            .request(method, &target)
            .header("Depth", depth)
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(body);
        if !user.is_empty() {
            req = req.basic_auth(user, Some(pass));
        }
        req.send()
    };

    const STEP1_BODY: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:current-user-principal/>
    <C:calendar-home-set/>
  </D:prop>
</D:propfind>"#;

    let r1 = send_propfind(trimmed.to_string(), "0", STEP1_BODY)
        .await
        .map_err(|e| format!("CalDAV 探测连接失败：{e}"))?;
    if !r1.status().is_success() {
        return Err(friendly_caldav_http_error(r1.status().as_u16(), trimmed));
    }
    let r1_url = r1.url().to_string();
    let xml1 = r1.text().await.unwrap_or_default();

    let home_url = if let Some(h) = extract_xml_href_inside(&xml1, "calendar-home-set") {
        resolve_caldav_href(&r1_url, &h)
    } else if let Some(principal_href) = extract_xml_href_inside(&xml1, "current-user-principal") {
        let principal_url = resolve_caldav_href(&r1_url, &principal_href);
        const STEP2_BODY: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <C:calendar-home-set/>
  </D:prop>
</D:propfind>"#;
        let r2 = send_propfind(principal_url.clone(), "0", STEP2_BODY)
            .await
            .map_err(|e| format!("CalDAV 探测 principal 失败：{e}"))?;
        if !r2.status().is_success() {
            return Err(friendly_caldav_http_error(
                r2.status().as_u16(),
                &principal_url,
            ));
        }
        let r2_url = r2.url().to_string();
        let xml2 = r2.text().await.unwrap_or_default();
        let home_href = extract_xml_href_inside(&xml2, "calendar-home-set")
            .ok_or_else(|| "服务器未返回 calendar-home-set，请手动填写具体日历集合 URL".to_string())?;
        resolve_caldav_href(&r2_url, &home_href)
    } else {
        // The user may already have pasted a calendar-home-set or calendar URL; try Depth: 1 directly
        r1_url
    };

    const STEP3_BODY: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<D:propfind xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
  <D:prop>
    <D:resourcetype/>
    <D:displayname/>
    <C:supported-calendar-component-set/>
  </D:prop>
</D:propfind>"#;
    let r3 = send_propfind(home_url.clone(), "1", STEP3_BODY)
        .await
        .map_err(|e| format!("CalDAV 列出日历失败：{e}"))?;
    if !r3.status().is_success() {
        return Err(friendly_caldav_http_error(r3.status().as_u16(), &home_url));
    }
    let r3_url = r3.url().to_string();
    let xml3 = r3.text().await.unwrap_or_default();
    let list = extract_vevent_calendars(&xml3, &r3_url);
    if list.is_empty() {
        Err("未在当前地址下发现可写 VEVENT 日历集合，请检查服务器地址或手动填写日历 URL".to_string())
    } else {
        Ok(list)
    }
}

/// 3-step RFC 4791 / RFC 6764 CalDAV auto-discovery returning the first writable VEVENT collection URL.
pub async fn discover_caldav_collection_url(
    http: &Client,
    root_url: &str,
    user: &str,
    pass: &str,
) -> Option<String> {
    discover_caldav_calendars(http, root_url, user, pass)
        .await
        .ok()
        .and_then(|v| v.into_iter().next())
        .map(|c| c.url)
}

pub fn friendly_caldav_http_error(status: u16, url: &str) -> String {
    match status {
        401 => "CalDAV 认证失败 (401)：请检查用户名，iCloud / Nextcloud / 群晖需使用「应用专用密码」而非账号登录密码。".to_string(),
        403 => "CalDAV 权限不足 (403)：当前账号对该日历无读写权限，请确认使用的是自己的可写日历 URL。".to_string(),
        404 | 405 => format!(
            "CalDAV 路径无效 (HTTP {status})：自动发现未找到可写日历集合，请填写具体日历集合 URL（如 Nextcloud: .../remote.php/dav/calendars/用户名/personal/）。当前地址：{url}"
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
    let mut discovered_server_url: Option<String> = None;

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
        //    (0) Auto-discover concrete calendar collection URL via 3-step PROPFIND if needed
        //    (a) Flush pending remote DELETEs by exact stored `href` (cleared once 2xx/404/410)
        //    (b) Incremental PUT for dirty CalDAV events only (new or edited, with `If-Match: ETag`)
        //    (c) REPORT pull with `-90d..+365d` `<C:time-range>` capturing `(href, etag, calendar-data)`
        let mut active_url = server_url.to_string();
        let mut tried_discovery = false;
        if looks_like_caldav_root_url(&active_url) {
            tried_discovery = true;
            if let Some(found) = discover_caldav_collection_url(http, &active_url, user, pass).await
            {
                tracing::info!("CalDAV PROPFIND auto-discovered collection: {found}");
                if found != active_url {
                    discovered_server_url = Some(found.clone());
                    active_url = found;
                }
            }
        }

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

        let report_method =
            Method::from_bytes(b"REPORT").map_err(|e| format!("Invalid REPORT method: {e}"))?;
        let report_body = build_caldav_report_body(Utc::now());

        let mut pushed = 0usize;
        let xml = loop {
            let base_slash = active_url.trim_end_matches('/');

            for (deleted_id, stored_href) in &local_cache.caldav_pending_deletes {
                if caldav_deleted_ids.iter().any(|d| d == deleted_id) {
                    continue;
                }
                let del_url = if stored_href.trim().is_empty() {
                    format!("{base_slash}/{}", safe_ics_filename(deleted_id))
                } else {
                    resolve_caldav_href(&active_url, stored_href)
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

            for ev in &local_cache.events {
                if !ev.calendar_id.starts_with("caldav:")
                    || !local_cache.caldav_dirty_ids.contains(&ev.id)
                    || caldav_pushed_ids.iter().any(|p| p == &ev.id)
                    || crate::model::ics::is_rrule_expanded_event_id(&ev.id)
                {
                    continue;
                }
                let existing_meta = local_cache.caldav_meta.get(&ev.id);
                let put_url = match existing_meta {
                    Some((href, _)) if !href.trim().is_empty() => {
                        resolve_caldav_href(&active_url, href)
                    }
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

            let mut req = http
                .request(report_method.clone(), &active_url)
                .header("Depth", "1")
                .header("Content-Type", "application/xml; charset=utf-8")
                .body(report_body.clone());
            if !user.is_empty() {
                req = req.basic_auth(user, Some(pass));
            }
            let resp = req
                .send()
                .await
                .map_err(|e| format!("CalDAV 连接失败：{e}"))?;
            if resp.status().is_success() {
                break resp.text().await.unwrap_or_default();
            }
            let code = resp.status().as_u16();
            if !tried_discovery && matches!(code, 400 | 403 | 404 | 405) {
                tried_discovery = true;
                if let Some(found) =
                    discover_caldav_collection_url(http, &active_url, user, pass).await
                {
                    if found != active_url {
                        tracing::info!(
                            "CalDAV REPORT returned HTTP {code}; retrying with auto-discovered collection: {found}"
                        );
                        discovered_server_url = Some(found.clone());
                        active_url = found;
                        continue;
                    }
                }
            }
            return Err(friendly_caldav_http_error(code, &active_url));
        };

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
                if !res.href.is_empty() && !crate::model::ics::is_rrule_expanded_event_id(&ev.id) {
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
        discovered_server_url,
        summary: parts.join(" · "),
        synced_at: Utc::now(),
    })
}
