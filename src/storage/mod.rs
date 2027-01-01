use crate::config::AppConfig;
use crate::model::{
    sample_data, CachedData, CalendarEvent, CalendarInfo, PendingOp, PendingOpRecord, TaskItem,
    TaskList, TaskPriority, TaskQuadrant, TaskRecurrence, TaskStatus,
};
use chrono::{Local, NaiveDate, NaiveTime, Utc};
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;

const DATA_DIR_POINTER_FILE: &str = "deskdo_data_dir.txt";

/// Snapshot tuple `(event, caldav_meta, was_caldav_dirty)` returned by `delete_calendar_event_for_undo`.
pub type DeletedEventUndo = (CalendarEvent, Option<(String, Option<String>)>, bool);

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Pure-Rust atomic local persistence engine with `.bak` backup rotation
/// and single-file portable mode (defaults to `<exe_dir>/deskdo_data`).
#[derive(Debug, Clone)]
pub struct LocalStore {
    data_dir: PathBuf,
}

impl LocalStore {
    /// Directory containing the running `deskdo.exe` binary.
    pub fn exe_dir() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
    }

    /// Default portable data directory located alongside the executable (`<exe_dir>/deskdo_data`),
    /// or `<exe_dir>` directly if `config.json` already exists right next to the exe.
    pub fn default_exe_data_dir() -> Option<PathBuf> {
        let exe_dir = Self::exe_dir()?;
        if exe_dir.join("config.json").exists() || exe_dir.join("cache.json").exists() {
            return Some(exe_dir);
        }
        Some(exe_dir.join("deskdo_data"))
    }

    /// Pointer file stored next to `deskdo.exe` when the user configures a custom data directory in Settings.
    pub fn pointer_file_path() -> Option<PathBuf> {
        Self::exe_dir().map(|d| d.join(DATA_DIR_POINTER_FILE))
    }

    fn is_dir_writable(dir: &Path) -> bool {
        if fs::create_dir_all(dir).is_err() {
            return false;
        }
        let probe = dir.join(".deskdo_write_probe");
        if fs::write(&probe, b"ok").is_ok() {
            let _ = fs::remove_file(&probe);
            true
        } else {
            false
        }
    }

    /// Resolves the active data directory in priority order:
    /// 1. CLI `--data-dir <PATH>`
    /// 2. Env `DESKDO_DATA_DIR` / `DESKDO_DIR`
    /// 3. Pointer file `<exe_dir>/deskdo_data_dir.txt` (set via Settings UI)
    /// 4. Portable default next to exe (`<exe_dir>/deskdo_data`, if writable)
    /// 5. Fallback OS user data dir (`%APPDATA%\DeskDo\data` / `$XDG_DATA_HOME/deskdo`)
    pub fn resolve_data_dir(cli_override: Option<&Path>) -> PathBuf {
        if let Some(p) = cli_override {
            if !p.as_os_str().is_empty() {
                return p.to_path_buf();
            }
        }
        for key in ["DESKDO_DATA_DIR", "DESKDO_DIR"] {
            if let Ok(custom) = std::env::var(key) {
                let t = custom.trim();
                if !t.is_empty() {
                    return PathBuf::from(t);
                }
            }
        }
        #[cfg(not(windows))]
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            let t = xdg.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("deskdo");
            }
        }

        if let Some(ptr_path) = Self::pointer_file_path() {
            if let Ok(raw) = fs::read_to_string(&ptr_path) {
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    let candidate = PathBuf::from(trimmed);
                    let resolved = if candidate.is_relative() {
                        Self::exe_dir()
                            .map(|d| d.join(&candidate))
                            .unwrap_or(candidate)
                    } else {
                        candidate
                    };
                    if Self::is_dir_writable(&resolved) {
                        return resolved;
                    }
                }
            }
        }

        if let Some(exe_data) = Self::default_exe_data_dir() {
            if Self::is_dir_writable(&exe_data) {
                return exe_data;
            }
        }

        ProjectDirs::from("io", "deskdo", "DeskDo")
            .map(|p| p.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".deskdo"))
    }

    pub fn default_dir() -> PathBuf {
        Self::resolve_data_dir(None)
    }

    pub fn new(data_dir: PathBuf) -> Result<Self, StorageError> {
        fs::create_dir_all(&data_dir)?;
        Ok(Self { data_dir })
    }

    /// Saves a custom data directory pointer next to `deskdo.exe` and migrates existing
    /// `config.json` and `cache.json` files to `new_dir` (never overwriting newer files).
    pub fn migrate_to(&mut self, new_dir: PathBuf, persist_pointer: bool) -> Result<(), StorageError> {
        fs::create_dir_all(&new_dir)?;
        if new_dir != self.data_dir {
            for fname in ["config.json", "cache.json", "credentials.json"] {
                let src = self.data_dir.join(fname);
                let dst = new_dir.join(fname);
                if src.exists() && !dst.exists() {
                    let _ = fs::copy(&src, &dst);
                }
            }
            self.data_dir = new_dir.clone();
        }
        if persist_pointer {
            if let Some(ptr) = Self::pointer_file_path() {
                let _ = fs::write(ptr, new_dir.to_string_lossy().as_bytes());
            }
        } else if let Some(ptr) = Self::pointer_file_path() {
            if ptr.exists() {
                let _ = fs::remove_file(ptr);
            }
        }
        Ok(())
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
        let mut cfg: AppConfig = Self::read_json_with_backup(&path).unwrap_or_default();
        cfg.sanitize();
        cfg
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

pub fn is_demo_id(id: &str) -> bool {
    id.starts_with("demo-") || id.starts_with("demo_")
}

impl CachedData {
    /// Clean, empty workspace for full-featured local-only (offline) usage without signing into Google.
    pub fn new_local_empty() -> Self {
        Self {
            account_email: None,
            weather: None,
            task_lists: vec![TaskList {
                id: "local-list-default".to_string(),
                title: "我的任务".to_string(),
                updated: Some(Utc::now()),
                is_local_only: true,
            }],
            tasks: Vec::new(),
            calendars: vec![CalendarInfo {
                id: "local_calendar".to_string(),
                summary: "本地日历".to_string(),
                color_hex: "#10B981".to_string(),
                primary: true,
                access_role: "owner".to_string(),
            }],
            events: Vec::new(),
            ics_events: Vec::new(),
            deleted_event_ids: Default::default(),
            caldav_meta: Default::default(),
            caldav_dirty_ids: Default::default(),
            caldav_pending_deletes: Default::default(),
            pomodoro_history: Vec::new(),
            habits: Vec::new(),
            local_priorities: Default::default(),
            local_quadrants: Default::default(),
            local_reminder_times: Default::default(),
            local_recurrences: Default::default(),
            local_pinned_ids: Default::default(),
            local_estimates: Default::default(),
            local_focused_minutes: Default::default(),
            pending_ops: Vec::new(),
            last_sync_utc: None,
            is_demo_data: false,
        }
    }

    /// Removes all built-in sample/demo items (`demo-*` / `demo_*`) while preserving any real local tasks,
    /// lists, or events the user created, transitioning cleanly into Local Offline Mode.
    pub fn clear_demo_data(&mut self) {
        self.tasks.retain(|t| !is_demo_id(&t.id));
        self.events.retain(|e| !is_demo_id(&e.id));
        self.task_lists.retain(|l| !is_demo_id(&l.id));
        self.calendars.retain(|c| !is_demo_id(&c.id));
        self.habits.retain(|h| !is_demo_id(&h.id));
        self.purge_demo_metadata();

        let default_list_id = self.ensure_default_list();
        // Remap any user-created tasks that had been placed inside a demo list
        for t in &mut self.tasks {
            if is_demo_id(&t.list_id) {
                t.list_id = default_list_id.clone();
            }
        }
        if self.calendars.is_empty() {
            self.calendars.push(CalendarInfo {
                id: "local_calendar".to_string(),
                summary: "本地日历".to_string(),
                color_hex: "#10B981".to_string(),
                primary: true,
                access_role: "owner".to_string(),
            });
        }
        let default_cal_id = self.calendars[0].id.clone();
        for ev in &mut self.events {
            if is_demo_id(&ev.calendar_id) {
                ev.calendar_id = default_cal_id.clone();
            }
        }
        self.is_demo_data = false;
    }

    /// Purges all stale demo entries from local metadata maps and pending sync queues.
    pub fn purge_demo_metadata(&mut self) {
        self.local_priorities.retain(|k, _| !is_demo_id(k));
        self.local_quadrants.retain(|k, _| !is_demo_id(k));
        self.local_reminder_times.retain(|k, _| !is_demo_id(k));
        self.local_pinned_ids.retain(|k| !is_demo_id(k));
        self.local_estimates.retain(|k, _| !is_demo_id(k));
        self.local_focused_minutes.retain(|k, _| !is_demo_id(k));
        self.pending_ops.retain(|r| match &r.op {
            PendingOp::CreateList { local_id, .. } => !is_demo_id(local_id),
            PendingOp::RenameList { list_id, .. } | PendingOp::DeleteList { list_id } => {
                !is_demo_id(list_id)
            }
            PendingOp::CreateTask { local_id, .. } => !is_demo_id(local_id),
            PendingOp::UpdateTask { task_id, list_id, .. } => {
                !is_demo_id(task_id) && !is_demo_id(list_id)
            }
            PendingOp::DeleteTask { task_id, list_id } => {
                !is_demo_id(task_id) && !is_demo_id(list_id)
            }
            PendingOp::CreateCalendarEvent { local_id, .. } => !is_demo_id(local_id),
            PendingOp::UpdateCalendarEvent { event_id, .. }
            | PendingOp::DeleteCalendarEvent { event_id, .. } => !is_demo_id(event_id),
        });
    }

    pub fn ensure_default_list(&mut self) -> String {
        if let Some(first) = self.task_lists.first() {
            return first.id.clone();
        }
        let id = format!("local-list-{}", Uuid::new_v4());
        self.task_lists.push(TaskList {
            id: id.clone(),
            title: "我的任务".to_string(),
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

    pub fn rename_task_list(&mut self, list_id: &str, new_title: String, enqueue_sync: bool) -> bool {
        let trimmed = new_title.trim().to_string();
        if trimmed.is_empty() {
            return false;
        }
        let Some(list) = self.task_lists.iter_mut().find(|l| l.id == list_id) else {
            return false;
        };
        list.title = trimmed.clone();
        list.updated = Some(Utc::now());
        if enqueue_sync && !self.is_demo_data && !is_demo_id(list_id) {
            self.enqueue(PendingOp::RenameList {
                list_id: list_id.to_string(),
                title: trimmed,
            });
        }
        true
    }

    pub fn delete_task_list(&mut self, list_id: &str, enqueue_sync: bool) -> bool {
        if self.task_lists.len() <= 1 {
            return false;
        }
        let before = self.task_lists.len();
        self.task_lists.retain(|l| l.id != list_id);
        if self.task_lists.len() == before {
            return false;
        }
        self.tasks.retain(|t| t.list_id != list_id);
        if enqueue_sync && !self.is_demo_data && !is_demo_id(list_id) {
            self.enqueue(PendingOp::DeleteList {
                list_id: list_id.to_string(),
            });
        }
        true
    }

    pub fn subtasks_of<'a>(&'a self, parent_id: &str) -> Vec<&'a TaskItem> {
        self.tasks
            .iter()
            .filter(|t| !t.deleted && t.parent_id.as_deref() == Some(parent_id))
            .collect()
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
        self.add_task_with_options(
            list_id,
            title,
            notes,
            due_date,
            reminder_time,
            priority,
            quadrant,
            TaskRecurrence::None,
            parent_id,
            enqueue_sync,
        )
    }

    /// Creates a task atomically with priority, quadrant, reminder time, and recurrence
    /// embedded directly into Google Tasks `notes` in a single `CreateTask` sync op.
    #[allow(clippy::too_many_arguments)]
    pub fn add_task_with_options(
        &mut self,
        list_id: String,
        title: String,
        notes: Option<String>,
        due_date: Option<NaiveDate>,
        reminder_time: Option<NaiveTime>,
        priority: TaskPriority,
        quadrant: TaskQuadrant,
        recurrence: TaskRecurrence,
        parent_id: Option<String>,
        enqueue_sync: bool,
    ) -> TaskItem {
        let estimate_minutes = extract_estimate_from_notes(notes.as_deref());
        let pinned = extract_pinned_from_notes(notes.as_deref());
        let local_id = format!("local-task-{}", Uuid::new_v4());
        let notes_with_meta = merge_metadata_into_notes_all(
            notes,
            reminder_time,
            Some(quadrant),
            recurrence,
            priority,
            pinned,
            estimate_minutes,
        );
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
            recurrence,
            pinned,
            estimate_minutes,
            focused_minutes: 0,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        };
        self.local_priorities.insert(local_id.clone(), priority);
        self.local_quadrants.insert(local_id.clone(), quadrant);
        if let Some(t) = reminder_time {
            self.local_reminder_times.insert(local_id.clone(), t);
        }
        if recurrence != TaskRecurrence::None {
            self.local_recurrences.insert(local_id.clone(), recurrence);
        }
        if pinned {
            self.local_pinned_ids.insert(local_id.clone());
        }
        if let Some(est) = estimate_minutes {
            self.local_estimates.insert(local_id.clone(), est);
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

    /// Unified natural-language quick-add entry point used across the main list bar,
    /// matrix cards, desktop calendar widget, quadrant widget, and taskbar flyout.
    /// Consistently parses date, time, recurrence, priority, quadrant (`!q1..q4`), and `#list`.
    pub fn add_task_from_quick_text(
        &mut self,
        raw: &str,
        today: NaiveDate,
        fallback_list_id: Option<String>,
        fallback_due: Option<NaiveDate>,
        default_quadrant: Option<TaskQuadrant>,
        enqueue_sync: bool,
    ) -> Option<TaskItem> {
        self.add_task_from_quick_text_with_overrides(
            raw,
            today,
            fallback_list_id,
            fallback_due,
            default_quadrant,
            None,
            None,
            None,
            None,
            enqueue_sync,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_task_from_quick_text_with_overrides(
        &mut self,
        raw: &str,
        today: NaiveDate,
        fallback_list_id: Option<String>,
        fallback_due: Option<NaiveDate>,
        default_quadrant: Option<TaskQuadrant>,
        manual_date: Option<NaiveDate>,
        manual_time: Option<NaiveTime>,
        manual_recurrence: Option<TaskRecurrence>,
        manual_priority: Option<TaskPriority>,
        enqueue_sync: bool,
    ) -> Option<TaskItem> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let parsed = crate::nlp::parse_quick_add(trimmed, today);
        let title = if parsed.clean_title.trim().is_empty() {
            trimmed.to_string()
        } else {
            parsed.clean_title
        };
        let list_id = if let Some(hint) = &parsed.list_hint {
            let low = hint.to_lowercase();
            self.task_lists
                .iter()
                .find(|l| l.title.to_lowercase().contains(&low))
                .map(|l| l.id.clone())
                .or(fallback_list_id)
                .unwrap_or_else(|| self.ensure_default_list())
        } else {
            fallback_list_id.unwrap_or_else(|| self.ensure_default_list())
        };
        let reminder_time = manual_time.or(parsed.time);
        // Preserve selected/manual date when the text only specified a time (e.g. `14:30 开会` on a chosen future date!)
        let due_date = manual_date.or_else(|| {
            if parsed.date_explicit {
                parsed.due_date
            } else {
                fallback_due.or(parsed.due_date)
            }
        });
        let explicit_prio = manual_priority.or(parsed.priority);
        let target_q = parsed.quadrant.or(default_quadrant).unwrap_or_else(|| {
            TaskQuadrant::infer(explicit_prio.unwrap_or(TaskPriority::Medium), due_date, today)
        });
        let priority = explicit_prio.unwrap_or_else(|| {
            if parsed.quadrant.is_some() || default_quadrant.is_some() {
                match target_q {
                    TaskQuadrant::Q1UrgentImportant => TaskPriority::High,
                    TaskQuadrant::Q2NotUrgentImportant | TaskQuadrant::Q3UrgentNotImportant => {
                        TaskPriority::Medium
                    }
                    TaskQuadrant::Q4Neither => TaskPriority::Low,
                }
            } else {
                TaskPriority::Medium
            }
        });
        let recurrence = manual_recurrence
            .filter(|r| *r != TaskRecurrence::None)
            .or(parsed.recurrence)
            .unwrap_or(TaskRecurrence::None);
        Some(self.add_task_with_options(
            list_id,
            title,
            None,
            due_date,
            reminder_time,
            priority,
            target_q,
            recurrence,
            None,
            enqueue_sync,
        ))
    }

    pub fn set_task_status(
        &mut self,
        task_id: &str,
        status: TaskStatus,
        enqueue_sync: bool,
    ) -> Option<(String, TaskStatus)> {
        self.set_task_status_with_spawn(task_id, status, enqueue_sync)
            .map(|(title, prev, _)| (title, prev))
    }

    /// Updates a task's completion status and returns `(title, prev_status, spawned_recurring_task_id)`.
    pub fn set_task_status_with_spawn(
        &mut self,
        task_id: &str,
        status: TaskStatus,
        enqueue_sync: bool,
    ) -> Option<(String, TaskStatus, Option<String>)> {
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

        // If transitioning from NeedsAction -> Completed on a recurring task, automatically
        // create the next scheduled occurrence preserving pinned & estimate_minutes!
        let mut spawned_id = None;
        if prev == TaskStatus::NeedsAction && status == TaskStatus::Completed {
            let rec = self.tasks[idx].recurrence;
            if rec != TaskRecurrence::None {
                let base_date = self.tasks[idx]
                    .due_date
                    .unwrap_or_else(|| Local::now().date_naive());
                if let Some(next_due) = rec.next_date(base_date) {
                    let src = self.tasks[idx].clone();
                    let clean_notes = strip_metadata_from_notes(src.notes.as_deref());
                    let merged_next_notes = merge_metadata_into_notes_all(
                        clean_notes,
                        src.reminder_time,
                        Some(src.quadrant),
                        rec,
                        src.priority,
                        src.pinned,
                        src.estimate_minutes,
                    );
                    let next_task = self.add_task_with_options(
                        src.list_id,
                        src.title,
                        merged_next_notes,
                        Some(next_due),
                        src.reminder_time,
                        src.priority,
                        src.quadrant,
                        rec,
                        src.parent_id,
                        enqueue_sync,
                    );
                    spawned_id = Some(next_task.id);
                }
            }
        }

        Some((title, prev, spawned_id))
    }

    /// Removes an auto-spawned next occurrence when undoing a recurring task completion.
    pub fn remove_spawned_task_for_undo(&mut self, task_id: &str, enqueue_sync: bool) {
        let _ = self.delete_task(task_id, enqueue_sync);
        self.tasks.retain(|t| t.id != task_id);
        self.local_priorities.remove(task_id);
        self.local_quadrants.remove(task_id);
        self.local_reminder_times.remove(task_id);
        self.local_recurrences.remove(task_id);
        self.local_pinned_ids.remove(task_id);
        self.local_estimates.remove(task_id);
        self.local_focused_minutes.remove(task_id);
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
        let rec = self.tasks[idx].recurrence;
        let pinned = self.tasks[idx].pinned;
        let estimate = self.tasks[idx].estimate_minutes;
        let merged_notes = merge_metadata_into_notes_all(
            notes,
            reminder_time,
            Some(quadrant),
            rec,
            priority,
            pinned,
            estimate,
        );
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

    /// Updates a task's recurrence rule and embeds `[REC:...]` into Google Tasks `notes`,
    /// preserving `[★]` pin and `[EST:...]` estimate tags.
    pub fn set_task_recurrence(
        &mut self,
        task_id: &str,
        recurrence: TaskRecurrence,
        enqueue_sync: bool,
    ) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        let clean = strip_metadata_from_notes(self.tasks[idx].notes.as_deref());
        let rt = self.tasks[idx].reminder_time;
        let q = self.tasks[idx].quadrant;
        let prio = self.tasks[idx].priority;
        let pinned = self.tasks[idx].pinned;
        let estimate = self.tasks[idx].estimate_minutes;
        let merged =
            merge_metadata_into_notes_all(clean, rt, Some(q), recurrence, prio, pinned, estimate);
        self.tasks[idx].recurrence = recurrence;
        self.tasks[idx].notes = merged;
        self.tasks[idx].updated_at = Utc::now();
        if recurrence == TaskRecurrence::None {
            self.local_recurrences.remove(task_id);
        } else {
            self.local_recurrences
                .insert(task_id.to_string(), recurrence);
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

    /// Updates a task's due date (used by Calendar Unscheduled one-click scheduling & batch overdue move).
    pub fn set_task_due_date(
        &mut self,
        task_id: &str,
        due_date: Option<NaiveDate>,
        enqueue_sync: bool,
    ) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        self.tasks[idx].due_date = due_date;
        self.tasks[idx].updated_at = Utc::now();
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

    /// Updates a task's due date AND reminder time atomically (used by Calendar Day Timeline Timeboxing).
    pub fn set_task_timebox(
        &mut self,
        task_id: &str,
        due_date: NaiveDate,
        reminder_time: Option<NaiveTime>,
        enqueue_sync: bool,
    ) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        let clean = strip_metadata_from_notes(self.tasks[idx].notes.as_deref());
        let q = self.tasks[idx].quadrant;
        let rec = self.tasks[idx].recurrence;
        let prio = self.tasks[idx].priority;
        let pinned = self.tasks[idx].pinned;
        let estimate = self.tasks[idx].estimate_minutes;
        let merged =
            merge_metadata_into_notes_all(clean, reminder_time, Some(q), rec, prio, pinned, estimate);
        self.tasks[idx].due_date = Some(due_date);
        self.tasks[idx].reminder_time = reminder_time;
        self.tasks[idx].notes = merged;
        self.tasks[idx].updated_at = Utc::now();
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

    /// Updates a task's estimated duration in minutes and syncs `[EST:XXm]` into Google Tasks notes.
    pub fn set_task_estimate(
        &mut self,
        task_id: &str,
        estimate_minutes: Option<u32>,
        enqueue_sync: bool,
    ) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        let normalized = estimate_minutes.filter(|&m| m > 0).map(|m| m.min(1440));
        let clean = strip_metadata_from_notes(self.tasks[idx].notes.as_deref());
        let rt = self.tasks[idx].reminder_time;
        let q = self.tasks[idx].quadrant;
        let rec = self.tasks[idx].recurrence;
        let prio = self.tasks[idx].priority;
        let pinned = self.tasks[idx].pinned;
        let merged =
            merge_metadata_into_notes_all(clean, rt, Some(q), rec, prio, pinned, normalized);
        self.tasks[idx].estimate_minutes = normalized;
        self.tasks[idx].notes = merged;
        self.tasks[idx].updated_at = Utc::now();
        if let Some(m) = normalized {
            self.local_estimates.insert(task_id.to_string(), m);
        } else {
            self.local_estimates.remove(task_id);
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

    /// Adds completed focus minutes to a task's cumulative counter and local mirror.
    pub fn add_task_focus_minutes(&mut self, task_id: &str, minutes: u32) -> bool {
        if minutes == 0 {
            return false;
        }
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        self.tasks[idx].focused_minutes = self.tasks[idx].focused_minutes.saturating_add(minutes);
        self.local_focused_minutes
            .insert(task_id.to_string(), self.tasks[idx].focused_minutes);
        true
    }

    /// Duplicates a task (including metadata, priority, quadrant, estimate, recurrence, and clean notes).
    pub fn duplicate_task(&mut self, task_id: &str, enqueue_sync: bool) -> Option<TaskItem> {
        let src = self.tasks.iter().find(|t| t.id == task_id)?.clone();
        let clean = strip_metadata_from_notes(src.notes.as_deref());
        let notes_with_meta = merge_metadata_into_notes_all(
            clean,
            src.reminder_time,
            Some(src.quadrant),
            src.recurrence,
            src.priority,
            src.pinned,
            src.estimate_minutes,
        );
        let copy_title = format!("{} (副本)", src.title);
        Some(self.add_task_with_options(
            src.list_id,
            copy_title,
            notes_with_meta,
            src.due_date,
            src.reminder_time,
            src.priority,
            src.quadrant,
            src.recurrence,
            src.parent_id,
            enqueue_sync,
        ))
    }

    /// Batch-reschedules all active overdue tasks to `target_date` (e.g. Today or Tomorrow).
    /// Returns the number of rescheduled tasks.
    pub fn reschedule_overdue_tasks(
        &mut self,
        today: NaiveDate,
        target_date: NaiveDate,
        enqueue_sync: bool,
    ) -> usize {
        let overdue_ids: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| t.is_overdue(today))
            .map(|t| t.id.clone())
            .collect();
        let count = overdue_ids.len();
        for id in overdue_ids {
            self.set_task_due_date(&id, Some(target_date), enqueue_sync);
        }
        count
    }

    pub fn set_task_priority(&mut self, task_id: &str, priority: TaskPriority) {
        self.set_task_priority_synced(task_id, priority, false);
    }

    /// Updates a task's priority and optionally embeds `[P1]`/`[P3]` into Google Tasks `notes`
    /// while preserving `[★]` pin and `[EST:...]` estimate metadata.
    pub fn set_task_priority_synced(
        &mut self,
        task_id: &str,
        priority: TaskPriority,
        enqueue_sync: bool,
    ) {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return;
        };
        let clean_notes = strip_metadata_from_notes(self.tasks[idx].notes.as_deref());
        let rt = self.tasks[idx].reminder_time;
        let q = self.tasks[idx].quadrant;
        let rec = self.tasks[idx].recurrence;
        let pinned = self.tasks[idx].pinned;
        let estimate = self.tasks[idx].estimate_minutes;
        let merged = merge_metadata_into_notes_all(
            clean_notes,
            rt,
            Some(q),
            rec,
            priority,
            pinned,
            estimate,
        );
        self.tasks[idx].priority = priority;
        self.tasks[idx].notes = merged;
        self.tasks[idx].updated_at = Utc::now();
        self.local_priorities.insert(task_id.to_string(), priority);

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

    /// Updates a task's Eisenhower quadrant AND syncs the `[Q1]`–`[Q4]` tag to Google Tasks `notes`,
    /// preserving `[★]` pin and `[EST:...]` estimate metadata.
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
        let rec = self.tasks[idx].recurrence;
        let pinned = self.tasks[idx].pinned;
        let estimate = self.tasks[idx].estimate_minutes;
        let prio = match quadrant {
            TaskQuadrant::Q1UrgentImportant => TaskPriority::High,
            TaskQuadrant::Q2NotUrgentImportant | TaskQuadrant::Q3UrgentNotImportant => {
                TaskPriority::Medium
            }
            TaskQuadrant::Q4Neither => TaskPriority::Low,
        };
        let merged = merge_metadata_into_notes_all(
            clean_notes,
            rt,
            Some(quadrant),
            rec,
            prio,
            pinned,
            estimate,
        );
        self.tasks[idx].quadrant = quadrant;
        self.tasks[idx].notes = merged;
        self.tasks[idx].priority = prio;
        self.tasks[idx].updated_at = Utc::now();
        self.local_quadrants.insert(task_id.to_string(), quadrant);
        self.local_priorities.insert(task_id.to_string(), prio);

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
            // If this local task was created offline and hasn't been pushed yet, simply cancel
            // its pending CreateTask + UpdateTask ops instead of enqueuing a doomed DeleteTask.
            let had_unsynced_create = self.pending_ops.iter().any(|rec| {
                matches!(&rec.op, PendingOp::CreateTask { local_id, .. } if local_id == task_id)
            });
            if had_unsynced_create {
                self.pending_ops.retain(|rec| match &rec.op {
                    PendingOp::CreateTask { local_id, .. } => local_id != task_id,
                    PendingOp::UpdateTask { task_id: tid, .. } => tid != task_id,
                    _ => true,
                });
            } else if !task_id.starts_with("local-task-") {
                let list_id = self.tasks[idx].list_id.clone();
                let id = self.tasks[idx].id.clone();
                self.enqueue(PendingOp::DeleteTask {
                    list_id,
                    task_id: id,
                });
            }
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
            if t.id.starts_with("local-task-") {
                self.enqueue(PendingOp::CreateTask {
                    local_id: t.id,
                    list_id: t.list_id,
                    title: t.title,
                    notes: t.notes,
                    due_date: t.due_date,
                    parent_id: t.parent_id,
                });
            } else {
                self.enqueue(PendingOp::UpdateTask {
                    list_id: t.list_id,
                    task_id: t.id,
                    title: t.title,
                    notes: t.notes,
                    due_date: t.due_date,
                    status: TaskStatus::NeedsAction,
                });
            }
        }
        true
    }

    /// Reverses a recent soft deletion (from the 8s Undo toast or `Ctrl+Z`), canceling any still-queued
    /// remote `DeleteTask` op before sync so the task is never deleted on Google Tasks.
    pub fn undo_delete_task(&mut self, task_id: &str, enqueue_sync: bool) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        if !self.tasks[idx].deleted {
            return false;
        }
        self.tasks[idx].deleted = false;
        self.tasks[idx].updated_at = Utc::now();

        let prev_len = self.pending_ops.len();
        self.pending_ops.retain(|rec| {
            !matches!(
                &rec.op,
                PendingOp::DeleteTask { task_id: tid, .. } if tid == task_id
            )
        });
        let canceled_pending_delete = self.pending_ops.len() < prev_len;

        if enqueue_sync && !self.is_demo_data && !canceled_pending_delete {
            let t = self.tasks[idx].clone();
            self.enqueue(PendingOp::CreateTask {
                local_id: t.id,
                list_id: t.list_id,
                title: t.title,
                notes: t.notes,
                due_date: t.due_date,
                parent_id: t.parent_id,
            });
        }
        true
    }

    /// Toggles the pinned/starred state of a task, persisting locally and syncing `[★]` in Google Tasks notes.
    pub fn toggle_task_pin(&mut self, task_id: &str, enqueue_sync: bool) -> Option<bool> {
        let idx = self.tasks.iter().position(|t| t.id == task_id)?;
        let next = !self.tasks[idx].pinned;
        self.tasks[idx].pinned = next;
        let clean = strip_metadata_from_notes(self.tasks[idx].notes.as_deref());
        let rt = self.tasks[idx].reminder_time;
        let q = self.tasks[idx].quadrant;
        let rec = self.tasks[idx].recurrence;
        let prio = self.tasks[idx].priority;
        let estimate = self.tasks[idx].estimate_minutes;
        self.tasks[idx].notes =
            merge_metadata_into_notes_all(clean, rt, Some(q), rec, prio, next, estimate);
        self.tasks[idx].updated_at = Utc::now();
        if next {
            self.local_pinned_ids.insert(task_id.to_string());
        } else {
            self.local_pinned_ids.remove(task_id);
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
        Some(next)
    }

    pub fn add_habit(&mut self, title: String, color_hex: String) -> Option<crate::model::HabitItem> {
        let trimmed = title.trim().to_string();
        if trimmed.is_empty() {
            return None;
        }
        let item = crate::model::HabitItem {
            id: format!("habit-{}", Uuid::new_v4()),
            name: trimmed,
            color_hex: if color_hex.starts_with('#') {
                color_hex
            } else {
                "#10B981".to_string()
            },
            completed_dates: Vec::new(),
        };
        self.habits.push(item.clone());
        Some(item)
    }

    pub fn toggle_habit_on_date(&mut self, habit_id: &str, date: NaiveDate) -> Option<bool> {
        let h = self.habits.iter_mut().find(|h| h.id == habit_id)?;
        Some(h.toggle_date(date))
    }

    pub fn delete_habit(&mut self, habit_id: &str) -> bool {
        let before = self.habits.len();
        self.habits.retain(|h| h.id != habit_id);
        self.habits.len() < before
    }

    pub fn batch_set_due_date(
        &mut self,
        task_ids: &[String],
        due_date: Option<NaiveDate>,
        enqueue_sync: bool,
    ) -> usize {
        let mut count = 0;
        for id in task_ids {
            if self.set_task_due_date(id, due_date, enqueue_sync) {
                count += 1;
            }
        }
        count
    }

    pub fn batch_move_to_list(
        &mut self,
        task_ids: &[String],
        new_list_id: &str,
        enqueue_sync: bool,
    ) -> usize {
        let mut count = 0;
        for id in task_ids {
            if self.move_task_to_list(id, new_list_id.to_string(), enqueue_sync) {
                count += 1;
            }
        }
        count
    }

    pub fn batch_complete_tasks(&mut self, task_ids: &[String], enqueue_sync: bool) -> usize {
        let mut count = 0;
        for id in task_ids {
            if self
                .set_task_status(id, TaskStatus::Completed, enqueue_sync)
                .is_some()
            {
                count += 1;
            }
        }
        count
    }

    pub fn batch_delete_tasks(&mut self, task_ids: &[String], enqueue_sync: bool) -> usize {
        let mut count = 0;
        for id in task_ids {
            if self.delete_task(id, enqueue_sync) {
                count += 1;
            }
        }
        count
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
        self.add_calendar_event_range(
            calendar_id,
            summary,
            description,
            start_date,
            None,
            start_time,
            end_time,
            all_day,
            enqueue_sync,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_calendar_event_range(
        &mut self,
        calendar_id: String,
        summary: String,
        description: Option<String>,
        start_date: NaiveDate,
        end_date: Option<NaiveDate>,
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

        let is_caldav = calendar_id.starts_with("caldav:");
        let effective_end = end_date.unwrap_or(start_date).max(start_date);
        let local_id = if is_caldav {
            format!("caldav-{}@deskdo", Uuid::new_v4())
        } else {
            format!("local-ev-{}", Uuid::new_v4())
        };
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
            end_date: effective_end,
            start_time: if all_day { None } else { start_time },
            end_time: if all_day { None } else { end_time },
            start_rfc3339: None,
            end_rfc3339: None,
        };
        self.events.push(ev.clone());
        if is_caldav {
            self.caldav_dirty_ids.insert(local_id);
        } else if enqueue_sync && !self.is_demo_data {
            self.enqueue(PendingOp::CreateCalendarEvent {
                local_id,
                calendar_id,
                summary,
                description,
                start_date,
                end_date: Some(effective_end),
                start_time,
                end_time,
                all_day,
            });
        }
        ev
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_calendar_event(
        &mut self,
        event_id: &str,
        summary: String,
        description: Option<String>,
        start_date: NaiveDate,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
        enqueue_sync: bool,
    ) -> bool {
        self.update_calendar_event_range(
            event_id,
            summary,
            description,
            start_date,
            None,
            start_time,
            end_time,
            all_day,
            enqueue_sync,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_calendar_event_range(
        &mut self,
        event_id: &str,
        summary: String,
        description: Option<String>,
        start_date: NaiveDate,
        end_date: Option<NaiveDate>,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
        enqueue_sync: bool,
    ) -> bool {
        let Some(ev) = self.events.iter_mut().find(|e| e.id == event_id) else {
            return false;
        };
        let effective_end = end_date.unwrap_or(start_date).max(start_date);
        ev.summary = summary.clone();
        ev.description = description.clone();
        ev.start_date = start_date;
        ev.end_date = effective_end;
        ev.all_day = all_day;
        ev.start_time = if all_day { None } else { start_time };
        ev.end_time = if all_day { None } else { end_time };
        let calendar_id = ev.calendar_id.clone();

        if calendar_id.starts_with("caldav:") {
            self.caldav_dirty_ids.insert(event_id.to_string());
        } else if enqueue_sync && !self.is_demo_data && !is_demo_id(event_id) {
            self.enqueue(PendingOp::UpdateCalendarEvent {
                event_id: event_id.to_string(),
                calendar_id,
                summary,
                description,
                start_date,
                end_date: Some(effective_end),
                start_time,
                end_time,
                all_day,
            });
        }
        true
    }

    pub fn delete_calendar_event(&mut self, event_id: &str, enqueue_sync: bool) -> bool {
        self.delete_calendar_event_for_undo(event_id, enqueue_sync)
            .is_some()
    }

    /// Deletes a calendar event while returning its snapshot + CalDAV metadata so an 8-second
    /// `Ctrl+Z` undo can cleanly restore it (including canceling pending remote deletions).
    pub fn delete_calendar_event_for_undo(
        &mut self,
        event_id: &str,
        enqueue_sync: bool,
    ) -> Option<DeletedEventUndo> {
        let pos = self.events.iter().position(|e| e.id == event_id)?;
        let removed = self.events.remove(pos);
        if removed.calendar_id.starts_with("caldav:") {
            let was_dirty = self.caldav_dirty_ids.remove(&removed.id);
            let meta = self.caldav_meta.remove(&removed.id);
            if let Some((ref href, _)) = meta {
                self.caldav_pending_deletes
                    .insert(removed.id.clone(), href.clone());
            }
            return Some((removed, meta, was_dirty));
        }
        if !self.is_demo_data && !is_demo_id(event_id) {
            self.deleted_event_ids.insert(removed.id.clone(), Utc::now());
        }
        if enqueue_sync && !self.is_demo_data && !is_demo_id(event_id) {
            self.enqueue(PendingOp::DeleteCalendarEvent {
                calendar_id: removed.calendar_id.clone(),
                event_id: removed.id.clone(),
            });
        }
        Some((removed, None, false))
    }

    /// Restores a recently deleted calendar event (8s undo / `Ctrl+Z`), canceling any unsent
    /// remote deletion op or re-enqueuing creation if the deletion had already been flushed.
    /// Returns the restored event's `calendar_id`.
    pub fn undo_delete_calendar_event(
        &mut self,
        event: CalendarEvent,
        caldav_meta: Option<(String, Option<String>)>,
        was_caldav_dirty: bool,
        enqueue_sync: bool,
    ) -> String {
        let cal_id = event.calendar_id.clone();
        if cal_id.starts_with("caldav:") {
            let was_pending_delete = self.caldav_pending_deletes.remove(&event.id).is_some();
            if let Some(meta) = caldav_meta {
                self.caldav_meta.insert(event.id.clone(), meta);
                if was_caldav_dirty || !was_pending_delete {
                    // If DELETE had already been flushed remotely, re-PUT on next sync!
                    self.caldav_dirty_ids.insert(event.id.clone());
                }
            } else {
                self.caldav_dirty_ids.insert(event.id.clone());
            }
            if !self.events.iter().any(|e| e.id == event.id) {
                self.events.push(event);
                self.events.sort_by(|a, b| {
                    a.start_date
                        .cmp(&b.start_date)
                        .then_with(|| a.all_day.cmp(&b.all_day).reverse())
                        .then_with(|| a.start_time.cmp(&b.start_time))
                });
            }
            return cal_id;
        }

        self.deleted_event_ids.remove(&event.id);
        let mut canceled_queued_delete = false;
        let before = self.pending_ops.len();
        self.pending_ops.retain(|rec| {
            !matches!(
                &rec.op,
                PendingOp::DeleteCalendarEvent { event_id, .. } if event_id == &event.id
            )
        });
        if self.pending_ops.len() < before {
            canceled_queued_delete = true;
        }

        if canceled_queued_delete || !enqueue_sync || self.is_demo_data || is_demo_id(&event.id) {
            if !self.events.iter().any(|e| e.id == event.id) {
                self.events.push(event);
                self.events.sort_by(|a, b| {
                    a.start_date
                        .cmp(&b.start_date)
                        .then_with(|| a.all_day.cmp(&b.all_day).reverse())
                        .then_with(|| a.start_time.cmp(&b.start_time))
                });
            }
        } else {
            // The DELETE had already been synced to Google — recreate cleanly so Google & local stay in sync
            self.add_calendar_event_range(
                cal_id.clone(),
                event.summary,
                event.description,
                event.start_date,
                Some(event.end_date),
                event.start_time,
                event.end_time,
                event.all_day,
                true,
            );
        }
        cal_id
    }

    /// Moves a writable calendar event (Google / CalDAV / local) to `new_start_date`, automatically
    /// preserving any multi-day duration span. Skips read-only ICS or RRULE-expanded CalDAV events.
    /// Returns `Some(calendar_id)` when rescheduled.
    pub fn reschedule_calendar_event_to_date(
        &mut self,
        event_id: &str,
        new_start_date: NaiveDate,
        enqueue_sync: bool,
    ) -> Option<String> {
        let ev = self.events.iter().find(|e| e.id == event_id)?.clone();
        if ev.id.starts_with("ics:")
            || ev.calendar_id.starts_with("ics:")
            || (ev.calendar_id.starts_with("caldav:")
                && crate::model::ics::is_rrule_expanded_event_id(&ev.id))
        {
            return None;
        }
        if ev.start_date == new_start_date {
            return None;
        }
        let span_days = (ev.end_date - ev.start_date).num_days().max(0);
        let new_end = new_start_date + chrono::Duration::days(span_days);
        if self.update_calendar_event_range(
            event_id,
            ev.summary,
            ev.description,
            new_start_date,
            Some(new_end),
            ev.start_time,
            ev.end_time,
            ev.all_day,
            enqueue_sync,
        ) {
            self.events.sort_by(|a, b| {
                a.start_date
                    .cmp(&b.start_date)
                    .then_with(|| a.all_day.cmp(&b.all_day).reverse())
                    .then_with(|| a.start_time.cmp(&b.start_time))
            });
            Some(ev.calendar_id)
        } else {
            None
        }
    }

    /// Duplicates an editable calendar event on the same date/time (preserving multi-day span & calendar source).
    pub fn duplicate_calendar_event(
        &mut self,
        event_id: &str,
        enqueue_sync: bool,
    ) -> Option<CalendarEvent> {
        let src = self.events.iter().find(|e| e.id == event_id)?.clone();
        if src.id.starts_with("ics:") || src.calendar_id.starts_with("ics:") {
            return None;
        }
        let created = self.add_calendar_event_range(
            src.calendar_id,
            src.summary,
            src.description,
            src.start_date,
            Some(src.end_date),
            src.start_time,
            src.end_time,
            src.all_day,
            enqueue_sync,
        );
        Some(created)
    }

    /// Postpones all active unfinished tasks due today or overdue to `tomorrow` in one click.
    pub fn postpone_unfinished_today_to_tomorrow(
        &mut self,
        today: NaiveDate,
        enqueue_sync: bool,
    ) -> usize {
        let tomorrow = today + chrono::Duration::days(1);
        let ids: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| {
                t.is_active()
                    && t.parent_id.is_none()
                    && t.due_date.is_some_and(|d| d <= today)
            })
            .map(|t| t.id.clone())
            .collect();
        self.batch_set_due_date(&ids, Some(tomorrow), enqueue_sync)
    }

    /// Promotes any non-demo local-only lists, tasks (parents before subtasks), and events
    /// created while offline/logged-out into `pending_ops` so signing in to Google uploads
    /// them instead of wiping them out on the first remote snapshot.
    pub fn enqueue_unsynced_local_items_for_google(&mut self, include_events: bool) -> usize {
        if self.is_demo_data {
            return 0;
        }
        let mut queued_lists = std::collections::HashSet::new();
        let mut queued_tasks = std::collections::HashSet::new();
        let mut queued_events = std::collections::HashSet::new();
        for rec in &self.pending_ops {
            match &rec.op {
                PendingOp::CreateList { local_id, .. } => {
                    queued_lists.insert(local_id.clone());
                }
                PendingOp::CreateTask { local_id, .. } => {
                    queued_tasks.insert(local_id.clone());
                }
                PendingOp::CreateCalendarEvent { local_id, .. } => {
                    queued_events.insert(local_id.clone());
                }
                _ => {}
            }
        }

        let mut added = 0usize;
        let local_lists: Vec<(String, String)> = self
            .task_lists
            .iter()
            .filter(|l| {
                l.id.starts_with("local-list-")
                    && l.id != "local-list-default"
                    && !is_demo_id(&l.id)
                    && !queued_lists.contains(&l.id)
            })
            .map(|l| (l.id.clone(), l.title.clone()))
            .collect();
        for (local_id, title) in local_lists {
            self.enqueue(PendingOp::CreateList { local_id, title });
            added += 1;
        }

        // Enqueue top-level local tasks first, then subtasks so parent IDs remap cleanly.
        let mut local_tasks: Vec<TaskItem> = self
            .tasks
            .iter()
            .filter(|t| {
                t.id.starts_with("local-task-")
                    && !t.deleted
                    && !is_demo_id(&t.id)
                    && !queued_tasks.contains(&t.id)
            })
            .cloned()
            .collect();
        local_tasks.sort_by_key(|t| t.parent_id.is_some());
        for t in local_tasks {
            self.enqueue(PendingOp::CreateTask {
                local_id: t.id.clone(),
                list_id: t.list_id.clone(),
                title: t.title.clone(),
                notes: t.notes.clone(),
                due_date: t.due_date,
                parent_id: t.parent_id.clone(),
            });
            if t.is_completed() {
                self.enqueue(PendingOp::UpdateTask {
                    list_id: t.list_id,
                    task_id: t.id,
                    title: t.title,
                    notes: t.notes,
                    due_date: t.due_date,
                    status: t.status,
                });
            }
            added += 1;
        }

        if include_events {
            let local_events: Vec<CalendarEvent> = self
                .events
                .iter()
                .filter(|e| {
                    e.id.starts_with("local-ev-")
                        && !e.calendar_id.starts_with("caldav:")
                        && !is_demo_id(&e.id)
                        && !queued_events.contains(&e.id)
                })
                .cloned()
                .collect();
            for ev in local_events {
                self.enqueue(PendingOp::CreateCalendarEvent {
                    local_id: ev.id,
                    calendar_id: ev.calendar_id,
                    summary: ev.summary,
                    description: ev.description,
                    start_date: ev.start_date,
                    end_date: Some(ev.end_date),
                    start_time: ev.start_time,
                    end_time: ev.end_time,
                    all_day: ev.all_day,
                });
                added += 1;
            }
        }
        added
    }

    /// Moves a task to another list (deleting from old list & creating in new list when syncing).
    pub fn move_task_to_list(
        &mut self,
        task_id: &str,
        new_list_id: String,
        enqueue_sync: bool,
    ) -> bool {
        let Some(idx) = self.tasks.iter().position(|t| t.id == task_id) else {
            return false;
        };
        if self.tasks[idx].list_id == new_list_id || new_list_id.trim().is_empty() {
            return false;
        }
        let old_list_id = self.tasks[idx].list_id.clone();
        self.tasks[idx].list_id = new_list_id.clone();
        self.tasks[idx].parent_id = None;
        self.tasks[idx].updated_at = Utc::now();
        if enqueue_sync && !self.is_demo_data {
            let t = self.tasks[idx].clone();
            self.enqueue(PendingOp::DeleteTask {
                list_id: old_list_id,
                task_id: t.id.clone(),
            });
            self.enqueue(PendingOp::CreateTask {
                local_id: t.id,
                list_id: new_list_id,
                title: t.title,
                notes: t.notes,
                due_date: t.due_date,
                parent_id: None,
            });
        }
        true
    }

    pub fn sorted_tasks(&self, filter: impl Fn(&TaskItem) -> bool) -> Vec<&TaskItem> {
        self.sorted_tasks_by(crate::model::TaskSortMode::Smart, filter)
    }

    pub fn sorted_tasks_by(
        &self,
        mode: crate::model::TaskSortMode,
        filter: impl Fn(&TaskItem) -> bool,
    ) -> Vec<&TaskItem> {
        let mut out: Vec<&TaskItem> = self.tasks.iter().filter(|t| filter(t)).collect();
        out.sort_by(|a, b| {
            let done_ord = a.is_completed().cmp(&b.is_completed());
            if done_ord != std::cmp::Ordering::Equal {
                return done_ord;
            }
            let pin_ord = b.pinned.cmp(&a.pinned);
            if pin_ord != std::cmp::Ordering::Equal {
                return pin_ord;
            }
            match mode {
                crate::model::TaskSortMode::Smart | crate::model::TaskSortMode::DueDate => {
                    match (a.due_date, b.due_date) {
                        (Some(da), Some(db)) => da.cmp(&db),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    }
                    .then_with(|| a.quadrant.cmp(&b.quadrant))
                    .then_with(|| a.priority.cmp(&b.priority))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                }
                crate::model::TaskSortMode::Priority => a
                    .priority
                    .cmp(&b.priority)
                    .then_with(|| a.quadrant.cmp(&b.quadrant))
                    .then_with(|| a.due_date.is_none().cmp(&b.due_date.is_none()))
                    .then_with(|| a.due_date.cmp(&b.due_date))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
                crate::model::TaskSortMode::Quadrant => a
                    .quadrant
                    .cmp(&b.quadrant)
                    .then_with(|| a.priority.cmp(&b.priority))
                    .then_with(|| a.due_date.is_none().cmp(&b.due_date.is_none()))
                    .then_with(|| a.due_date.cmp(&b.due_date))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            }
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

    /// Generates a 7-day Weekly Focus & Task Timesheet Markdown report.
    pub fn export_weekly_markdown(&self, today: NaiveDate, is_zh: bool) -> String {
        let week_start = today - chrono::Duration::days(6);
        let mut md = String::new();
        if is_zh {
            md.push_str(&format!(
                "# 周报与工时汇总 ({} ~ {})\n\n",
                week_start.format("%Y-%m-%d"),
                today.format("%Y-%m-%d")
            ));
        } else {
            md.push_str(&format!(
                "# Weekly Focus & Tasks Report ({} ~ {})\n\n",
                week_start.format("%Y-%m-%d"),
                today.format("%Y-%m-%d")
            ));
        }

        let mut total_focus_mins: u32 = 0;
        let mut total_sessions: usize = 0;
        for rec in &self.pomodoro_history {
            let d = rec.finished_at.with_timezone(&Local).date_naive();
            if d >= week_start && d <= today {
                total_focus_mins += rec.duration_minutes as u32;
                total_sessions += 1;
            }
        }
        let completed_week: Vec<&TaskItem> = self
            .tasks
            .iter()
            .filter(|t| {
                !t.deleted
                    && t.is_completed()
                    && t.completed_at.is_some_and(|c| {
                        let d = c.with_timezone(&Local).date_naive();
                        d >= week_start && d <= today
                    })
            })
            .collect();

        if is_zh {
            md.push_str(&format!(
                "- 专注统计：共 **{} 次番茄**，累计 **{} 分钟**（{:.1} 小时）\n- 本周完成任务：**{} 项**\n\n",
                total_sessions,
                total_focus_mins,
                total_focus_mins as f32 / 60.0,
                completed_week.len()
            ));
            md.push_str("## 本周完成任务\n");
        } else {
            md.push_str(&format!(
                "- Focus: **{} sessions**, **{} min** ({:.1} hrs)\n- Completed tasks: **{}**\n\n",
                total_sessions,
                total_focus_mins,
                total_focus_mins as f32 / 60.0,
                completed_week.len()
            ));
            md.push_str("## Completed This Week\n");
        }

        if completed_week.is_empty() {
            md.push_str(if is_zh { "- 暂无\n" } else { "- None\n" });
        } else {
            for t in completed_week {
                let est = t
                    .estimate_minutes
                    .map(|m| format!(" (预估 {m}m)"))
                    .unwrap_or_default();
                let spent = if t.focused_minutes > 0 {
                    format!(" [实耗 {}m]", t.focused_minutes)
                } else {
                    String::new()
                };
                md.push_str(&format!("- [x] {} {}{}{}\n", t.quadrant.tag(), t.title, est, spent));
            }
        }

        if !self.habits.is_empty() {
            md.push_str(if is_zh {
                "\n## 每日习惯打卡\n"
            } else {
                "\n## Daily Habits\n"
            });
            for h in &self.habits {
                let mut hits = 0usize;
                for offset in 0..7 {
                    let d = week_start + chrono::Duration::days(offset);
                    if h.is_done_on(d) {
                        hits += 1;
                    }
                }
                md.push_str(&format!(
                    "- **{}**: {}/7 天 (连胜 {} 天)\n",
                    h.name,
                    hits,
                    h.streak(today)
                ));
            }
        }

        md
    }

    /// Iterates over all Google Calendar / local events plus any subscribed read-only `.ics` events.
    pub fn all_events(&self) -> impl Iterator<Item = &CalendarEvent> {
        self.events.iter().chain(self.ics_events.iter())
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

/// Checks if a line is a DeskDo metadata header line (`[Q1]`..`[Q4]`, `[P1]`/`[P3]`, `[★]`, `[REC:...]`, `[EST:...]`, and/or `⏰ HH:MM`).
fn is_metadata_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.starts_with("[Q1]")
        || trimmed.starts_with("[Q2]")
        || trimmed.starts_with("[Q3]")
        || trimmed.starts_with("[Q4]")
        || trimmed.starts_with("[P1]")
        || trimmed.starts_with("[P2]")
        || trimmed.starts_with("[P3]")
        || trimmed.starts_with("[★]")
        || trimmed.starts_with("[PIN]")
        || trimmed.starts_with("[REC:")
        || trimmed.starts_with("[EST:")
        || trimmed.starts_with("⏰ ")
        || trimmed.starts_with("[DeskDo Time:")
}

/// Removes DeskDo's synced metadata header (`[Q1]`–`[Q4]`, `[P1]`–`[P3]`, `[★]`, `[REC:...]`, `[EST:...]`, `⏰ HH:MM`) so the UI displays clean user notes.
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

/// Embeds Eisenhower quadrant (`[Q1]`..`[Q4]`), optional reminder time (`⏰ HH:MM`),
/// and optional recurrence (`[REC:...]`) into Google Tasks `notes`.
pub fn merge_metadata_into_notes(
    notes: Option<String>,
    reminder_time: Option<NaiveTime>,
    quadrant: Option<TaskQuadrant>,
) -> Option<String> {
    merge_metadata_into_notes_full(
        notes,
        reminder_time,
        quadrant,
        TaskRecurrence::None,
        TaskPriority::Medium,
    )
}

pub fn merge_metadata_into_notes_with_recurrence(
    notes: Option<String>,
    reminder_time: Option<NaiveTime>,
    quadrant: Option<TaskQuadrant>,
    recurrence: TaskRecurrence,
) -> Option<String> {
    merge_metadata_into_notes_full(notes, reminder_time, quadrant, recurrence, TaskPriority::Medium)
}

pub fn merge_metadata_into_notes_full(
    notes: Option<String>,
    reminder_time: Option<NaiveTime>,
    quadrant: Option<TaskQuadrant>,
    recurrence: TaskRecurrence,
    priority: TaskPriority,
) -> Option<String> {
    let was_pinned = extract_pinned_from_notes(notes.as_deref());
    let was_est = extract_estimate_from_notes(notes.as_deref());
    merge_metadata_into_notes_all(
        notes,
        reminder_time,
        quadrant,
        recurrence,
        priority,
        was_pinned,
        was_est,
    )
}

pub fn merge_metadata_into_notes_with_pin(
    notes: Option<String>,
    reminder_time: Option<NaiveTime>,
    quadrant: Option<TaskQuadrant>,
    recurrence: TaskRecurrence,
    priority: TaskPriority,
    pinned: bool,
) -> Option<String> {
    let was_est = extract_estimate_from_notes(notes.as_deref());
    merge_metadata_into_notes_all(
        notes,
        reminder_time,
        quadrant,
        recurrence,
        priority,
        pinned,
        was_est,
    )
}

pub fn merge_metadata_into_notes_all(
    notes: Option<String>,
    reminder_time: Option<NaiveTime>,
    quadrant: Option<TaskQuadrant>,
    recurrence: TaskRecurrence,
    priority: TaskPriority,
    pinned: bool,
    estimate_minutes: Option<u32>,
) -> Option<String> {
    let clean_body = strip_metadata_from_notes(notes.as_deref());
    let mut header_parts = Vec::new();
    if let Some(q) = quadrant {
        header_parts.push(q.tag().to_string());
    }
    match priority {
        TaskPriority::High => header_parts.push("[P1]".to_string()),
        TaskPriority::Medium => {}
        TaskPriority::Low => header_parts.push("[P3]".to_string()),
    }
    if pinned {
        header_parts.push("[★]".to_string());
    }
    if let Some(t) = reminder_time {
        header_parts.push(format!("⏰ {}", t.format("%H:%M")));
    }
    if let Some(rtag) = recurrence.tag() {
        header_parts.push(rtag.to_string());
    }
    if let Some(est) = estimate_minutes.filter(|&m| m > 0) {
        header_parts.push(format!("[EST:{est}m]"));
    }

    match (header_parts.is_empty(), clean_body) {
        (true, None) => None,
        (true, Some(b)) => Some(b),
        (false, None) => Some(header_parts.join(" ")),
        (false, Some(b)) => Some(format!("{}\n{}", header_parts.join(" "), b)),
    }
}

pub fn extract_estimate_from_notes(notes: Option<&str>) -> Option<u32> {
    let notes = notes?;
    for line in notes.lines() {
        for tok in line.split_whitespace() {
            if let Some(inner) = tok.strip_prefix("[EST:").and_then(|s| s.strip_suffix(']')) {
                let digits = inner.trim_end_matches('m').trim_end_matches('M');
                if let Ok(mins) = digits.parse::<u32>() {
                    if mins > 0 && mins <= 1440 {
                        return Some(mins);
                    }
                }
            }
        }
    }
    None
}

pub fn extract_pinned_from_notes(notes: Option<&str>) -> bool {
    let Some(notes) = notes else {
        return false;
    };
    for line in notes.lines() {
        for tok in line.split_whitespace() {
            if tok == "[★]" || tok == "[PIN]" {
                return true;
            }
        }
    }
    false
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

pub fn extract_priority_from_notes(notes: Option<&str>) -> Option<TaskPriority> {
    let notes = notes?;
    for line in notes.lines() {
        for tok in line.split_whitespace() {
            match tok {
                "[P1]" => return Some(TaskPriority::High),
                "[P2]" => return Some(TaskPriority::Medium),
                "[P3]" => return Some(TaskPriority::Low),
                _ => {}
            }
        }
    }
    None
}

pub fn extract_recurrence_from_notes(notes: Option<&str>) -> Option<TaskRecurrence> {
    let notes = notes?;
    for line in notes.lines() {
        for tok in line.split_whitespace() {
            if let Some(r) = TaskRecurrence::from_tag(tok) {
                return Some(r);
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

    #[test]
    fn move_task_to_list_and_sort_modes() {
        let mut cache = sample_data::build_demo_data();
        cache.is_demo_data = false;
        let target_list = cache.task_lists.last().unwrap().id.clone();
        let first_task_id = cache.tasks[0].id.clone();
        assert!(cache.move_task_to_list(&first_task_id, target_list.clone(), true));
        assert_eq!(cache.tasks[0].list_id, target_list);
        assert_eq!(cache.pending_ops.len(), 2);

        let by_priority =
            cache.sorted_tasks_by(crate::model::TaskSortMode::Priority, |t| !t.is_completed());
        assert!(by_priority.len() >= 2);
        assert!(by_priority[0].priority <= by_priority[1].priority);

        let by_quad =
            cache.sorted_tasks_by(crate::model::TaskSortMode::Quadrant, |t| !t.is_completed());
        assert!(by_quad.len() >= 2);
        assert!(by_quad[0].quadrant <= by_quad[1].quadrant);
    }
}
