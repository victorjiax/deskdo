pub mod sample_data;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Priority stored locally (Go2Do-style priority board metadata, since Google Tasks API
/// does not have a native priority field).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub enum TaskPriority {
    High,
    #[default]
    Medium,
    Low,
}

impl TaskPriority {
    pub const ALL: &'static [TaskPriority] = &[
        TaskPriority::High,
        TaskPriority::Medium,
        TaskPriority::Low,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TaskStatus {
    #[default]
    NeedsAction,
    Completed,
}

impl TaskStatus {
    pub fn as_google_str(self) -> &'static str {
        match self {
            TaskStatus::NeedsAction => "needsAction",
            TaskStatus::Completed => "completed",
        }
    }

    pub fn from_google_str(s: &str) -> Self {
        match s {
            "completed" => TaskStatus::Completed,
            _ => TaskStatus::NeedsAction,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskList {
    pub id: String,
    pub title: String,
    pub updated: Option<DateTime<Utc>>,
    pub is_local_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: String,
    pub list_id: String,
    pub title: String,
    pub notes: Option<String>,
    /// Date-only due date (matches Google Tasks API semantics).
    pub due_date: Option<NaiveDate>,
    /// Optional reminder time captured via Quick Add (persisted locally + in notes tag).
    pub reminder_time: Option<NaiveTime>,
    pub status: TaskStatus,
    pub completed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub parent_id: Option<String>,
    pub position: Option<String>,
    pub priority: TaskPriority,
    /// Origin label if assigned from Google Chat Spaces or Google Docs (DeskCal feature).
    pub assignment_source: Option<String>,
    /// Soft-delete flag so Archive/Trash can restore local/completed tasks.
    pub deleted: bool,
    /// True if created offline and not yet assigned a Google Tasks server ID.
    pub is_local_only: bool,
}

impl TaskItem {
    pub fn is_completed(&self) -> bool {
        self.status == TaskStatus::Completed
    }

    pub fn is_active(&self) -> bool {
        !self.deleted && self.status == TaskStatus::NeedsAction
    }

    pub fn is_overdue(&self, today: NaiveDate) -> bool {
        self.is_active() && self.due_date.is_some_and(|d| d < today)
    }

    pub fn is_due_on(&self, date: NaiveDate) -> bool {
        !self.deleted && self.due_date == Some(date)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarInfo {
    pub id: String,
    pub summary: String,
    pub color_hex: String,
    pub primary: bool,
    pub access_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: String,
    pub calendar_id: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub html_link: Option<String>,
    pub color_hex: String,
    pub all_day: bool,
    /// Start date in local calendar date (for fast month-grid dot lookup).
    pub start_date: NaiveDate,
    /// End date inclusive in local calendar date.
    pub end_date: NaiveDate,
    /// Optional local start time (None for all-day events).
    pub start_time: Option<NaiveTime>,
    /// Optional local end time (None for all-day events).
    pub end_time: Option<NaiveTime>,
    /// Raw RFC3339 timestamps if timed event.
    pub start_rfc3339: Option<String>,
    pub end_rfc3339: Option<String>,
}

impl CalendarEvent {
    pub fn occurs_on(&self, date: NaiveDate) -> bool {
        date >= self.start_date && date <= self.end_date
    }

    pub fn time_label(&self) -> String {
        if self.all_day {
            "All day".to_string()
        } else {
            match (self.start_time, self.end_time) {
                (Some(s), Some(e)) => format!("{} - {}", s.format("%H:%M"), e.format("%H:%M")),
                (Some(s), None) => s.format("%H:%M").to_string(),
                _ => String::new(),
            }
        }
    }
}

/// Offline mutation queued when the user edits tasks without internet or before sync completes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PendingOp {
    CreateList {
        local_id: String,
        title: String,
    },
    CreateTask {
        local_id: String,
        list_id: String,
        title: String,
        notes: Option<String>,
        due_date: Option<NaiveDate>,
        parent_id: Option<String>,
    },
    UpdateTask {
        list_id: String,
        task_id: String,
        title: String,
        notes: Option<String>,
        due_date: Option<NaiveDate>,
        status: TaskStatus,
    },
    DeleteTask {
        list_id: String,
        task_id: String,
    },
    CreateCalendarEvent {
        local_id: String,
        calendar_id: String,
        summary: String,
        description: Option<String>,
        start_date: NaiveDate,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingOpRecord {
    pub op_id: String,
    pub created_at: DateTime<Utc>,
    pub attempts: u32,
    pub last_error: Option<String>,
    pub op: PendingOp,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CachedData {
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalendarEvent>,
    /// Preserves local-only metadata (priority, reminder time) across full Google Tasks refreshes.
    pub local_priorities: HashMap<String, TaskPriority>,
    pub local_reminder_times: HashMap<String, NaiveTime>,
    pub pending_ops: Vec<PendingOpRecord>,
    pub last_sync_utc: Option<DateTime<Utc>>,
    pub account_email: Option<String>,
    pub is_demo_data: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SyncStatus {
    #[default]
    Idle,
    Authenticating,
    Syncing,
    Offline(String),
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MainTab {
    #[default]
    List,
    Board,
    Calendar,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SidebarFilter {
    #[default]
    Today,
    Tomorrow,
    Overdue,
    AllTasks,
    Archive,
    List(String),
}

/// Active undo entry (supports both Go2Do toast undo and DeskCal 3-second desktop widget undo).
#[derive(Debug, Clone)]
pub struct PendingUndo {
    pub task_id: String,
    pub task_title: String,
    pub previous_status: TaskStatus,
    pub expires_at: DateTime<Utc>,
}
