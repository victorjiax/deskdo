use crate::model::{
    CachedData, CalendarEvent, CalendarInfo, HabitItem, TaskItem, TaskList, TaskPriority,
    TaskQuadrant, TaskRecurrence, TaskStatus,
};
use chrono::{Duration, Local, NaiveTime, Utc};
use std::collections::HashMap;

pub fn build_demo_data() -> CachedData {
    let today = Local::now().date_naive();
    let tomorrow = today + Duration::days(1);
    let yesterday = today - Duration::days(1);
    let in_two_days = today + Duration::days(2);
    let in_four_days = today + Duration::days(4);
    let now = Utc::now();

    let task_lists = vec![
        TaskList {
            id: "demo-list-work".to_string(),
            title: "工作 / Work".to_string(),
            updated: Some(now),
            is_local_only: true,
        },
        TaskList {
            id: "demo-list-personal".to_string(),
            title: "个人 / Personal".to_string(),
            updated: Some(now),
            is_local_only: true,
        },
        TaskList {
            id: "demo-list-learning".to_string(),
            title: "学习 / Learning".to_string(),
            updated: Some(now),
            is_local_only: true,
        },
    ];

    let tasks = vec![
        TaskItem {
            id: "demo-task-1".to_string(),
            list_id: "demo-list-work".to_string(),
            title: "发送 Q1 架构方案给 Alex #工作".to_string(),
            notes: Some("[Q1] [P1] [★] ⏰ 15:00 [EST:50m]\n补充纯 Rust 桌面插件与 OAuth PKCE 说明".to_string()),
            due_date: Some(today),
            reminder_time: NaiveTime::from_hms_opt(15, 0, 0),
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: now,
            parent_id: None,
            position: Some("00001".to_string()),
            priority: TaskPriority::High,
            quadrant: TaskQuadrant::Q1UrgentImportant,
            recurrence: TaskRecurrence::None,
            pinned: true,
            estimate_minutes: Some(50),
            focused_minutes: 25,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        },
        TaskItem {
            id: "demo-task-2".to_string(),
            list_id: "demo-list-work".to_string(),
            title: "Review Windows desktop pinning PR #dev".to_string(),
            notes: Some("[Q1] ⏰ 17:30 [EST:30m]\nAssigned in Google Docs".to_string()),
            due_date: Some(today),
            reminder_time: NaiveTime::from_hms_opt(17, 30, 0),
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: now,
            parent_id: None,
            position: Some("00002".to_string()),
            priority: TaskPriority::High,
            quadrant: TaskQuadrant::Q1UrgentImportant,
            recurrence: TaskRecurrence::None,
            pinned: false,
            estimate_minutes: Some(30),
            focused_minutes: 0,
            assignment_source: Some("Google Docs".to_string()),
            deleted: false,
            is_local_only: true,
        },
        TaskItem {
            id: "demo-task-3".to_string(),
            list_id: "demo-list-learning".to_string(),
            title: "阅读 Rust 异步与 Win32 API 章节 #学习".to_string(),
            notes: Some("[Q2] [EST:45m]\n重点看 WorkerW 与 DwmSetWindowAttribute".to_string()),
            due_date: Some(today),
            reminder_time: None,
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: now,
            parent_id: None,
            position: Some("00003".to_string()),
            priority: TaskPriority::Medium,
            quadrant: TaskQuadrant::Q2NotUrgentImportant,
            recurrence: TaskRecurrence::None,
            pinned: false,
            estimate_minutes: Some(45),
            focused_minutes: 25,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        },
        TaskItem {
            id: "demo-task-4".to_string(),
            list_id: "demo-list-personal".to_string(),
            title: "买咖啡豆和鲜花 #生活".to_string(),
            notes: Some("[Q4] ⏰ 18:00".to_string()),
            due_date: Some(tomorrow),
            reminder_time: NaiveTime::from_hms_opt(18, 0, 0),
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: now,
            parent_id: None,
            position: Some("00004".to_string()),
            priority: TaskPriority::Low,
            quadrant: TaskQuadrant::Q4Neither,
            recurrence: TaskRecurrence::None,
            pinned: false,
            estimate_minutes: None,
            focused_minutes: 0,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        },
        TaskItem {
            id: "demo-task-5".to_string(),
            list_id: "demo-list-work".to_string(),
            title: "回复行政报销确认邮件 #工作".to_string(),
            notes: Some("[Q3] [EST:15m]\n快速处理即可".to_string()),
            due_date: Some(today),
            reminder_time: None,
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: now,
            parent_id: None,
            position: Some("00005".to_string()),
            priority: TaskPriority::Medium,
            quadrant: TaskQuadrant::Q3UrgentNotImportant,
            recurrence: TaskRecurrence::None,
            pinned: false,
            estimate_minutes: Some(15),
            focused_minutes: 0,
            assignment_source: Some("Google Chat".to_string()),
            deleted: false,
            is_local_only: true,
        },
        TaskItem {
            id: "demo-task-6".to_string(),
            list_id: "demo-list-personal".to_string(),
            title: "规划 Q1 健身与读书目标 #生活".to_string(),
            notes: Some("[Q2]".to_string()),
            due_date: Some(in_two_days),
            reminder_time: None,
            status: TaskStatus::NeedsAction,
            completed_at: None,
            updated_at: now,
            parent_id: None,
            position: Some("00006".to_string()),
            priority: TaskPriority::Medium,
            quadrant: TaskQuadrant::Q2NotUrgentImportant,
            recurrence: TaskRecurrence::None,
            pinned: false,
            estimate_minutes: Some(30),
            focused_minutes: 0,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        },
        TaskItem {
            id: "demo-task-7".to_string(),
            list_id: "demo-list-work".to_string(),
            title: "完成项目脚手架初始化".to_string(),
            notes: Some("[Q2]\n已完成，可在归档中恢复".to_string()),
            due_date: Some(yesterday),
            reminder_time: None,
            status: TaskStatus::Completed,
            completed_at: Some(now - Duration::hours(4)),
            updated_at: now,
            parent_id: None,
            position: Some("00007".to_string()),
            priority: TaskPriority::Low,
            quadrant: TaskQuadrant::Q2NotUrgentImportant,
            recurrence: TaskRecurrence::None,
            pinned: false,
            estimate_minutes: Some(25),
            focused_minutes: 25,
            assignment_source: None,
            deleted: false,
            is_local_only: true,
        },
    ];

    let calendars = vec![
        CalendarInfo {
            id: "demo-cal-primary".to_string(),
            summary: "主日历 / Primary".to_string(),
            color_hex: "#10B981".to_string(),
            primary: true,
            access_role: "owner".to_string(),
        },
        CalendarInfo {
            id: "demo-cal-work".to_string(),
            summary: "团队会议 / Team".to_string(),
            color_hex: "#3B82F6".to_string(),
            primary: false,
            access_role: "writer".to_string(),
        },
        CalendarInfo {
            id: "demo-cal-life".to_string(),
            summary: "个人生活 / Life".to_string(),
            color_hex: "#F59E0B".to_string(),
            primary: false,
            access_role: "owner".to_string(),
        },
    ];

    let events = vec![
        CalendarEvent {
            id: "demo-ev-1".to_string(),
            calendar_id: "demo-cal-work".to_string(),
            summary: "每日站会 / Daily Standup".to_string(),
            description: Some("同步本周进度与阻塞项".to_string()),
            location: Some("Google Meet".to_string()),
            html_link: None,
            color_hex: "#3B82F6".to_string(),
            all_day: false,
            start_date: today,
            end_date: today,
            start_time: NaiveTime::from_hms_opt(10, 0, 0),
            end_time: NaiveTime::from_hms_opt(10, 30, 0),
            start_rfc3339: None,
            end_rfc3339: None,
        },
        CalendarEvent {
            id: "demo-ev-2".to_string(),
            calendar_id: "demo-cal-primary".to_string(),
            summary: "深度专注时间 / Deep Work: Rust UI".to_string(),
            description: Some("桌面插件与四象限同步调试".to_string()),
            location: None,
            html_link: None,
            color_hex: "#10B981".to_string(),
            all_day: false,
            start_date: today,
            end_date: today,
            start_time: NaiveTime::from_hms_opt(14, 0, 0),
            end_time: NaiveTime::from_hms_opt(16, 0, 0),
            start_rfc3339: None,
            end_rfc3339: None,
        },
        CalendarEvent {
            id: "demo-ev-3".to_string(),
            calendar_id: "demo-cal-life".to_string(),
            summary: "晚间跑步 / Evening Run".to_string(),
            description: None,
            location: Some("Riverside Park".to_string()),
            html_link: None,
            color_hex: "#F59E0B".to_string(),
            all_day: false,
            start_date: today,
            end_date: today,
            start_time: NaiveTime::from_hms_opt(19, 0, 0),
            end_time: NaiveTime::from_hms_opt(20, 0, 0),
            start_rfc3339: None,
            end_rfc3339: None,
        },
        CalendarEvent {
            id: "demo-ev-4".to_string(),
            calendar_id: "demo-cal-work".to_string(),
            summary: "产品评审 / Design Review".to_string(),
            description: Some("讨论日历与四象限桌面插件交互".to_string()),
            location: Some("Room 4B".to_string()),
            html_link: None,
            color_hex: "#3B82F6".to_string(),
            all_day: false,
            start_date: tomorrow,
            end_date: tomorrow,
            start_time: NaiveTime::from_hms_opt(11, 0, 0),
            end_time: NaiveTime::from_hms_opt(12, 0, 0),
            start_rfc3339: None,
            end_rfc3339: None,
        },
        CalendarEvent {
            id: "demo-ev-5".to_string(),
            calendar_id: "demo-cal-primary".to_string(),
            summary: "版本发布日 / Release v0.1".to_string(),
            description: Some("打包 Windows x64 单文件 exe".to_string()),
            location: None,
            html_link: None,
            color_hex: "#10B981".to_string(),
            all_day: true,
            start_date: in_two_days,
            end_date: in_two_days,
            start_time: None,
            end_time: None,
            start_rfc3339: None,
            end_rfc3339: None,
        },
        CalendarEvent {
            id: "demo-ev-6".to_string(),
            calendar_id: "demo-cal-life".to_string(),
            summary: "周末徒步 / Weekend Hike".to_string(),
            description: None,
            location: None,
            html_link: None,
            color_hex: "#F59E0B".to_string(),
            all_day: true,
            start_date: in_four_days,
            end_date: in_four_days,
            start_time: None,
            end_time: None,
            start_rfc3339: None,
            end_rfc3339: None,
        },
    ];

    let mut local_priorities = HashMap::new();
    let mut local_quadrants = HashMap::new();
    let mut local_reminder_times = HashMap::new();
    let mut local_pinned_ids = std::collections::HashSet::new();
    let mut local_estimates = HashMap::new();
    let mut local_focused_minutes = HashMap::new();
    for t in &tasks {
        local_priorities.insert(t.id.clone(), t.priority);
        local_quadrants.insert(t.id.clone(), t.quadrant);
        if let Some(rt) = t.reminder_time {
            local_reminder_times.insert(t.id.clone(), rt);
        }
        if t.pinned {
            local_pinned_ids.insert(t.id.clone());
        }
        if let Some(est) = t.estimate_minutes {
            local_estimates.insert(t.id.clone(), est);
        }
        if t.focused_minutes > 0 {
            local_focused_minutes.insert(t.id.clone(), t.focused_minutes);
        }
    }

    let d_ago = |offset: i64| today - Duration::days(offset);
    let habits = vec![
        HabitItem {
            id: "demo-habit-1".to_string(),
            name: "每日深读 20 分钟".to_string(),
            color_hex: "#10B981".to_string(),
            completed_dates: vec![d_ago(5), d_ago(4), d_ago(3), d_ago(2), d_ago(1), d_ago(0)],
        },
        HabitItem {
            id: "demo-habit-2".to_string(),
            name: "喝水 8 杯 & 护眼远眺".to_string(),
            color_hex: "#3B82F6".to_string(),
            completed_dates: vec![d_ago(4), d_ago(2), d_ago(1)],
        },
        HabitItem {
            id: "demo-habit-3".to_string(),
            name: "晚间复盘 & 规划明日".to_string(),
            color_hex: "#8B5CF6".to_string(),
            completed_dates: vec![d_ago(6), d_ago(3), d_ago(2), d_ago(1)],
        },
    ];

    CachedData {
        task_lists,
        tasks,
        calendars,
        events,
        ics_events: Vec::new(),
        deleted_event_ids: HashMap::new(),
        caldav_meta: HashMap::new(),
        caldav_dirty_ids: std::collections::HashSet::new(),
        caldav_pending_deletes: HashMap::new(),
        pomodoro_history: Vec::new(),
        habits,
        local_priorities,
        local_quadrants,
        local_reminder_times,
        local_recurrences: HashMap::new(),
        local_pinned_ids,
        local_estimates,
        local_focused_minutes,
        pending_ops: Vec::new(),
        last_sync_utc: None,
        account_email: None,
        weather: None,
        is_demo_data: true,
    }
}
