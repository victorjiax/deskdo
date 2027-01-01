pub mod ics;
pub mod sample_data;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Lightweight task recurrence synced via compact `[REC:daily|weekdays|weekly|monthly]` metadata tags in notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum TaskRecurrence {
    #[default]
    None,
    Daily,
    Weekdays,
    Weekly,
    Monthly,
}

impl TaskRecurrence {
    pub const ALL: &'static [TaskRecurrence] = &[
        TaskRecurrence::None,
        TaskRecurrence::Daily,
        TaskRecurrence::Weekdays,
        TaskRecurrence::Weekly,
        TaskRecurrence::Monthly,
    ];

    pub fn tag(self) -> Option<&'static str> {
        match self {
            TaskRecurrence::None => None,
            TaskRecurrence::Daily => Some("[REC:daily]"),
            TaskRecurrence::Weekdays => Some("[REC:weekdays]"),
            TaskRecurrence::Weekly => Some("[REC:weekly]"),
            TaskRecurrence::Monthly => Some("[REC:monthly]"),
        }
    }

    pub fn from_tag(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "[rec:daily]" | "daily" => Some(TaskRecurrence::Daily),
            "[rec:weekdays]" | "weekdays" => Some(TaskRecurrence::Weekdays),
            "[rec:weekly]" | "weekly" => Some(TaskRecurrence::Weekly),
            "[rec:monthly]" | "monthly" => Some(TaskRecurrence::Monthly),
            _ => None,
        }
    }

    pub fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (TaskRecurrence::None, true) => "不重复",
            (TaskRecurrence::None, false) => "No repeat",
            (TaskRecurrence::Daily, true) => "每天",
            (TaskRecurrence::Daily, false) => "Daily",
            (TaskRecurrence::Weekdays, true) => "工作日",
            (TaskRecurrence::Weekdays, false) => "Weekdays",
            (TaskRecurrence::Weekly, true) => "每周",
            (TaskRecurrence::Weekly, false) => "Weekly",
            (TaskRecurrence::Monthly, true) => "每月",
            (TaskRecurrence::Monthly, false) => "Monthly",
        }
    }

    pub fn next_date(self, from: NaiveDate) -> Option<NaiveDate> {
        match self {
            TaskRecurrence::None => None,
            TaskRecurrence::Daily => Some(from + Duration::days(1)),
            TaskRecurrence::Weekdays => {
                let mut d = from + Duration::days(1);
                while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
                    d += Duration::days(1);
                }
                Some(d)
            }
            TaskRecurrence::Weekly => Some(from + Duration::days(7)),
            TaskRecurrence::Monthly => {
                let (ny, nm) = if from.month() == 12 {
                    (from.year() + 1, 1)
                } else {
                    (from.year(), from.month() + 1)
                };
                // Clamp day to last valid day of target month (e.g. Jan 31 -> Feb 28/29)
                let mut day = from.day();
                while day >= 28 {
                    if let Some(d) = NaiveDate::from_ymd_opt(ny, nm, day) {
                        return Some(d);
                    }
                    day -= 1;
                }
                NaiveDate::from_ymd_opt(ny, nm, day)
            }
        }
    }
}

/// Priority stored locally for DeskDo's priority board & smart sorting.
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

/// Eisenhower Matrix quadrant synced to Google Tasks via compact `[Q1]`..`[Q4]` tags in `notes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub enum TaskQuadrant {
    /// Important & Urgent — Do First
    Q1UrgentImportant,
    /// Important & Not Urgent — Schedule
    #[default]
    Q2NotUrgentImportant,
    /// Urgent & Not Important — Delegate / Quick Win
    Q3UrgentNotImportant,
    /// Neither — Later / Eliminate
    Q4Neither,
}

