use crate::model::{
    CachedData, CalendarEvent, TaskItem, TaskPriority, TaskQuadrant, TaskRecurrence, TaskStatus,
};
use chrono::{Duration, Local, NaiveDate, NaiveTime, Utc};

/// Exports all non-deleted tasks into standard `todo.txt` format (`(A)`, `x YYYY-MM-DD`, `due:`, `+list`, `@tag`, `est:`, `rec:`).
pub fn export_todo_txt(cache: &CachedData) -> String {
    let mut lines = Vec::new();
    for t in &cache.tasks {
        if t.deleted {
            continue;
        }
        let mut parts = Vec::new();
        if t.is_completed() {
            parts.push("x".to_string());
            let done_date = t
                .completed_at
                .map(|c| c.with_timezone(&Local).date_naive())
                .unwrap_or_else(|| Local::now().date_naive());
            parts.push(done_date.format("%Y-%m-%d").to_string());
        } else {
            let prio_letter = match t.priority {
                TaskPriority::High => "(A)",
                TaskPriority::Medium => "(B)",
                TaskPriority::Low => "(C)",
            };
            parts.push(prio_letter.to_string());
        }

        let created = t.updated_at.with_timezone(&Local).date_naive();
        parts.push(created.format("%Y-%m-%d").to_string());
        parts.push(t.title.replace(['\r', '\n'], " "));

        if let Some(list) = cache.task_lists.iter().find(|l| l.id == t.list_id) {
            let proj: String = list
                .title
                .chars()
                .filter(|c| !c.is_whitespace())
                .take(24)
                .collect();
            if !proj.is_empty() {
                parts.push(format!("+{proj}"));
            }
        }

        if let Some(due) = t.due_date {
            parts.push(format!("due:{}", due.format("%Y-%m-%d")));
        }
        if let Some(rt) = t.reminder_time {
            parts.push(format!("at:{}", rt.format("%H:%M")));
        }
        if let Some(est) = t.estimate_minutes {
            parts.push(format!("est:{est}m"));
        }
        if t.recurrence != TaskRecurrence::None {
            parts.push(format!("rec:{}", t.recurrence.label(false).to_lowercase()));
        }
        if t.pinned {
            parts.push("pin:1".to_string());
        }
        parts.push(format!("q:{}", t.quadrant.tag().trim_matches(['[', ']'])));

        lines.push(parts.join(" "));
    }
    lines.join("\n")
}

