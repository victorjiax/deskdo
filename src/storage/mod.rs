use crate::config::AppConfig;
use crate::model::{
    sample_data, CachedData, CalendarEvent, PendingOp, PendingOpRecord, TaskItem, TaskList,
    TaskPriority, TaskQuadrant, TaskStatus,
};
use chrono::{Local, NaiveDate, NaiveTime, Utc};
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Pure-Rust atomic local persistence engine with `.bak` backup rotation.
#[derive(Debug, Clone)]
pub struct LocalStore {
    data_dir: PathBuf,
}

impl LocalStore {
    pub fn default_dir() -> PathBuf {
        if let Ok(custom) = std::env::var("DESKDO_DIR") {
            if !custom.trim().is_empty() {
                return PathBuf::from(custom);
            }
        }
        ProjectDirs::from("io", "deskdo", "DeskDo")
            .map(|p| p.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".deskdo"))
    }

    pub fn new(data_dir: PathBuf) -> Result<Self, StorageError> {
        fs::create_dir_all(&data_dir)?;
        Ok(Self { data_dir })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    pub fn cache_path(&self) -> PathBuf {
        self.data_dir.join("cache.json")
    }

    pub fn load_config(&self) -> AppConfig {
        let path = self.config_path();
        Self::read_json_with_backup(&path).unwrap_or_default()
    }

    pub fn save_config(&self, config: &AppConfig) -> Result<(), StorageError> {
        Self::write_json_atomic(&self.config_path(), config)
    }

    pub fn load_cache(&self) -> CachedData {
        let path = self.cache_path();
        Self::read_json_with_backup(&path).unwrap_or_else(sample_data::build_demo_data)
    }

    pub fn save_cache(&self, cache: &CachedData) -> Result<(), StorageError> {
        Self::write_json_atomic(&self.cache_path(), cache)
    }

    pub fn clear_cache(&self) -> Result<(), StorageError> {
        for p in [self.cache_path(), Self::backup_path(&self.cache_path())] {
            if p.exists() {
                let _ = fs::remove_file(p);
            }
        }
        Ok(())
    }

    fn backup_path(path: &Path) -> PathBuf {
        let mut s = path.as_os_str().to_os_string();
        s.push(".bak");
        PathBuf::from(s)
    }

    fn temp_path(path: &Path) -> PathBuf {
        let mut s = path.as_os_str().to_os_string();
        s.push(".tmp");
        PathBuf::from(s)
    }

    fn read_json_with_backup<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
        if let Ok(bytes) = fs::read(path) {
            if let Ok(val) = serde_json::from_slice(&bytes) {
                return Some(val);
            }
        }
        let bak = Self::backup_path(path);
        if let Ok(bytes) = fs::read(&bak) {
            if let Ok(val) = serde_json::from_slice(&bytes) {
                tracing::warn!("Recovered {:?} from .bak backup", path);
                return Some(val);
            }
        }
        None
    }

    fn write_json_atomic<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = Self::temp_path(path);
        let bak = Self::backup_path(path);
        let payload = serde_json::to_vec_pretty(value)?;
        fs::write(&tmp, payload)?;

        if path.exists() {
            let _ = fs::copy(path, &bak);
        }
        #[cfg(windows)]
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

impl CachedData {
    pub fn ensure_default_list(&mut self) -> String {
        if let Some(first) = self.task_lists.first() {
            return first.id.clone();
        }
        let id = format!("local-list-{}", Uuid::new_v4());
        self.task_lists.push(TaskList {
            id: id.clone(),
            title: "My Tasks".to_string(),
            updated: Some(Utc::now()),
            is_local_only: true,
        });
        id
    }