impl TaskQuadrant {
    pub const ALL: &'static [TaskQuadrant] = &[
        TaskQuadrant::Q1UrgentImportant,
        TaskQuadrant::Q2NotUrgentImportant,
        TaskQuadrant::Q3UrgentNotImportant,
        TaskQuadrant::Q4Neither,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            TaskQuadrant::Q1UrgentImportant => "[Q1]",
            TaskQuadrant::Q2NotUrgentImportant => "[Q2]",
            TaskQuadrant::Q3UrgentNotImportant => "[Q3]",
            TaskQuadrant::Q4Neither => "[Q4]",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            TaskQuadrant::Q1UrgentImportant => "Q1",
            TaskQuadrant::Q2NotUrgentImportant => "Q2",
            TaskQuadrant::Q3UrgentNotImportant => "Q3",
            TaskQuadrant::Q4Neither => "Q4",
        }
    }

    pub fn from_tag(s: &str) -> Option<Self> {
        let up = s.trim().to_ascii_uppercase();
        match up.as_str() {
            "[Q1]" | "Q1" => Some(TaskQuadrant::Q1UrgentImportant),
            "[Q2]" | "Q2" => Some(TaskQuadrant::Q2NotUrgentImportant),
            "[Q3]" | "Q3" => Some(TaskQuadrant::Q3UrgentNotImportant),
            "[Q4]" | "Q4" => Some(TaskQuadrant::Q4Neither),
            _ => None,
        }
    }

    pub fn infer(priority: TaskPriority, due_date: Option<NaiveDate>, today: NaiveDate) -> Self {
        let urgent = due_date.is_some_and(|d| d <= today);
        match (priority, urgent) {
            (TaskPriority::High, true) => TaskQuadrant::Q1UrgentImportant,
            (TaskPriority::High, false) => TaskQuadrant::Q2NotUrgentImportant,
            (TaskPriority::Medium, true) => TaskQuadrant::Q1UrgentImportant,
            (TaskPriority::Medium, false) => TaskQuadrant::Q2NotUrgentImportant,
            (TaskPriority::Low, true) => TaskQuadrant::Q3UrgentNotImportant,
            (TaskPriority::Low, false) => TaskQuadrant::Q4Neither,
        }
    }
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
    pub due_date: Option<NaiveDate>,
    pub reminder_time: Option<NaiveTime>,
    pub status: TaskStatus,
    pub completed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub parent_id: Option<String>,
    pub position: Option<String>,
    pub priority: TaskPriority,
    #[serde(default)]
    pub quadrant: TaskQuadrant,
    #[serde(default)]
    pub recurrence: TaskRecurrence,
    #[serde(default)]
    pub pinned: bool,
    /// Optional time estimate in minutes (synced via `[EST:30m]` in Google Tasks notes).
    #[serde(default)]
    pub estimate_minutes: Option<u32>,
    /// Cumulative actual Pomodoro focus minutes logged on this task.
    #[serde(default)]
    pub focused_minutes: u32,
    pub assignment_source: Option<String>,
    pub deleted: bool,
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

    /// Extracts deduplicated `#tags` from task title (and user notes body) for instant tag filtering.
    pub fn extract_tags(&self) -> Vec<String> {
        let mut tags = Vec::new();
        let mut push_from = |text: &str| {
            for tok in text.split_whitespace() {
                if let Some(rest) = tok.strip_prefix('#') {
                    let clean: String = rest
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                        .collect();
                    if !clean.is_empty() {
                        let tag = format!("#{clean}");
                        if !tags.iter().any(|t: &String| t.eq_ignore_ascii_case(&tag)) {
                            tags.push(tag);
                        }
                    }
                }
            }
        };
        push_from(&self.title);
        if let Some(notes) = crate::storage::strip_metadata_from_notes(self.notes.as_deref()) {
            push_from(&notes);
        }
        tags
    }
}

/// Ultra-lightweight embedded daily habit tracker item (< 1 KB persisted locally in `cache.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HabitItem {
    pub id: String,
    pub name: String,
    pub color_hex: String,
    pub completed_dates: Vec<NaiveDate>,
}

impl Default for HabitItem {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            color_hex: "#10B981".to_string(),
            completed_dates: Vec::new(),
        }
    }
}

impl HabitItem {
    pub fn is_done_on(&self, date: NaiveDate) -> bool {
        self.completed_dates.contains(&date)
    }