/// Imports tasks from `todo.txt` text into `cache`. Returns the number of imported tasks.
pub fn import_todo_txt(cache: &mut CachedData, content: &str, enqueue_sync: bool) -> usize {
    let default_list = cache.ensure_default_list();
    let today = Local::now().date_naive();
    let mut imported = 0usize;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }
        let mut completed = false;
        if tokens[0] == "x" {
            completed = true;
            tokens.remove(0);
            if !tokens.is_empty() && NaiveDate::parse_from_str(tokens[0], "%Y-%m-%d").is_ok() {
                tokens.remove(0);
            }
        }

        let mut priority = TaskPriority::Medium;
        if !tokens.is_empty() && tokens[0].len() == 3 && tokens[0].starts_with('(') && tokens[0].ends_with(')') {
            match tokens[0].as_bytes()[1] {
                b'A' => priority = TaskPriority::High,
                b'B' => priority = TaskPriority::Medium,
                b'C'..=b'Z' => priority = TaskPriority::Low,
                _ => {}
            }
            tokens.remove(0);
        }

        // Optional creation date token
        if !tokens.is_empty() && NaiveDate::parse_from_str(tokens[0], "%Y-%m-%d").is_ok() {
            tokens.remove(0);
        }

        let mut due_date: Option<NaiveDate> = None;
        let mut reminder_time: Option<NaiveTime> = None;
        let mut estimate_minutes: Option<u32> = None;
        let mut recurrence = TaskRecurrence::None;
        let mut quadrant: Option<TaskQuadrant> = None;
        let mut pinned = false;
        let mut list_hint: Option<String> = None;
        let mut title_parts: Vec<&str> = Vec::new();

        for tok in tokens {
            if let Some(d) = tok.strip_prefix("due:") {
                if let Ok(parsed) = NaiveDate::parse_from_str(d, "%Y-%m-%d") {
                    due_date = Some(parsed);
                    continue;
                }
            } else if let Some(t) = tok.strip_prefix("at:") {
                if let Ok(parsed) = NaiveTime::parse_from_str(t, "%H:%M") {
                    reminder_time = Some(parsed);
                    continue;
                }
            } else if let Some(e) = tok.strip_prefix("est:") {
                if let Ok(m) = e.trim_end_matches(['m', 'M']).parse::<u32>() {
                    if m > 0 && m <= 1440 {
                        estimate_minutes = Some(m);
                        continue;
                    }
                }
            } else if let Some(r) = tok.strip_prefix("rec:") {
                recurrence = match r.to_lowercase().as_str() {
                    "daily" | "+1d" | "1d" => TaskRecurrence::Daily,
                    "weekdays" => TaskRecurrence::Weekdays,
                    "weekly" | "+1w" | "1w" => TaskRecurrence::Weekly,
                    "monthly" | "+1m" | "1m" => TaskRecurrence::Monthly,
                    _ => TaskRecurrence::None,
                };
                continue;
            } else if let Some(q) = tok.strip_prefix("q:") {
                quadrant = match q.to_uppercase().as_str() {
                    "Q1" => Some(TaskQuadrant::Q1UrgentImportant),
                    "Q2" => Some(TaskQuadrant::Q2NotUrgentImportant),
                    "Q3" => Some(TaskQuadrant::Q3UrgentNotImportant),
                    "Q4" => Some(TaskQuadrant::Q4Neither),
                    _ => None,
                };
                continue;
            } else if tok == "pin:1" {
                pinned = true;
                continue;
            } else if let Some(proj) = tok.strip_prefix('+') {
                if !proj.is_empty() {
                    list_hint = Some(proj.to_string());
                    continue;
                }
            }
            title_parts.push(tok);
        }

        let title = title_parts.join(" ").trim().to_string();
        if title.is_empty() {
            continue;
        }
        let target_list = list_hint
            .as_deref()
            .and_then(|hint| {
                let low = hint.to_lowercase();
                cache
                    .task_lists
                    .iter()
                    .find(|l| l.title.to_lowercase().contains(&low))
                    .map(|l| l.id.clone())
            })
            .unwrap_or_else(|| default_list.clone());
        let q = quadrant.unwrap_or_else(|| TaskQuadrant::infer(priority, due_date, today));
        let created = cache.add_task_with_options(
            target_list,
            title,
            None,
            due_date,
            reminder_time,
            priority,
            q,
            recurrence,
            None,
            enqueue_sync,
        );
        if let Some(est) = estimate_minutes {
            cache.set_task_estimate(&created.id, Some(est), enqueue_sync);
        }
        if pinned {
            cache.toggle_task_pin(&created.id, enqueue_sync);
        }
        if completed {
            cache.set_task_status(&created.id, TaskStatus::Completed, enqueue_sync);
        }
        imported += 1;
    }

    imported
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Exports tasks & focus timesheet data into RFC 4180 UTF-8 CSV (with BOM for Excel compatibility).
pub fn export_tasks_csv(cache: &CachedData) -> String {
    let mut out = String::from("\u{FEFF}Title,List,Status,Priority,Quadrant,DueDate,Time,EstimateMin,FocusedMin,Recurrence,Pinned,Notes\n");
    for t in &cache.tasks {
        if t.deleted {
            continue;
        }
        let list_name = cache
            .task_lists
            .iter()
            .find(|l| l.id == t.list_id)
            .map(|l| l.title.as_str())
            .unwrap_or("");
        let status = if t.is_completed() { "completed" } else { "active" };
        let prio = match t.priority {
            TaskPriority::High => "High",
            TaskPriority::Medium => "Medium",
            TaskPriority::Low => "Low",
        };
        let due = t
            .due_date
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        let time = t
            .reminder_time
            .map(|rt| rt.format("%H:%M").to_string())
            .unwrap_or_default();
        let est = t
            .estimate_minutes
            .map(|m| m.to_string())
            .unwrap_or_default();
        let rec = t.recurrence.label(false);
        let clean_notes = crate::storage::strip_metadata_from_notes(t.notes.as_deref())
            .unwrap_or_default();

        let row = [
            csv_escape(&t.title),
            csv_escape(list_name),
            status.to_string(),
            prio.to_string(),
            t.quadrant.tag().trim_matches(['[', ']']).to_string(),
            due,
            time,
            est,
            t.focused_minutes.to_string(),
            rec.to_string(),
            if t.pinned { "true" } else { "false" }.to_string(),
            csv_escape(&clean_notes),
        ]
        .join(",");
        out.push_str(&row);
        out.push('\n');
    }
    out
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

/// Imports tasks from a DeskDo CSV export (or generic `Title,...` CSV). Returns imported count.
pub fn import_tasks_csv(cache: &mut CachedData, content: &str, enqueue_sync: bool) -> usize {
    let default_list = cache.ensure_default_list();
    let today = Local::now().date_naive();
    let stripped = content.trim_start_matches('\u{FEFF}');
    let mut imported = 0usize;

    for (idx, line) in stripped.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols = parse_csv_line(trimmed);
        if cols.is_empty() || cols[0].is_empty() {
            continue;
        }
        if idx == 0 && (cols[0].eq_ignore_ascii_case("title") || cols[0] == "标题") {
            continue;
        }
        let title = cols[0].clone();
        let list_id = cols
            .get(1)
            .filter(|s| !s.is_empty())
            .and_then(|name| {
                let low = name.to_lowercase();
                cache
                    .task_lists
                    .iter()
                    .find(|l| l.title.to_lowercase().contains(&low))
                    .map(|l| l.id.clone())
            })
            .unwrap_or_else(|| default_list.clone());
        let completed = cols
            .get(2)
            .is_some_and(|s| s.eq_ignore_ascii_case("completed") || s.eq_ignore_ascii_case("done"));
        let priority = match cols.get(3).map(|s| s.to_lowercase()).as_deref() {
            Some("high") | Some("p1") => TaskPriority::High,
            Some("low") | Some("p3") => TaskPriority::Low,
            _ => TaskPriority::Medium,
        };
        let due_date = cols
            .get(5)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        let reminder_time = cols
            .get(6)
            .and_then(|s| NaiveTime::parse_from_str(s, "%H:%M").ok());
        let estimate = cols.get(7).and_then(|s| s.parse::<u32>().ok()).filter(|&m| m > 0);
        let focused = cols.get(8).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        let quadrant = match cols.get(4).map(|s| s.to_uppercase()).as_deref() {
            Some("Q1") => TaskQuadrant::Q1UrgentImportant,
            Some("Q2") => TaskQuadrant::Q2NotUrgentImportant,
            Some("Q3") => TaskQuadrant::Q3UrgentNotImportant,
            Some("Q4") => TaskQuadrant::Q4Neither,
            _ => TaskQuadrant::infer(priority, due_date, today),
        };
        let recurrence = match cols.get(9).map(|s| s.to_lowercase()).as_deref() {
            Some("daily") => TaskRecurrence::Daily,
            Some("weekdays") => TaskRecurrence::Weekdays,
            Some("weekly") => TaskRecurrence::Weekly,
            Some("monthly") => TaskRecurrence::Monthly,
            _ => TaskRecurrence::None,
        };
        let pinned = cols
            .get(10)
            .is_some_and(|s| s.eq_ignore_ascii_case("true") || s == "1");
        let notes = cols.get(11).filter(|s| !s.is_empty()).cloned();

        let created = cache.add_task_with_options(
            list_id,
            title,
            notes,
            due_date,
            reminder_time,
            priority,
            quadrant,
            recurrence,
            None,
            enqueue_sync,
        );
        if let Some(m) = estimate {
            cache.set_task_estimate(&created.id, Some(m), enqueue_sync);
        }
        if focused > 0 {
            cache.add_task_focus_minutes(&created.id, focused);
        }
        if pinned {
            cache.toggle_task_pin(&created.id, enqueue_sync);
        }
        if completed {
            cache.set_task_status(&created.id, TaskStatus::Completed, enqueue_sync);
        }
        imported += 1;
    }

    imported
}

fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Formats a single `CalendarEvent` as an RFC 5545 `VEVENT` block (reused by both `.ics` export and CalDAV `PUT`).
/// Preserves existing remote UIDs (containing `@`) so updating remote CalDAV events never creates duplicates,
/// and converts timed local events to UTC (`Z`) so iCloud / Nextcloud / Android native calendars never shift timezones.
pub fn format_vevent(ev: &CalendarEvent) -> String {
    use chrono::{Local, TimeZone};
    let mut out = String::new();
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    out.push_str("BEGIN:VEVENT\r\n");
    let uid = if ev.id.contains('@') {
        ev.id.clone()
    } else {
        format!("{}@deskdo", ev.id)
    };
    out.push_str(&format!("UID:{uid}\r\n"));
    out.push_str(&format!("DTSTAMP:{stamp}\r\n"));
    if ev.all_day || ev.start_time.is_none() {
        let next_day = ev.end_date.max(ev.start_date) + Duration::days(1);
        out.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", ev.start_date.format("%Y%m%d")));
        out.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", next_day.format("%Y%m%d")));
    } else {
        let st = ev.start_time.unwrap_or(NaiveTime::MIN);
        let eff_end_date = ev.end_date.max(ev.start_date);
        let et = ev.end_time.unwrap_or_else(|| {
            if eff_end_date == ev.start_date {
                CalendarEvent::clamp_single_day_end_time(st, 60)
            } else {
                st
            }
        });
        let fmt_utc = |d: NaiveDate, t: NaiveTime| -> String {
            let ndt = d.and_time(t);
            let local_dt = Local
                .from_local_datetime(&ndt)
                .earliest()
                .or_else(|| Local.from_local_datetime(&ndt).latest());
            if let Some(ldt) = local_dt {
                ldt.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ").to_string()
            } else {
                format!("{}T{}", d.format("%Y%m%d"), t.format("%H%M%S"))
            }
        };
        out.push_str(&format!("DTSTART:{}\r\n", fmt_utc(ev.start_date, st)));
        out.push_str(&format!("DTEND:{}\r\n", fmt_utc(eff_end_date, et)));
    }
    out.push_str(&format!("SUMMARY:{}\r\n", ics_escape(&ev.summary)));
    if let Some(desc) = ev.description.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("DESCRIPTION:{}\r\n", ics_escape(desc)));
    }
    if let Some(loc) = ev.location.as_deref().filter(|s| !s.trim().is_empty()) {
        out.push_str(&format!("LOCATION:{}\r\n", ics_escape(loc)));
    }
    out.push_str("END:VEVENT\r\n");
    out
}