    pub fn add_task_list(&mut self, title: String, enqueue_sync: bool) -> TaskList {
        let local_id = format!("local-list-{}", Uuid::new_v4());
        let list = TaskList {
            id: local_id.clone(),
            title: title.clone(),
            updated: Some(Utc::now()),
            is_local_only: true,
        };
        self.task_lists.push(list.clone());
        if enqueue_sync && !self.is_demo_data {
            self.enqueue(PendingOp::CreateList { local_id, title });
        }
        list
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_task(
        &mut self,
        list_id: String,
        title: String,
        notes: Option<String>,
        due_date: Option<NaiveDate>,
        reminder_time: Option<NaiveTime>,
        priority: TaskPriority,
        parent_id: Option<String>,
        enqueue_sync: bool,
    ) -> TaskItem {
        let today = Local::now().date_naive();
        let quadrant = TaskQuadrant::infer(priority, due_date, today);
        self.add_task_in_quadrant(
            list_id,
            title,
            notes,
            due_date,
            reminder_time,
            priority,
            quadrant,
            parent_id,
            enqueue_sync,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_task_in_quadrant(
        &mut self,
        list_id: String,
        title: String,
        notes: Option<String>,
        due_date: Option<NaiveDate>,
        reminder_time: Option<NaiveTime>,
        priority: TaskPriority,
        quadrant: TaskQuadrant,
        parent_id: Option<String>,
        enqueue_sync: bool,
    ) -> TaskItem {
        let local_id = format!("local-task-{}", Uuid::new_v4());
        let notes_with_meta = merge_metadata_into_notes(notes, reminder_time, Some(quadrant));
        let task = TaskItem {
            id: local_id.clone(),
            list_id: list_id.clone(),
            title: title.clone(),
            notes: notes_with_meta.clone(),
            due_date,
            reminder_time,
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: Utc::now(),
            parent_id: parent_id.clone(),
            position: None,
            priority,
            quadrant,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        };
        self.local_priorities.insert(local_id.clone(), priority);
        self.local_quadrants.insert(local_id.clone(), quadrant);
        if let Some(t) = reminder_time {
            self.local_reminder_times.insert(local_id.clone(), t);
        }
        self.tasks.push(task.clone());
        if enqueue_sync && !self.is_demo_data {
            self.enqueue(PendingOp::CreateTask {
                local_id,
                list_id,
                title,
                notes: notes_with_meta,
                due_date,
                parent_id,
            });
        }
        task
    }

    pub fn set_task_status(
        &mut self,
        task_id: &str,
        status: TaskStatus,
        enqueue_sync: bool,
    ) -> Option<(String, TaskStatus)> {
        let idx = self.tasks.iter().position(|t| t.id == task_id)?;
        let prev = self.tasks[idx].status;
        let title = self.tasks[idx].title.clone();
        self.tasks[idx].status = status;
        self.tasks[idx].updated_at = Utc::now();
        self.tasks[idx].completed_at = match status {
            TaskStatus::Completed => Some(Utc::now()),
            TaskStatus::NeedsAction => None,
        };
        if enqueue_sync && !self.is_demo_data {
            let t = self.tasks[idx].clone();
            self.enqueue(PendingOp::UpdateTask {
                list_id: t.list_id,
                task_id: t.id,
                title: t.title,
                notes: t.notes,
                due_date: t.due_date,
                status: t.status,
            });
        }
        Some((title, prev))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_task(
        &mut self,
        task_id: &str,
        title: String,
        notes: Option<String>,
        due_date: Option<NaiveDate>,
        reminder_time: Option<NaiveTime>,
        priority: TaskPriority,
        quadrant: TaskQuadrant,
        enqueue_sync: bool,
    ) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        let merged_notes = merge_metadata_into_notes(notes, reminder_time, Some(quadrant));
        self.tasks[idx].title = title.clone();
        self.tasks[idx].notes = merged_notes.clone();
        self.tasks[idx].due_date = due_date;
        self.tasks[idx].reminder_time = reminder_time;
        self.tasks[idx].priority = priority;
        self.tasks[idx].quadrant = quadrant;
        self.tasks[idx].updated_at = Utc::now();

        self.local_priorities.insert(task_id.to_string(), priority);
        self.local_quadrants.insert(task_id.to_string(), quadrant);
        if let Some(rt) = reminder_time {
            self.local_reminder_times.insert(task_id.to_string(), rt);
        } else {
            self.local_reminder_times.remove(task_id);
        }

        if enqueue_sync && !self.is_demo_data {
            let t = self.tasks[idx].clone();
            self.enqueue(PendingOp::UpdateTask {
                list_id: t.list_id,
                task_id: t.id,
                title: t.title,
                notes: t.notes,
                due_date: t.due_date,
                status: t.status,
            });
        }
        true
    }

    pub fn set_task_priority(&mut self, task_id: &str, priority: TaskPriority) {
        if let Some(t) = self.tasks.iter_mut().find(|t| t.id == task_id) {
            t.priority = priority;
            t.updated_at = Utc::now();
        }
        self.local_priorities.insert(task_id.to_string(), priority);
    }

    /// Updates a task's Eisenhower quadrant AND syncs the `[Q1]`–`[Q4]` tag to Google Tasks `notes`.
    pub fn set_task_quadrant(
        &mut self,
        task_id: &str,
        quadrant: TaskQuadrant,
        enqueue_sync: bool,
    ) {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return;
        };
        let clean_notes = strip_metadata_from_notes(self.tasks[idx].notes.as_deref());
        let rt = self.tasks[idx].reminder_time;
        let merged = merge_metadata_into_notes(clean_notes, rt, Some(quadrant));
        self.tasks[idx].quadrant = quadrant;
        self.tasks[idx].notes = merged;
        self.tasks[idx].priority = match quadrant {
            TaskQuadrant::Q1UrgentImportant => TaskPriority::High,
            TaskQuadrant::Q2NotUrgentImportant | TaskQuadrant::Q3UrgentNotImportant => {
                TaskPriority::Medium
            }
            TaskQuadrant::Q4Neither => TaskPriority::Low,
        };
        self.tasks[idx].updated_at = Utc::now();
        self.local_quadrants.insert(task_id.to_string(), quadrant);
        self.local_priorities
            .insert(task_id.to_string(), self.tasks[idx].priority);

        if enqueue_sync && !self.is_demo_data {
            let t = self.tasks[idx].clone();
            self.enqueue(PendingOp::UpdateTask {
                list_id: t.list_id,
                task_id: t.id,
                title: t.title,
                notes: t.notes,
                due_date: t.due_date,
                status: t.status,
            });
        }
    }

    pub fn delete_task(&mut self, task_id: &str, enqueue_sync: bool) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        self.tasks[idx].deleted = true;
        self.tasks[idx].updated_at = Utc::now();
        if enqueue_sync && !self.is_demo_data {
            let list_id = self.tasks[idx].list_id.clone();
            let id = self.tasks[idx].id.clone();
            self.enqueue(PendingOp::DeleteTask {
                list_id,
                task_id: id,
            });
        }
        true
    }

    pub fn restore_task(&mut self, task_id: &str, enqueue_sync: bool) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        self.tasks[idx].deleted = false;
        self.tasks[idx].status = TaskStatus::NeedsAction;
        self.tasks[idx].completed_at = None;
        self.tasks[idx].updated_at = Utc::now();
        if enqueue_sync && !self.is_demo_data {
            let t = self.tasks[idx].clone();
            self.enqueue(PendingOp::UpdateTask {
                list_id: t.list_id,
                task_id: t.id,
                title: t.title,
                notes: t.notes,
                due_date: t.due_date,
                status: TaskStatus::NeedsAction,
            });
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_calendar_event(
        &mut self,
        calendar_id: String,
        summary: String,
        description: Option<String>,
        start_date: NaiveDate,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
        enqueue_sync: bool,
    ) -> CalendarEvent {
        let color_hex = self
            .calendars
            .iter()
            .find(|c| c.id == calendar_id)
            .map(|c| c.color_hex.clone())
            .unwrap_or_else(|| "#10B981".to_string());

        let local_id = format!("local-ev-{}", Uuid::new_v4());
        let ev = CalendarEvent {
            id: local_id.clone(),
            calendar_id: calendar_id.clone(),
            summary: summary.clone(),
            description: description.clone(),
            location: None,
            html_link: None,
            color_hex,
            all_day,
            start_date,
            end_date: start_date,
            start_time: if all_day { None } else { start_time },
            end_time: if all_day { None } else { end_time },
            start_rfc3339: None,
            end_rfc3339: None,
        };
        self.events.push(ev.clone());
        if enqueue_sync && !self.is_demo_data {
            self.enqueue(PendingOp::CreateCalendarEvent {
                local_id,
                calendar_id,
                summary,
                description,
                start_date,
                start_time,
                end_time,
                all_day,
            });
        }
        ev
    }

    pub fn sorted_tasks<'a>(&'a self, filter: impl Fn(&TaskItem) -> bool) -> Vec<&'a TaskItem> {
        let mut out: Vec<&TaskItem> = self.tasks.iter().filter(|t| filter(t)).collect();
        out.sort_by(|a, b| {
            match (a.due_date, b.due_date) {
                (Some(da), Some(db)) => da.cmp(&db),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
            .then_with(|| a.quadrant.cmp(&b.quadrant))
            .then_with(|| a.priority.cmp(&b.priority))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        out
    }

    /// Generates a clean Markdown Daily Standup / Summary for clipboard export.
    pub fn export_today_markdown(&self, today: NaiveDate, is_zh: bool) -> String {
        let mut md = String::new();
        if is_zh {
            md.push_str(&format!("# {} 日报汇总\n\n", today.format("%Y-%m-%d")));
        } else {
            md.push_str(&format!("# Daily Summary ({})\n\n", today.format("%Y-%m-%d")));
        }

        let today_events: Vec<_> = self.events.iter().filter(|e| e.occurs_on(today)).collect();
        md.push_str(if is_zh { "## 今日日程\n" } else { "## Schedule\n" });
        if today_events.is_empty() {
            md.push_str(if is_zh { "- 暂无日程\n" } else { "- No events\n" });
        } else {
            for ev in today_events {
                md.push_str(&format!("- **{}** {}\n", ev.time_label(), ev.summary));
            }
        }
        md.push('\n');

        let active: Vec<_> = self
            .sorted_tasks(|t| t.is_active() && (t.due_date == Some(today) || t.is_overdue(today)));
        md.push_str(if is_zh { "## 进行中待办\n" } else { "## Active Tasks\n" });
        if active.is_empty() {
            md.push_str(if is_zh { "- 今日待办已清空\n" } else { "- All clear\n" });
        } else {
            for t in active {
                md.push_str(&format!("- [ ] {} {}\n", t.quadrant.tag(), t.title));
            }
        }
        md.push('\n');

        let done: Vec<_> = self
            .tasks
            .iter()
            .filter(|t| {
                !t.deleted
                    && t.is_completed()
                    && (t.due_date == Some(today)
                        || t.completed_at
                            .is_some_and(|c| c.with_timezone(&Local).date_naive() == today))
            })
            .collect();
        md.push_str(if is_zh { "## 今日已完成\n" } else { "## Completed Today\n" });
        if done.is_empty() {
            md.push_str(if is_zh { "- 暂无\n" } else { "- None yet\n" });
        } else {
            for t in done {
                md.push_str(&format!("- [x] {} {}\n", t.quadrant.tag(), t.title));
            }
        }

        md
    }

    fn enqueue(&mut self, op: PendingOp) {
        self.pending_ops.push(PendingOpRecord {
            op_id: Uuid::new_v4().to_string(),
            created_at: Utc::now(),
            attempts: 0,
            last_error: None,
            op,
        });
    }
}

/// Checks if a line is a DeskDo metadata header line (`[Q1]`..`[Q4]` and/or `⏰ HH:MM`).
fn is_metadata_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.starts_with("[Q1]")
        || trimmed.starts_with("[Q2]")
        || trimmed.starts_with("[Q3]")
        || trimmed.starts_with("[Q4]")
        || trimmed.starts_with("⏰ ")
        || trimmed.starts_with("[DeskDo Time:")
}

/// Removes DeskDo's synced metadata header (`[Q1]`–`[Q4]`, `⏰ HH:MM`) so the UI displays clean user notes.
pub fn strip_metadata_from_notes(notes: Option<&str>) -> Option<String> {
    let notes = notes?;
    let body: Vec<&str> = notes.lines().filter(|l| !is_metadata_line(l)).collect();
    let joined = body.join("\n");
    let trimmed = joined.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Embeds Eisenhower quadrant (`[Q1]`..`[Q4]`) and optional reminder time (`⏰ HH:MM`)
/// into Google Tasks `notes` so both sync natively across all devices!
pub fn merge_metadata_into_notes(
    notes: Option<String>,
    reminder_time: Option<NaiveTime>,
    quadrant: Option<TaskQuadrant>,
) -> Option<String> {
    let clean_body = strip_metadata_from_notes(notes.as_deref());
    let mut header_parts = Vec::new();
    if let Some(q) = quadrant {
        header_parts.push(q.tag().to_string());
    }
    if let Some(t) = reminder_time {
        header_parts.push(format!("⏰ {}", t.format("%H:%M")));
    }

    match (header_parts.is_empty(), clean_body) {
        (true, None) => None,
        (true, Some(b)) => Some(b),
        (false, None) => Some(header_parts.join(" ")),
        (false, Some(b)) => Some(format!("{}\n{}", header_parts.join(" "), b)),
    }
}

pub fn extract_reminder_time_from_notes(notes: Option<&str>) -> Option<NaiveTime> {
    let notes = notes?;
    for line in notes.lines() {
        if let Some(pos) = line.find("⏰ ") {
            let after = &line[pos + "⏰ ".len()..];
            let token = after.split_whitespace().next()?;
            if let Ok(t) = NaiveTime::parse_from_str(token.trim(), "%H:%M") {
                return Some(t);
            }
        }
    }
    None
}

pub fn extract_quadrant_from_notes(notes: Option<&str>) -> Option<TaskQuadrant> {
    let notes = notes?;
    for line in notes.lines() {
        for tok in line.split_whitespace() {
            if let Some(q) = TaskQuadrant::from_tag(tok) {
                return Some(q);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_save_and_backup_recovery() {
        let dir = std::env::temp_dir().join(format!("deskdo-test-{}", Uuid::new_v4()));
        let store = LocalStore::new(dir.clone()).unwrap();
        let mut cache = sample_data::build_demo_data();
        cache.is_demo_data = false;
        cache.add_task_in_quadrant(
            "demo-list-work".into(),
            "Verify atomic write".into(),
            Some("note".into()),
            NaiveDate::from_ymd_opt(2026, 12, 25),
            NaiveTime::from_hms_opt(14, 30, 0),
            TaskPriority::High,
            TaskQuadrant::Q1UrgentImportant,
            None,
            true,
        );
        store.save_cache(&cache).unwrap();
        store.save_cache(&cache).unwrap();

        fs::write(store.cache_path(), b"{corrupted json").unwrap();
        let loaded = store.load_cache();
        let t = loaded
            .tasks
            .iter()
            .find(|t| t.title == "Verify atomic write")
            .unwrap();
        assert_eq!(t.quadrant, TaskQuadrant::Q1UrgentImportant);
        assert_eq!(loaded.pending_ops.len(), 1);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn quadrant_and_reminder_metadata_roundtrip_for_google_tasks_sync() {
        let t = NaiveTime::from_hms_opt(9, 15, 0);
        let merged = merge_metadata_into_notes(
            Some("Bring slides".into()),
            t,
            Some(TaskQuadrant::Q3UrgentNotImportant),
        );
        assert_eq!(
            extract_quadrant_from_notes(merged.as_deref()),
            Some(TaskQuadrant::Q3UrgentNotImportant)
        );
        assert_eq!(extract_reminder_time_from_notes(merged.as_deref()), t);
        assert_eq!(
            strip_metadata_from_notes(merged.as_deref()).as_deref(),
            Some("Bring slides")
        );
    }

    #[test]
    fn moving_quadrant_enqueues_google_tasks_update() {
        let mut cache = sample_data::build_demo_data();
        cache.is_demo_data = false;
        let id = cache.tasks[0].id.clone();
        cache.set_task_quadrant(&id, TaskQuadrant::Q4Neither, true);
        assert_eq!(cache.tasks[0].quadrant, TaskQuadrant::Q4Neither);
        assert_eq!(
            extract_quadrant_from_notes(cache.tasks[0].notes.as_deref()),
            Some(TaskQuadrant::Q4Neither)
        );
        assert_eq!(cache.pending_ops.len(), 1);
    }

    #[test]
    fn exports_daily_markdown_summary() {
        let cache = sample_data::build_demo_data();
        let today = Local::now().date_naive();
        let md = cache.export_today_markdown(today, true);
        assert!(md.contains("日报汇总"));
        assert!(md.contains("[Q1]"));
    }
}