    pub fn toggle_date(&mut self, date: NaiveDate) -> bool {
        if let Some(pos) = self.completed_dates.iter().position(|d| *d == date) {
            self.completed_dates.remove(pos);
            false
        } else {
            self.completed_dates.push(date);
            self.completed_dates.sort();
            self.completed_dates.dedup();
            // Cap history to last 365 entries so cache stays tiny forever
            if self.completed_dates.len() > 365 {
                let drop = self.completed_dates.len() - 365;
                self.completed_dates.drain(0..drop);
            }
            true
        }
    }

    pub fn streak(&self, today: NaiveDate) -> u32 {
        let mut cursor = if self.is_done_on(today) {
            today
        } else {
            today - chrono::Duration::days(1)
        };
        let mut count = 0u32;
        while self.is_done_on(cursor) {
            count += 1;
            cursor -= chrono::Duration::days(1);
        }
        count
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: String,
    pub calendar_id: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub html_link: Option<String>,
    pub color_hex: String,
    pub all_day: bool,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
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

    /// Returns a compact multi-day span badge (e.g. `12/31–01/02 · 第2/3天`) when the event
    /// spans more than one calendar day, or `None` for single-day events.
    pub fn day_span_label(&self, current_day: NaiveDate, is_zh: bool) -> Option<String> {
        if self.end_date <= self.start_date {
            return None;
        }
        let total = (self.end_date - self.start_date).num_days() + 1;
        let idx = (current_day - self.start_date)
            .num_days()
            .clamp(0, total - 1)
            + 1;
        if is_zh {
            Some(format!(
                "{}–{} · 第{}/{}天",
                self.start_date.format("%m/%d"),
                self.end_date.format("%m/%d"),
                idx,
                total
            ))
        } else {
            Some(format!(
                "{}–{} · Day {}/{}",
                self.start_date.format("%m/%d"),
                self.end_date.format("%m/%d"),
                idx,
                total
            ))
        }
    }

    /// Adds `add_mins` to a single-day event start time without wrapping past midnight (`23:59` ceiling).
    pub fn clamp_single_day_end_time(start: NaiveTime, add_mins: i64) -> NaiveTime {
        use chrono::Timelike;
        let start_mins = i64::from(start.hour()) * 60 + i64::from(start.minute());
        let end_mins = (start_mins + add_mins.max(1)).min(23 * 60 + 59);
        NaiveTime::from_hms_opt((end_mins / 60) as u32, (end_mins % 60) as u32, 0).unwrap_or(start)
    }

    /// Extracts a direct video-meeting join URL (Google Meet, Teams, Zoom, Feishu, Tencent Meeting, DingTalk)
    /// from `html_link`, `location`, or `description` if present.
    pub fn meeting_url(&self) -> Option<String> {
        let is_meeting = |u: &str| {
            let low = u.to_ascii_lowercase();
            low.contains("meet.google.com/")
                || low.contains("teams.microsoft.com/")
                || low.contains("teams.live.com/")
                || low.contains("zoom.us/")
                || low.contains("meeting.tencent.com/")
                || low.contains("vc.feishu.cn/")
                || low.contains("meetings.feishu.cn/")
                || low.contains("dingtalk.com/")
                || low.contains("webex.com/")
        };
        if let Some(link) = &self.html_link {
            if is_meeting(link) {
                return Some(link.clone());
            }
        }
        for field in [self.location.as_deref(), self.description.as_deref()]
            .into_iter()
            .flatten()
        {
            for tok in field.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '(' | ')')) {
                if (tok.starts_with("https://") || tok.starts_with("http://")) && is_meeting(tok) {
                    return Some(tok.trim_end_matches(['.', ',', ';']).to_string());
                }
            }
        }
        None
    }

    /// Returns `Some((badge_text, is_ongoing))` when a timed event on `now_date` is currently
    /// in progress or starts within the next 120 minutes.
    pub fn countdown_badge(
        &self,
        now_date: NaiveDate,
        now_time: NaiveTime,
        is_zh: bool,
    ) -> Option<(String, bool)> {
        if self.all_day || !self.occurs_on(now_date) {
            return None;
        }
        let start = self.start_time?;
        let start_secs = start.signed_duration_since(now_time).num_seconds();
        if start_secs <= 0 {
            let end = self.end_time.unwrap_or_else(|| {
                start + chrono::Duration::minutes(30)
            });
            if now_time < end {
                return Some((
                    if is_zh { "进行中" } else { "Now" }.to_string(),
                    true,
                ));
            }
            return None;
        }
        let mins = (start_secs + 59) / 60;
        if mins > 120 {
            return None;
        }
        let txt = if mins < 60 {
            if is_zh {
                format!("{mins}分钟后")
            } else {
                format!("in {mins}m")
            }
        } else {
            let h = mins / 60;
            let m = mins % 60;
            if m == 0 {
                if is_zh {
                    format!("{h}小时后")
                } else {
                    format!("in {h}h")
                }
            } else if is_zh {
                format!("{h}h{m}m后")
            } else {
                format!("in {h}h{m}m")
            }
        };
        Some((txt, false))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PendingOp {
    CreateList {
        local_id: String,
        title: String,
    },
    RenameList {
        list_id: String,
        title: String,
    },
    DeleteList {
        list_id: String,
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
        #[serde(default)]
        end_date: Option<NaiveDate>,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
    },
    UpdateCalendarEvent {
        event_id: String,
        calendar_id: String,
        summary: String,
        description: Option<String>,
        start_date: NaiveDate,
        #[serde(default)]
        end_date: Option<NaiveDate>,
        start_time: Option<NaiveTime>,
        end_time: Option<NaiveTime>,
        all_day: bool,
    },
    DeleteCalendarEvent {
        calendar_id: String,
        event_id: String,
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

/// Completed Pomodoro focus record persisted in local cache so users can review
/// focus sessions and which tasks were worked on or completed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PomodoroRecord {
    pub id: String,
    pub task_id: Option<String>,
    pub task_title: String,
    pub list_title: Option<String>,
    pub duration_minutes: u64,
    pub completed_task: bool,
    pub finished_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CachedData {
    pub task_lists: Vec<TaskList>,
    pub tasks: Vec<TaskItem>,
    pub calendars: Vec<CalendarInfo>,
    pub events: Vec<CalendarEvent>,
    pub ics_events: Vec<CalendarEvent>,
    #[serde(default)]
    pub deleted_event_ids: HashMap<String, DateTime<Utc>>,
    /// Remote CalDAV `(href, etag)` keyed by `event.id` for true bidirectional `PUT`/`DELETE`.
    #[serde(default)]
    pub caldav_meta: HashMap<String, (String, Option<String>)>,
    /// Dirty CalDAV event IDs created or edited locally awaiting incremental `PUT`.
    #[serde(default)]
    pub caldav_dirty_ids: std::collections::HashSet<String>,
    /// Pending remote CalDAV deletions (`event.id -> href`), cleared immediately once deleted remotely.
    #[serde(default)]
    pub caldav_pending_deletes: HashMap<String, String>,
    pub pomodoro_history: Vec<PomodoroRecord>,
    pub habits: Vec<HabitItem>,
    pub local_priorities: HashMap<String, TaskPriority>,
    pub local_quadrants: HashMap<String, TaskQuadrant>,
    pub local_reminder_times: HashMap<String, NaiveTime>,
    pub local_recurrences: HashMap<String, TaskRecurrence>,
    pub local_pinned_ids: std::collections::HashSet<String>,
    pub local_estimates: HashMap<String, u32>,
    pub local_focused_minutes: HashMap<String, u32>,
    pub pending_ops: Vec<PendingOpRecord>,
    pub last_sync_utc: Option<DateTime<Utc>>,
    pub account_email: Option<String>,
    pub weather: Option<crate::weather::WeatherSnapshot>,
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
    Matrix,
    Board,
    Calendar,
    Focus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TaskSortMode {
    #[default]
    Smart,
    DueDate,
    Priority,
    Quadrant,
}

impl TaskSortMode {
    pub const ALL: &'static [TaskSortMode] = &[
        TaskSortMode::Smart,
        TaskSortMode::DueDate,
        TaskSortMode::Priority,
        TaskSortMode::Quadrant,
    ];

    pub fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (TaskSortMode::Smart, true) => "智能排序",
            (TaskSortMode::Smart, false) => "Smart",
            (TaskSortMode::DueDate, true) => "截止日期",
            (TaskSortMode::DueDate, false) => "Due Date",
            (TaskSortMode::Priority, true) => "优先级",
            (TaskSortMode::Priority, false) => "Priority",
            (TaskSortMode::Quadrant, true) => "四象限",
            (TaskSortMode::Quadrant, false) => "Quadrant",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarLayoutMode {
    #[default]
    Month,
    Week,
    Day,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoKind {
    StatusChange {
        previous: TaskStatus,
        spawned_task_id: Option<String>,
    },
    TaskDeleted,
    EventDeleted {
        event: Box<CalendarEvent>,
        caldav_meta: Option<(String, Option<String>)>,
        was_caldav_dirty: bool,
    },
}

#[derive(Debug, Clone)]
pub struct PendingUndo {
    pub task_id: String,
    pub task_title: String,
    pub kind: UndoKind,
    pub expires_at: DateTime<Utc>,
}

/// Built-in zero-overhead Pomodoro focus timer.
#[derive(Debug, Clone)]
pub struct PomodoroState {
    pub running: bool,
    pub is_break: bool,
    pub remaining_secs: u64,
    pub focus_minutes: u64,
    pub break_minutes: u64,
    pub completed_sessions: u32,
    pub task_id: Option<String>,
    pub task_title: Option<String>,
}

impl Default for PomodoroState {
    fn default() -> Self {
        Self {
            running: false,
            is_break: false,
            remaining_secs: 25 * 60,
            focus_minutes: 25,
            break_minutes: 5,
            completed_sessions: 0,
            task_id: None,
            task_title: None,
        }
    }
}

impl PomodoroState {
    pub fn toggle(&mut self) {
        self.running = !self.running;
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.remaining_secs = if self.is_break {
            self.break_minutes * 60
        } else {
            self.focus_minutes * 60
        };
    }

    pub fn is_at_full_duration(&self) -> bool {
        let target = if self.is_break {
            self.break_minutes * 60
        } else {
            self.focus_minutes * 60
        };
        self.remaining_secs == target
    }

    pub fn elapsed_focus_minutes(&self) -> u64 {
        let total = self.focus_minutes * 60;
        let spent = total.saturating_sub(self.remaining_secs);
        spent.div_ceil(60).max(1)
    }

    pub fn focus_on_task(&mut self, title: String) {
        self.focus_on_task_with_id(None, title);
    }

    pub fn focus_on_task_with_id(&mut self, task_id: Option<String>, title: String) {
        self.task_id = task_id;
        self.task_title = if title.trim().is_empty() {
            None
        } else {
            Some(title)
        };
        self.is_break = false;
        self.remaining_secs = self.focus_minutes * 60;
        self.running = true;
    }

    /// Advances by `elapsed_secs`. Returns `Some(finished_focus)` when a timer finishes.
    pub fn tick(&mut self, elapsed_secs: u64) -> Option<bool> {
        if !self.running || elapsed_secs == 0 {
            return None;
        }
        if elapsed_secs >= self.remaining_secs {
            let finished_focus = !self.is_break;
            if finished_focus {
                self.completed_sessions += 1;
            }
            self.is_break = !self.is_break;
            self.remaining_secs = if self.is_break {
                self.break_minutes * 60
            } else {
                self.focus_minutes * 60
            };
            self.running = false;
            Some(finished_focus)
        } else {
            self.remaining_secs -= elapsed_secs;
            None
        }
    }

    pub fn formatted(&self) -> String {
        format!("{:02}:{:02}", self.remaining_secs / 60, self.remaining_secs % 60)
    }
}