/// Wraps a single `CalendarEvent` as a complete RFC 5545 `VCALENDAR` document.
pub fn format_single_event_ics(ev: &CalendarEvent) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//DeskDo//Calendar//EN\r\n{}END:VCALENDAR\r\n",
        format_vevent(ev)
    )
}

/// Exports all editable/local calendar events into a standard `.ics` iCalendar file.
pub fn export_events_ics(cache: &CachedData) -> String {
    let mut out = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//DeskDo//Calendar//EN\r\nCALSCALE:GREGORIAN\r\n",
    );
    for ev in &cache.events {
        out.push_str(&format_vevent(ev));
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Imports events from a local `.ics` file into the primary/local calendar. Returns imported count.
pub fn import_events_ics(cache: &mut CachedData, ics_text: &str, enqueue_sync: bool) -> usize {
    let cal_id = cache
        .calendars
        .iter()
        .find(|c| c.primary)
        .or_else(|| cache.calendars.first())
        .map(|c| c.id.clone())
        .unwrap_or_else(|| "local_calendar".to_string());
    let color_hex = cache
        .calendars
        .iter()
        .find(|c| c.id == cal_id)
        .map(|c| c.color_hex.clone())
        .unwrap_or_else(|| "#10B981".to_string());

    let parsed = crate::model::ics::parse_ics_events(ics_text, &cal_id, &color_hex);
    let mut imported = 0usize;
    for ev in parsed {
        let duplicate = cache.events.iter().any(|existing| {
            existing.start_date == ev.start_date
                && existing.start_time == ev.start_time
                && existing.summary == ev.summary
        });
        if duplicate {
            continue;
        }
        cache.add_calendar_event_range(
            cal_id.clone(),
            ev.summary,
            ev.description,
            ev.start_date,
            Some(ev.end_date),
            ev.start_time,
            ev.end_time,
            ev.all_day,
            enqueue_sync,
        );
        imported += 1;
    }
    imported
}

/// Returns `(total_estimate_mins, total_focused_mins)` for a slice of tasks.
pub fn summarize_task_time(tasks: &[&TaskItem]) -> (u32, u32) {
    let est = tasks.iter().filter_map(|t| t.estimate_minutes).sum();
    let spent = tasks.iter().map(|t| t.focused_minutes).sum();
    (est, spent)
}

/// Complete single-file portable DeskDo backup snapshot (config + task lists + tasks + habits +
/// Pomodoro history + local events; excludes encrypted OS credentials like OAuth/DAV passwords).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FullBackupSnapshot {
    pub version: u32,
    pub app_version: String,
    pub exported_at: chrono::DateTime<chrono::Utc>,
    pub config: crate::config::AppConfig,
    pub cache: CachedData,
}

pub fn export_full_backup_json(
    config: &crate::config::AppConfig,
    cache: &CachedData,
) -> Result<String, String> {
    let snap = FullBackupSnapshot {
        version: 1,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        exported_at: chrono::Utc::now(),
        config: config.clone(),
        cache: cache.clone(),
    };
    serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())
}

pub fn parse_full_backup_json(raw: &str) -> Result<FullBackupSnapshot, String> {
    if let Ok(mut snap) = serde_json::from_str::<FullBackupSnapshot>(raw) {
        snap.config.sanitize();
        return Ok(snap);
    }
    // Backward compatibility for legacy backups written with string `"version": "0.x.y"`
    let val: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("备份文件格式无效：{e}"))?;
    let mut cfg: crate::config::AppConfig = serde_json::from_value(
        val.get("config").cloned().ok_or("备份文件缺少 config 字段")?,
    )
    .map_err(|e| format!("配置字段解析失败：{e}"))?;
    cfg.sanitize();
    let cache: CachedData = serde_json::from_value(
        val.get("cache").cloned().ok_or("备份文件缺少 cache 字段")?,
    )
    .map_err(|e| format!("缓存字段解析失败：{e}"))?;
    let exported_at = val
        .get("exported_at")
        .and_then(|v| v.as_str())
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(chrono::Utc::now);
    Ok(FullBackupSnapshot {
        version: 1,
        app_version: val
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or(env!("CARGO_PKG_VERSION"))
            .to_string(),
        exported_at,
        config: cfg,
        cache,
    })
}

