use chrono::{Duration, Local, NaiveDate, NaiveTime};
use deskdo::model::{
    sample_data, PendingOp, PomodoroState, TaskPriority, TaskQuadrant, TaskStatus,
};
use deskdo::nlp::parse_quick_add;
use deskdo::storage::{
    extract_quadrant_from_notes, extract_reminder_time_from_notes, strip_metadata_from_notes,
    LocalStore,
};
use uuid::Uuid;

#[test]
fn e2e_task_lifecycle_and_quadrant_google_sync() {
    let dir = std::env::temp_dir().join(format!("deskdo-e2e-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).unwrap();
    let mut cache = sample_data::build_demo_data();
    cache.is_demo_data = false;

    let today = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
    let list_id = cache.ensure_default_list();

    // 1. Parse Chinese NLP with !q2 and #list and add to Q2
    let parsed = parse_quick_add("明天下午三点 写周报 #工作 !q2", today);
    assert_eq!(parsed.clean_title, "写周报");
    assert_eq!(parsed.due_date, Some(today + Duration::days(1)));
    assert_eq!(parsed.time, NaiveTime::from_hms_opt(15, 0, 0));
    assert_eq!(parsed.quadrant, Some(TaskQuadrant::Q2NotUrgentImportant));

    let created = cache.add_task_in_quadrant(
        list_id.clone(),
        parsed.clean_title,
        Some("发给团队".into()),
        parsed.due_date,
        parsed.time,
        TaskPriority::Medium,
        parsed.quadrant.unwrap(),
        None,
        true,
    );
    assert_eq!(
        extract_quadrant_from_notes(created.notes.as_deref()),
        Some(TaskQuadrant::Q2NotUrgentImportant)
    );
    assert_eq!(
        extract_reminder_time_from_notes(created.notes.as_deref()),
        NaiveTime::from_hms_opt(15, 0, 0)
    );
    assert_eq!(
        strip_metadata_from_notes(created.notes.as_deref()).as_deref(),
        Some("发给团队")
    );

    // 2. Move quadrant Q2 -> Q1 and verify Google Tasks UpdateTask op carries [Q1]
    cache.set_task_quadrant(&created.id, TaskQuadrant::Q1UrgentImportant, true);
    let moved = cache.tasks.iter().find(|t| t.id == created.id).unwrap();
    assert_eq!(moved.quadrant, TaskQuadrant::Q1UrgentImportant);
    assert_eq!(
        extract_quadrant_from_notes(moved.notes.as_deref()),
        Some(TaskQuadrant::Q1UrgentImportant)
    );

    // 3. Complete -> Undo (reopen) -> Delete -> Restore
    let (_, prev) = cache
        .set_task_status(&created.id, TaskStatus::Completed, true)
        .unwrap();
    assert_eq!(prev, TaskStatus::NeedsAction);
    assert!(cache.tasks.iter().find(|t| t.id == created.id).unwrap().is_completed());

    cache.set_task_status(&created.id, prev, true);
    assert!(cache.tasks.iter().find(|t| t.id == created.id).unwrap().is_active());

    cache.delete_task(&created.id, true);
    assert!(cache.tasks.iter().find(|t| t.id == created.id).unwrap().deleted);

    cache.restore_task(&created.id, true);
    assert!(cache.tasks.iter().find(|t| t.id == created.id).unwrap().is_active());

    // 4. Verify offline sync queue recorded all mutations cleanly
    assert!(cache.pending_ops.len() >= 5);
    assert!(matches!(cache.pending_ops[0].op, PendingOp::CreateTask { .. }));

    // 5. Persist & reload from disk
    store.save_cache(&cache).unwrap();
    let reloaded = store.load_cache();
    let restored = reloaded.tasks.iter().find(|t| t.id == created.id).unwrap();
    assert_eq!(restored.quadrant, TaskQuadrant::Q1UrgentImportant);
    assert_eq!(restored.title, "写周报");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn e2e_pomodoro_and_calendar_and_markdown_summary() {
    let mut pomo = PomodoroState::default();
    assert_eq!(pomo.formatted(), "25:00");
    pomo.focus_on_task("Fix widget flicker".into());
    assert!(pomo.running);
    assert_eq!(pomo.tick(60), None);
    assert_eq!(pomo.formatted(), "24:00");
    // Complete remaining 24 minutes
    assert_eq!(pomo.tick(24 * 60), Some(true));
    assert_eq!(pomo.completed_sessions, 1);
    assert!(pomo.is_break);
    assert_eq!(pomo.formatted(), "05:00");

    let mut cache = sample_data::build_demo_data();
    let today = Local::now().date_naive();
    let ev = cache.add_calendar_event(
        "demo-cal-primary".into(),
        "上线前复盘会".into(),
        Some("检查全部测试".into()),
        today,
        NaiveTime::from_hms_opt(16, 0, 0),
        NaiveTime::from_hms_opt(17, 0, 0),
        false,
        false,
    );
    assert!(ev.occurs_on(today));
    let md = cache.export_today_markdown(today, true);
    assert!(md.contains("上线前复盘会"));
}

#[test]
fn e2e_local_mode_demo_cleanup_and_portable_data_dir() {
    let dir_a = std::env::temp_dir().join(format!("deskdo-port-a-{}", Uuid::new_v4()));
    let dir_b = std::env::temp_dir().join(format!("deskdo-port-b-{}", Uuid::new_v4()));

    // 1. CLI override resolves to specified custom directory
    assert_eq!(LocalStore::resolve_data_dir(Some(&dir_a)), dir_a);

    let mut store = LocalStore::new(dir_a.clone()).unwrap();
    let mut cache = sample_data::build_demo_data();
    assert!(cache.is_demo_data);
    assert!(cache.tasks.iter().any(|t| deskdo::storage::is_demo_id(&t.id)));

    // 2. Add a real local task while in demo mode, then clear demo data
    let today = Local::now().date_naive();
    let user_task = cache.add_task_in_quadrant(
        "demo-list-work".into(),
        "保留我的本地真实任务".into(),
        None,
        Some(today),
        None,
        TaskPriority::High,
        TaskQuadrant::Q1UrgentImportant,
        None,
        false,
    );
    cache.clear_demo_data();
    assert!(!cache.is_demo_data);
    assert!(!cache.tasks.iter().any(|t| deskdo::storage::is_demo_id(&t.id)));
    assert!(!cache.events.iter().any(|e| deskdo::storage::is_demo_id(&e.id)));
    assert!(!cache.task_lists.iter().any(|l| deskdo::storage::is_demo_id(&l.id)));
    // Real user task was preserved and remapped off the removed demo list!
    let kept = cache.tasks.iter().find(|t| t.id == user_task.id).unwrap();
    assert!(!deskdo::storage::is_demo_id(&kept.list_id));

    // 3. Create & delete a local calendar event without Google sign-in
    let cal_id = cache.calendars[0].id.clone();
    let ev = cache.add_calendar_event(
        cal_id,
        "纯本地日程".into(),
        None,
        today,
        NaiveTime::from_hms_opt(10, 0, 0),
        NaiveTime::from_hms_opt(11, 0, 0),
        false,
        false,
    );
    assert_eq!(cache.events.len(), 1);
    store.save_cache(&cache).unwrap();

    // 4. Migrate portable data directory from dir_a -> dir_b and verify persistence
    store.migrate_to(dir_b.clone(), false).unwrap();
    assert_eq!(store.data_dir(), dir_b.as_path());
    let mut reloaded = store.load_cache();
    assert!(!reloaded.is_demo_data);
    assert!(reloaded.tasks.iter().any(|t| t.id == user_task.id));
    assert!(reloaded.delete_calendar_event(&ev.id, false));
    assert!(reloaded.events.is_empty());
    // Pure local offline mode must NEVER accumulate dead PendingOps
    assert!(reloaded.pending_ops.is_empty());

    let _ = std::fs::remove_dir_all(dir_a);
    let _ = std::fs::remove_dir_all(dir_b);
}

#[test]
fn e2e_subtasks_list_crud_and_calendar_event_edit_delete() {
    let mut cache = sample_data::build_demo_data();
    cache.clear_demo_data();
    assert!(cache.pending_ops.is_empty());

    // 1. Task list CRUD (add, rename, delete, last-list guard)
    let work = cache.add_task_list("工作清单".into(), true);
    assert!(cache.rename_task_list(&work.id, "核心项目".into(), true));
    assert_eq!(
        cache
            .task_lists
            .iter()
            .find(|l| l.id == work.id)
            .unwrap()
            .title,
        "核心项目"
    );
    assert!(cache
        .pending_ops
        .iter()
        .any(|q| matches!(&q.op, PendingOp::RenameList { title, .. } if title == "核心项目")));

    // 2. Parent task + Subtasks
    let today = Local::now().date_naive();
    let parent = cache.add_task_in_quadrant(
        work.id.clone(),
        "发布 DeskDo v0.1.0".into(),
        None,
        Some(today),
        None,
        TaskPriority::High,
        TaskQuadrant::Q1UrgentImportant,
        None,
        true,
    );
    let sub1 = cache.add_task_in_quadrant(
        work.id.clone(),
        "编译 Windows x64".into(),
        None,
        None,
        None,
        TaskPriority::Medium,
        TaskQuadrant::Q1UrgentImportant,
        Some(parent.id.clone()),
        true,
    );
    let sub2 = cache.add_task_in_quadrant(
        work.id.clone(),
        "验证内存占用".into(),
        None,
        None,
        None,
        TaskPriority::Medium,
        TaskQuadrant::Q1UrgentImportant,
        Some(parent.id.clone()),
        true,
    );
    assert_eq!(cache.subtasks_of(&parent.id).len(), 2);
    cache.set_task_status(&sub1.id, TaskStatus::Completed, true);
    assert_eq!(
        cache
            .subtasks_of(&parent.id)
            .iter()
            .filter(|s| s.is_completed())
            .count(),
        1
    );
    cache.delete_task(&sub2.id, true);
    assert_eq!(cache.subtasks_of(&parent.id).len(), 1);

    // Deleting the list removes it and queues DeleteList; last remaining list cannot be deleted
    assert!(cache.delete_task_list(&work.id, true));
    assert!(cache
        .pending_ops
        .iter()
        .any(|q| matches!(&q.op, PendingOp::DeleteList { list_id } if list_id == &work.id)));
    let last_id = cache.task_lists[0].id.clone();
    assert!(!cache.delete_task_list(&last_id, true));

    // 3. Calendar event update & delete with Google sync ops
    let cal_id = cache.calendars[0].id.clone();
    let ev = cache.add_calendar_event(
        cal_id,
        "架构评审".into(),
        Some("初始议程".into()),
        today,
        NaiveTime::from_hms_opt(14, 0, 0),
        NaiveTime::from_hms_opt(15, 0, 0),
        false,
        true,
    );
    assert!(cache.update_calendar_event(
        &ev.id,
        "架构终审".into(),
        Some("已更新议程".into()),
        today + Duration::days(1),
        NaiveTime::from_hms_opt(10, 30, 0),
        NaiveTime::from_hms_opt(11, 30, 0),
        false,
        true,
    ));
    let updated = cache.events.iter().find(|e| e.id == ev.id).unwrap();
    assert_eq!(updated.summary, "架构终审");
    assert_eq!(updated.start_date, today + Duration::days(1));
    assert!(cache
        .pending_ops
        .iter()
        .any(|q| matches!(&q.op, PendingOp::UpdateCalendarEvent { summary, .. } if summary == "架构终审")));

    assert!(cache.delete_calendar_event(&ev.id, true));
    assert!(cache.events.is_empty());
    assert!(cache
        .pending_ops
        .iter()
        .any(|q| matches!(&q.op, PendingOp::DeleteCalendarEvent { event_id, .. } if event_id == &ev.id)));
}

#[test]
fn e2e_recurrence_metadata_and_auto_spawn_on_complete() {
    use deskdo::model::TaskRecurrence;
    use deskdo::storage::extract_recurrence_from_notes;

    // 1. Verify next_date rules including weekend skipping & month-end clamping
    let fri = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(); // Friday
    assert_eq!(
        TaskRecurrence::Daily.next_date(fri),
        NaiveDate::from_ymd_opt(2026, 12, 26)
    );
    assert_eq!(
        TaskRecurrence::Weekdays.next_date(fri),
        NaiveDate::from_ymd_opt(2026, 12, 28) // skips Sat/Sun -> Monday
    );
    assert_eq!(
        TaskRecurrence::Weekly.next_date(fri),
        NaiveDate::from_ymd_opt(2027, 1, 1)
    );
    let jan31 = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
    assert_eq!(
        TaskRecurrence::Monthly.next_date(jan31),
        NaiveDate::from_ymd_opt(2026, 2, 28) // clamps Feb 31 -> Feb 28
    );

    // 2. Complete recurring task -> next occurrence is auto-spawned with [REC:WEEKDAYS] preserved
    let mut cache = sample_data::build_demo_data();
    cache.clear_demo_data();
    let list_id = cache.ensure_default_list();
    let task = cache.add_task_in_quadrant(
        list_id,
        "每日站会同步".into(),
        Some("回顾昨日阻塞项".into()),
        Some(fri),
        NaiveTime::from_hms_opt(10, 0, 0),
        TaskPriority::High,
        TaskQuadrant::Q1UrgentImportant,
        None,
        true,
    );
    assert!(cache.set_task_recurrence(&task.id, TaskRecurrence::Weekdays, true));
    let updated = cache.tasks.iter().find(|t| t.id == task.id).unwrap();
    assert_eq!(
        extract_recurrence_from_notes(updated.notes.as_deref()),
        Some(TaskRecurrence::Weekdays)
    );
    assert_eq!(
        strip_metadata_from_notes(updated.notes.as_deref()).as_deref(),
        Some("回顾昨日阻塞项")
    );

    let count_before = cache.tasks.len();
    cache.set_task_status(&task.id, TaskStatus::Completed, true);
    assert_eq!(cache.tasks.len(), count_before + 1);

    let spawned = cache
        .tasks
        .iter()
        .find(|t| t.id != task.id && t.title == "每日站会同步")
        .expect("next recurring occurrence should be spawned");
    assert!(spawned.is_active());
    assert_eq!(spawned.due_date, NaiveDate::from_ymd_opt(2026, 12, 28));
    assert_eq!(spawned.recurrence, TaskRecurrence::Weekdays);
    assert_eq!(spawned.quadrant, TaskQuadrant::Q1UrgentImportant);
}

#[test]
fn e2e_overdue_batch_reschedule_and_unscheduled_scheduling() {
    let mut cache = sample_data::build_demo_data();
    cache.clear_demo_data();
    let list_id = cache.ensure_default_list();
    let today = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
    let yesterday = today - Duration::days(1);
    let last_week = today - Duration::days(7);
    let tomorrow = today + Duration::days(1);

    let ov1 = cache.add_task(
        list_id.clone(),
        "过期任务1".into(),
        None,
        Some(yesterday),
        None,
        TaskPriority::High,
        None,
        false,
    );
    let ov2 = cache.add_task(
        list_id.clone(),
        "过期任务2".into(),
        None,
        Some(last_week),
        None,
        TaskPriority::Medium,
        None,
        false,
    );
    let future = cache.add_task(
        list_id.clone(),
        "未来任务".into(),
        None,
        Some(tomorrow),
        None,
        TaskPriority::Low,
        None,
        false,
    );
    let unscheduled = cache.add_task(
        list_id,
        "未安排日期的任务".into(),
        None,
        None,
        None,
        TaskPriority::Medium,
        None,
        false,
    );

    let moved = cache.reschedule_overdue_tasks(today, today, true);
    assert_eq!(moved, 2);
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == ov1.id).unwrap().due_date,
        Some(today)
    );
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == ov2.id).unwrap().due_date,
        Some(today)
    );
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == future.id).unwrap().due_date,
        Some(tomorrow)
    );
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == unscheduled.id).unwrap().due_date,
        None
    );

    // 1-click schedule unscheduled task onto selected calendar day
    assert!(cache.set_task_due_date(&unscheduled.id, Some(tomorrow), true));
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == unscheduled.id).unwrap().due_date,
        Some(tomorrow)
    );
}

#[test]
fn e2e_ics_feed_merge_quick_add_hash_picker_and_shortcut_parser() {
    use deskdo::model::ics::parse_ics_events;
    use deskdo::ui::parse_egui_shortcut;
    use deskdo::ui::quick_add::extract_trailing_hash_query;

    // 1. Parse pure-Rust ICS feed & merge into cache.all_events() without touching cache.events
    let ics_raw = "\
BEGIN:VCALENDAR\r\n\
VERSION:2.0\r\n\
BEGIN:VEVENT\r\n\
UID:cn-2027-newyear\r\n\
DTSTART;VALUE=DATE:20270101\r\n\
DTEND;VALUE=DATE:20270102\r\n\
SUMMARY:元旦假期\r\n\
END:VEVENT\r\n\
END:VCALENDAR\r\n";
    let parsed_ics = parse_ics_events(ics_raw, "holidays", "#10B981");
    assert_eq!(parsed_ics.len(), 1);
    assert_eq!(parsed_ics[0].summary, "元旦假期");
    assert!(parsed_ics[0].id.starts_with("ics:"));

    let mut cache = sample_data::build_demo_data();
    cache.clear_demo_data();
    cache.ics_events = parsed_ics;
    assert_eq!(cache.events.len(), 0);
    assert_eq!(cache.all_events().count(), 1);

    // 2. Quick Add `空格 + #` live list-picker query extraction
    assert_eq!(extract_trailing_hash_query("写周报 #工"), Some((10, "工")));
    assert_eq!(extract_trailing_hash_query("买牛奶 #"), Some((10, "")));
    assert_eq!(extract_trailing_hash_query("#工作"), Some((0, "工作")));
    assert_eq!(extract_trailing_hash_query("无空格#工作"), None);
    assert_eq!(extract_trailing_hash_query("写周报 #工作 明天"), None);

    // 3. Custom shortcut parser
    let (m1, k1) = parse_egui_shortcut("Ctrl+K").expect("Ctrl+K should parse");
    assert!(m1.ctrl && !m1.alt && !m1.shift);
    assert_eq!(k1, eframe::egui::Key::K);

    let (m2, k2) = parse_egui_shortcut("Ctrl+Shift+Space").expect("Ctrl+Shift+Space should parse");
    assert!(m2.ctrl && m2.shift);
    assert_eq!(k2, eframe::egui::Key::Space);

    assert!(parse_egui_shortcut("InvalidKeyName").is_none());
}

#[test]
fn e2e_v020_pomodoro_record_opacity_zoom_and_version_bump() {
    use deskdo::config::AppConfig;
    use deskdo::model::PomodoroRecord;

    // 1. Version incremented cleanly to 0.5.0
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.5.0");

    // 2. Opacity & HiDPI zoom config defaults & 0%-100% roundtrip
    let dir = std::env::temp_dir().join(format!("deskdo-v020-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).unwrap();
    let mut cfg = AppConfig::default();
    assert!((cfg.main_window_opacity - 1.0).abs() < 1e-6);
    assert!((cfg.ui_zoom - 1.0).abs() < 1e-6);

    // Valid translucent values persist faithfully; legacy/unsafe 0% or extreme values auto-heal to safe visible floors!
    cfg.main_window_opacity = 0.65;
    cfg.widget.opacity = 0.0; // Legacy v0.2.0 0% -> must heal to WIDGET_OPACITY_MIN (0.30)
    cfg.quadrant_widget.opacity = 1.0; // 100% opaque
    cfg.ui_zoom = 1.15;
    store.save_config(&cfg).unwrap();
    let reloaded_cfg = store.load_config();
    assert!((reloaded_cfg.main_window_opacity - 0.65).abs() < 1e-5);
    assert!((reloaded_cfg.widget.opacity - deskdo::config::WIDGET_OPACITY_MIN).abs() < 1e-5);
    assert!((reloaded_cfg.quadrant_widget.opacity - 1.0).abs() < 1e-5);
    assert!((reloaded_cfg.ui_zoom - 1.15).abs() < 1e-5);

    // 3. Extreme or NaN opacity / zoom values also sanitize cleanly
    let mut broken_cfg = AppConfig {
        main_window_opacity: 0.05,
        ui_zoom: 3.0,
        ..AppConfig::default()
    };
    broken_cfg.widget.opacity = f32::NAN;
    broken_cfg.quadrant_widget.opacity = -0.5;
    broken_cfg.sanitize();
    assert!((broken_cfg.main_window_opacity - deskdo::config::MAIN_WINDOW_OPACITY_MIN).abs() < 1e-5);
    assert!((broken_cfg.widget.opacity - 0.90).abs() < 1e-5);
    assert!((broken_cfg.quadrant_widget.opacity - deskdo::config::WIDGET_OPACITY_MIN).abs() < 1e-5);
    assert!((broken_cfg.ui_zoom - 1.30).abs() < 1e-5);

    // 4. Pomodoro focus with linked task_id + PomodoroRecord persistence
    let mut pomo = PomodoroState::default();
    assert!(pomo.is_at_full_duration());
    pomo.focus_on_task_with_id(Some("task-1".into()), "打磨透明与清晰度".into());
    assert_eq!(pomo.task_id.as_deref(), Some("task-1"));
    assert_eq!(pomo.task_title.as_deref(), Some("打磨透明与清晰度"));
    let _ = pomo.tick(125); // 2m05s spent -> ceil to 3m
    assert!(!pomo.is_at_full_duration());
    assert_eq!(pomo.elapsed_focus_minutes(), 3);

    let mut cache = sample_data::build_demo_data();
    cache.pomodoro_history.push(PomodoroRecord {
        id: "pomo-test-1".into(),
        task_id: Some("task-1".into()),
        task_title: "打磨透明与清晰度".into(),
        list_title: Some("工作 / Work".into()),
        duration_minutes: 25,
        completed_task: true,
        finished_at: chrono::Utc::now(),
    });
    store.save_cache(&cache).unwrap();
    let reloaded_cache = store.load_cache();
    assert_eq!(reloaded_cache.pomodoro_history.len(), 1);
    assert!(reloaded_cache.pomodoro_history[0].completed_task);
    assert_eq!(reloaded_cache.pomodoro_history[0].duration_minutes, 25);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn e2e_v041_flyout_weather_ics_embedded_taskbar_and_nlp() {
    use deskdo::config::{AccentPreset, AppConfig, DesktopCalendarViewMode, TaskbarCapsuleDock};
    use deskdo::model::ics::{extract_meeting_url, normalize_ics_url};
    use deskdo::model::{CachedData, CalendarEvent, TaskPriority, TaskRecurrence};
    use deskdo::nlp::parse_quick_add;
    use deskdo::weather::{DailyForecast, WeatherSnapshot};

    let dir = std::env::temp_dir().join(format!("deskdo-v041-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).unwrap();

    // 1. Config persistence for Taskbar Flyout, Embedded Taskbar Pill, Weather, Wallpaper accent & Widget View
    let mut cfg = AppConfig::default();
    assert_eq!(cfg.taskbar_capsule.dock, TaskbarCapsuleDock::TrayLeft);
    cfg.accent = AccentPreset::Wallpaper;
    cfg.taskbar_calendar.enabled = true;
    cfg.taskbar_calendar.intercept_windows_clock = true;
    cfg.taskbar_calendar.toggle_hotkey = "Alt+C".into();
    cfg.weather.enabled = true;
    cfg.weather.auto_location = false;
    cfg.weather.city_name = "上海".into();
    cfg.weather.latitude = Some(31.2304);
    cfg.weather.longitude = Some(121.4737);
    cfg.weather.use_fahrenheit = false;
    cfg.widget.hover_reveal_top_bar = true;
    cfg.widget.view_mode = DesktopCalendarViewMode::Week;
    cfg.show_sidebar_today_overview = true;
    cfg.taskbar_capsule.enabled = true;
    cfg.taskbar_capsule.dock = TaskbarCapsuleDock::TaskbarLeft;
    cfg.taskbar_capsule.offset_x = 999; // clamps to 240 on sanitize
    cfg.taskbar_capsule.rotate_secs = 2; // clamps to >= 3 on sanitize
    store.save_config(&cfg).unwrap();

    let loaded = store.load_config();
    assert_eq!(loaded.accent, AccentPreset::Wallpaper);
    assert!(loaded.taskbar_calendar.intercept_windows_clock);
    assert_eq!(loaded.taskbar_calendar.toggle_hotkey, "Alt+C");
    assert_eq!(loaded.weather.city_name, "上海");
    assert!(loaded.widget.hover_reveal_top_bar);
    assert_eq!(loaded.widget.view_mode, DesktopCalendarViewMode::Week);
    assert!(loaded.show_sidebar_today_overview);
    assert!(loaded.taskbar_capsule.enabled);
    assert_eq!(loaded.taskbar_capsule.dock, TaskbarCapsuleDock::TaskbarLeft);
    assert_eq!(loaded.taskbar_capsule.offset_x, 240);
    assert_eq!(loaded.taskbar_capsule.rotate_secs, 3);

    // 2. WeatherSnapshot caches cleanly inside CachedData
    let mut cache = CachedData::new_local_empty();
    cache.weather = Some(WeatherSnapshot {
        city_name: "上海".into(),
        latitude: 31.2304,
        longitude: 121.4737,
        temp_c: 22.4,
        apparent_c: 21.8,
        humidity: 60,
        wind_kmh: 12.0,
        weather_code: 2,
        is_day: true,
        daily: vec![DailyForecast {
            date: "2026-12-29".into(),
            weather_code: 2,
            temp_max_c: 25.0,
            temp_min_c: 17.0,
        }],
        fetched_at_utc: chrono::Utc::now(),
    });
    store.save_cache(&cache).unwrap();
    let loaded_cache = store.load_cache();
    assert_eq!(
        loaded_cache.weather.as_ref().map(|w| w.city_name.as_str()),
        Some("上海")
    );

    // 3. ICS webcal normalization & meeting link extraction
    assert_eq!(
        normalize_ics_url("webcal://outlook.live.com/owa/calendar/abc/reachcalendar.ics"),
        "https://outlook.live.com/owa/calendar/abc/reachcalendar.ics"
    );
    let ev = CalendarEvent {
        id: "ics-1".into(),
        calendar_id: "ics:outlook".into(),
        color_hex: "#0078D4".into(),
        summary: "Weekly Sync".into(),
        description: Some("Join: https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc".into()),
        location: None,
        start_date: chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
        end_date: chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
        start_time: None,
        end_time: None,
        start_rfc3339: None,
        end_rfc3339: None,
        all_day: true,
        html_link: None,
    };
    assert_eq!(
        extract_meeting_url(&ev).as_deref(),
        Some("https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc")
    );

    // 4. Upgraded Quick Add NLP (no-space 24h time, no-space tags, recurrence)
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
    let p = parse_quick_add("明天14:30产品评审#工作!高 每天", today);
    assert_eq!(p.clean_title, "产品评审");
    assert_eq!(p.due_date, chrono::NaiveDate::from_ymd_opt(2026, 12, 30));
    assert_eq!(p.time, chrono::NaiveTime::from_hms_opt(14, 30, 0));
    assert_eq!(p.list_hint.as_deref(), Some("工作"));
    assert_eq!(p.priority, Some(TaskPriority::High));
    assert_eq!(p.recurrence, Some(TaskRecurrence::Daily));

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn e2e_unified_quick_text_entry_points() {
    use deskdo::model::{CachedData, TaskList, TaskRecurrence};
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
    let sel_day = chrono::NaiveDate::from_ymd_opt(2027, 1, 5).unwrap();
    let mut cache = CachedData::default();
    cache.task_lists.push(TaskList {
        id: "list-default".into(),
        title: "默认清单".into(),
        updated: None,
        is_local_only: false,
    });
    cache.task_lists.push(TaskList {
        id: "list-work".into(),
        title: "工作项目".into(),
        updated: None,
        is_local_only: false,
    });

    // 1. Full NLP with recurrence + time + #list + !q1 creates ONE atomic CreateTask sync op
    let t1 = cache
        .add_task_from_quick_text(
            "明天14:30架构评审 #工作 !q1 每天",
            today,
            None,
            Some(sel_day),
            None,
            true,
        )
        .expect("task created");
    assert_eq!(t1.title, "架构评审");
    assert_eq!(t1.list_id, "list-work");
    assert_eq!(t1.due_date, chrono::NaiveDate::from_ymd_opt(2026, 12, 30));
    assert_eq!(t1.reminder_time, chrono::NaiveTime::from_hms_opt(14, 30, 0));
    assert_eq!(t1.quadrant, TaskQuadrant::Q1UrgentImportant);
    assert_eq!(t1.priority, TaskPriority::High);
    assert_eq!(t1.recurrence, TaskRecurrence::Daily);
    assert!(
        t1.notes
            .as_deref()
            .is_some_and(|n| n.contains("[Q1]") && n.contains("[REC:daily]") && n.contains("14:30")),
        "metadata header should be atomically embedded in notes: {:?}",
        t1.notes
    );
    // Must enqueue exactly ONE PendingOp::CreateTask (never a follow-up UpdateTask on local-id)
    assert_eq!(cache.pending_ops.len(), 1);

    // 2. Fallback date + default quadrant when user enters plain title in widget/flyout
    let t2 = cache
        .add_task_from_quick_text(
            "整理季度总结",
            today,
            Some("list-default".into()),
            Some(sel_day),
            Some(TaskQuadrant::Q2NotUrgentImportant),
            false,
        )
        .expect("fallback task created");
    assert_eq!(t2.title, "整理季度总结");
    assert_eq!(t2.due_date, Some(sel_day));
    assert_eq!(t2.quadrant, TaskQuadrant::Q2NotUrgentImportant);
    assert_eq!(t2.list_id, "list-default");

    // 3. Whitespace-only input is rejected cleanly
    assert!(cache
        .add_task_from_quick_text("   ", today, None, Some(today), None, false)
        .is_none());
}

#[test]
fn e2e_v045_priority_sync_metadata_and_manual_overrides() {
    use deskdo::model::{CachedData, TaskList, TaskRecurrence};
    use deskdo::storage::extract_priority_from_notes;

    let today = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
    let far_day = NaiveDate::from_ymd_opt(2027, 3, 15).unwrap();
    let mut cache = CachedData::default();
    cache.task_lists.push(TaskList {
        id: "list-default".into(),
        title: "默认清单".into(),
        updated: None,
        is_local_only: false,
    });

    // 1. Typing time-only (`14:30+开会`) when calendar widget has a far-future date selected MUST preserve `far_day`
    let t1 = cache
        .add_task_from_quick_text_with_overrides(
            "14:30+季度汇报",
            today,
            None,
            Some(far_day),
            None,
            None,
            None,
            Some(TaskRecurrence::Monthly),
            Some(TaskPriority::High),
            true,
        )
        .expect("task created");
    assert_eq!(t1.title, "季度汇报");
    assert_eq!(t1.due_date, Some(far_day));
    assert_eq!(t1.reminder_time, NaiveTime::from_hms_opt(14, 30, 0));
    assert_eq!(t1.recurrence, TaskRecurrence::Monthly);
    assert_eq!(t1.priority, TaskPriority::High);
    assert_eq!(
        extract_priority_from_notes(t1.notes.as_deref()),
        Some(TaskPriority::High)
    );
    assert_eq!(strip_metadata_from_notes(t1.notes.as_deref()), None);

    // 2. Updating priority via set_task_priority_synced embeds [P3] in notes and queues UpdateTask
    cache.set_task_priority_synced(&t1.id, TaskPriority::Low, true);
    let updated = cache.tasks.iter().find(|t| t.id == t1.id).unwrap();
    assert_eq!(updated.priority, TaskPriority::Low);
    assert_eq!(
        extract_priority_from_notes(updated.notes.as_deref()),
        Some(TaskPriority::Low)
    );
    assert!(cache
        .pending_ops
        .iter()
        .any(|op| matches!(&op.op, PendingOp::UpdateTask { task_id, notes: Some(n), .. } if task_id == &t1.id && n.contains("[P3]"))));
}

#[test]
fn e2e_v046_widget_scaling_magnetic_snap_and_calendar_colors() {
    use deskdo::config::{AppConfig, CALENDAR_WIDGET_MIN_SIZE, QUADRANT_WIDGET_MIN_SIZE};
    use deskdo::platform::compute_magnetic_widget_snap;
    use deskdo::ui::desktop_widget::compute_month_grid_metrics;

    // 1. Magnetic snap: peer right-side gap docking & top alignment
    let peer = Some((100, 200, 500, 700)); // 400x500 peer widget
    let work_area = Some((0, 0, 1920, 1040));
    let (sx, sy, ex, ey, snapped_other) =
        compute_magnetic_widget_snap(518, 206, 380, 500, peer, work_area, 16, 12);
    assert_eq!(sx, 512, "should dock 12px right of peer (500 + 12)");
    assert_eq!(sy, 200, "should align top edge with peer");
    assert_eq!(ex, -1);
    assert_eq!(ey, -1);
    assert!(snapped_other);

    // 2. Magnetic snap: peer bottom alignment & left-edge alignment
    let (sx2, sy2, ex2, ey2, snapped_other2) =
        compute_magnetic_widget_snap(105, 294, 380, 400, peer, work_area, 16, 12);
    assert_eq!(sx2, 100, "should align left edge with peer");
    assert_eq!(sy2, 300, "should align bottom edge with peer (700 - 400)");
    assert_eq!(ex2, -1);
    assert_eq!(ey2, 1);
    assert!(snapped_other2);

    // 3. Magnetic snap: far from peer falls back to screen work-area margin snap
    let (sx3, sy3, ex3, ey3, snapped_other3) =
        compute_magnetic_widget_snap(1522, 18, 380, 420, peer, work_area, 16, 12);
    assert_eq!(sx3, 1920 - 12 - 380);
    assert_eq!(sy3, 12);
    assert_eq!(ex3, 1);
    assert_eq!(ey3, -1);
    assert!(!snapped_other3);

    // 4. Magnetic snap: outside threshold leaves coordinates unchanged
    let (sx4, sy4, ex4, ey4, snapped_other4) =
        compute_magnetic_widget_snap(900, 420, 380, 420, peer, work_area, 16, 12);
    assert_eq!((sx4, sy4, ex4, ey4, snapped_other4), (900, 420, 0, 0, false));

    // 5. Responsive Month Grid Metrics: scales monotonically and always leaves agenda headroom
    let (wk_compact, cell_compact) = compute_month_grid_metrics(240.0, 296.0, 1.0);
    let (wk_medium, cell_medium) = compute_month_grid_metrics(440.0, 380.0, 1.0);
    let (wk_large, cell_large) = compute_month_grid_metrics(660.0, 500.0, 1.0);
    assert!(wk_medium >= wk_compact && cell_compact >= 19.0 && cell_compact < cell_medium);
    assert!(cell_medium < cell_large && cell_large <= 56.0);
    assert!(wk_compact + 6.0 * cell_compact < 240.0 - 60.0, "compact widget must keep agenda space");
    assert!(wk_large + 6.0 * cell_large < 660.0 - 100.0, "large widget must keep spacious agenda");

    // 6. Config sanitization enforces minimum widget sizes & persists per-calendar custom colors
    let dir = std::env::temp_dir().join(format!("deskdo-v046-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).expect("init store");
    let mut cfg = AppConfig::default();
    cfg.widget.size = [120.0, 180.0];
    cfg.quadrant_widget.size = [200.0, 150.0];
    cfg.calendar_color_overrides
        .insert("work@group.calendar.google.com".into(), "#10B981".into());
    cfg.calendar_color_overrides
        .insert("ics:holiday".into(), "#EC4899".into());
    cfg.sanitize();
    assert_eq!(cfg.widget.size, CALENDAR_WIDGET_MIN_SIZE);
    assert_eq!(cfg.quadrant_widget.size, QUADRANT_WIDGET_MIN_SIZE);
    store.save_config(&cfg).expect("save v0.4.6 config");

    let reloaded = store.load_config();
    assert_eq!(reloaded.widget.size, CALENDAR_WIDGET_MIN_SIZE);
    assert_eq!(reloaded.quadrant_widget.size, QUADRANT_WIDGET_MIN_SIZE);
    assert_eq!(
        reloaded
            .calendar_color_overrides
            .get("work@group.calendar.google.com")
            .map(String::as_str),
        Some("#10B981")
    );
    assert_eq!(
        reloaded
            .calendar_color_overrides
            .get("ics:holiday")
            .map(String::as_str),
        Some("#EC4899")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_v047_github_updater_proxy_validation_and_atomic_swap() {
    use deskdo::config::AppConfig;
    use deskdo::updater::{
        apply_github_proxy, cleanup_old_binaries_on_startup, extract_sha256_from_notes,
        extract_tag_from_release_page, is_newer_version, old_exe_backup_path, parse_semver,
        swap_executable_in_place, validate_downloaded_binary, DEFAULT_GITHUB_PROXY,
    };
    use sha2::{Digest, Sha256};

    // 1. Semver comparison handles multi-digit patch/minor and v-prefixes
    assert_eq!(parse_semver("v0.4.7"), Some((0, 4, 7)));
    assert_eq!(parse_semver("0.4.10-rc.1"), Some((0, 4, 10)));
    assert!(is_newer_version("0.4.6", "v0.4.7"));
    assert!(is_newer_version("0.4.9", "v0.4.10"));
    assert!(!is_newer_version("0.4.7", "v0.4.7"));
    assert!(!is_newer_version("0.4.7", "v0.4.6"));

    // 2. Default GitHub proxy URL (https://gh-proxy.com/) and custom formats
    let raw_dl = "https://github.com/victorjiax/deskdo/releases/download/v0.4.7/deskdo.exe";
    assert_eq!(DEFAULT_GITHUB_PROXY, "https://gh-proxy.com/");
    assert_eq!(
        apply_github_proxy(raw_dl, DEFAULT_GITHUB_PROXY),
        format!("https://gh-proxy.com/{raw_dl}")
    );
    assert_eq!(
        apply_github_proxy(raw_dl, "ghfast.top"),
        format!("https://ghfast.top/{raw_dl}")
    );
    assert_eq!(
        apply_github_proxy(raw_dl, "https://my-proxy.example/fetch?u={url}"),
        format!("https://my-proxy.example/fetch?u={raw_dl}")
    );
    assert_eq!(apply_github_proxy(raw_dl, ""), raw_dl);

    // 3. Fallback tag & SHA256 extraction from release page / notes
    assert_eq!(
        extract_tag_from_release_page(
            "https://gh-proxy.com/https://github.com/victorjiax/deskdo/releases/tag/v0.4.8",
            ""
        )
        .as_deref(),
        Some("v0.4.8")
    );
    assert_eq!(
        extract_tag_from_release_page(
            "https://gh-proxy.com/https://github.com/victorjiax/deskdo/releases/latest",
            r#"<a href="/victorjiax/deskdo/releases/tag/v0.5.0">v0.5.0</a>"#
        )
        .as_deref(),
        Some("v0.5.0")
    );
    let sample_hash = "849bdef712908a0b96e99a4131d78c7336311d6c2d160a35b689623d2b47fe9d";
    assert_eq!(
        extract_sha256_from_notes(&format!("deskdo.exe (6.7 MB, SHA256: `{sample_hash}`)")).as_deref(),
        Some(sample_hash)
    );

    // 4. Binary validation rejects tiny HTML error pages & non-MZ payloads, accepts valid PE + SHA256
    let dir = std::env::temp_dir().join(format!("deskdo-v047-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let fake_html = dir.join("fake.exe");
    std::fs::write(&fake_html, b"<html><body>502 Bad Gateway</body></html>").unwrap();
    assert!(validate_downloaded_binary(&fake_html, None, true).is_err());

    let bad_header = dir.join("not_pe.exe");
    std::fs::write(&bad_header, vec![b'X'; 600 * 1024]).unwrap();
    assert!(validate_downloaded_binary(&bad_header, None, true).is_err());

    let valid_new = dir.join("deskdo_update_v0.4.8.new.exe");
    let mut pe_bytes = vec![0u8; 600 * 1024];
    pe_bytes[0] = b'M';
    pe_bytes[1] = b'Z';
    pe_bytes[64..70].copy_from_slice(b"v0.4.8");
    std::fs::write(&valid_new, &pe_bytes).unwrap();
    let expected_sha = format!("{:x}", Sha256::digest(&pe_bytes));
    assert!(validate_downloaded_binary(&valid_new, Some(&expected_sha), true).is_ok());
    assert!(validate_downloaded_binary(&valid_new, Some("0000000000000000000000000000000000000000000000000000000000000000"), true).is_err());

    // 5. Atomic in-place executable swap + old-version deletion on startup
    let current_exe = dir.join("deskdo.exe");
    std::fs::write(&current_exe, b"MZ-old-v0.4.7").unwrap();
    let old_backup = swap_executable_in_place(&current_exe, &valid_new).expect("atomic swap");
    assert_eq!(old_backup, old_exe_backup_path(&current_exe));
    assert!(old_backup.exists(), "old binary should exist temporarily until restarted process deletes it");
    assert!(!valid_new.exists(), "staged file should be moved into current_exe");
    let replaced_bytes = std::fs::read(&current_exe).unwrap();
    assert_eq!(&replaced_bytes[64..70], b"v0.4.8");

    cleanup_old_binaries_on_startup(Some(&old_backup));
    assert!(!old_backup.exists(), "old version must be deleted cleanly after update restart");

    // 6. UpdateConfig defaults & persistence roundtrip
    let store = LocalStore::new(dir.join("data")).unwrap();
    let mut cfg = AppConfig::default();
    assert_eq!(cfg.update.github_proxy_url, DEFAULT_GITHUB_PROXY);
    assert!(cfg.update.use_github_proxy);
    assert!(cfg.update.auto_check_on_startup);
    cfg.update.github_proxy_url = "https://custom.proxy.example/".to_string();
    cfg.update.auto_check_on_startup = false;
    store.save_config(&cfg).unwrap();
    let reloaded = store.load_config();
    assert_eq!(reloaded.update.github_proxy_url, "https://custom.proxy.example/");
    assert!(!reloaded.update.auto_check_on_startup);

    // 7. v0.4.8 Multi-mirror failover ordering: custom proxy -> backup mirrors -> direct GitHub
    let failover = deskdo::updater::build_download_candidates(raw_dl, "https://custom.proxy.example/");
    assert_eq!(failover.len(), 4);
    assert_eq!(failover[0], (format!("https://custom.proxy.example/{raw_dl}"), true));
    assert_eq!(failover[1], (format!("https://gh-proxy.com/{raw_dl}"), true));
    assert_eq!(failover[2], (format!("https://ghfast.top/{raw_dl}"), true));
    assert_eq!(failover[3], (raw_dl.to_string(), false));

    let default_failover = deskdo::updater::build_download_candidates(raw_dl, DEFAULT_GITHUB_PROXY);
    assert_eq!(default_failover.len(), 3, "should not duplicate default mirror");
    assert_eq!(default_failover[0], (format!("https://gh-proxy.com/{raw_dl}"), true));
    assert_eq!(default_failover[1], (format!("https://ghfast.top/{raw_dl}"), true));
    assert_eq!(default_failover[2], (raw_dl.to_string(), false));

    let direct_only = deskdo::updater::build_download_candidates(raw_dl, "");
    assert_eq!(direct_only, vec![(raw_dl.to_string(), false)]);

    // 8. v0.4.8 Shared font loader reads existing font files and returns None for missing paths
    let fake_font = dir.join("test_font.ttf");
    std::fs::write(&fake_font, b"OTTOtestfontdata").unwrap();
    let loaded = deskdo::platform::load_font_bytes_shared(fake_font.to_str().unwrap())
        .expect("font file should load");
    assert_eq!(&loaded[..4], b"OTTO");
    assert!(deskdo::platform::load_font_bytes_shared(
        dir.join("missing_font.ttf").to_str().unwrap()
    )
    .is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_v049_lunar_calendar_countdown_and_config_defaults() {
    use deskdo::config::AppConfig;
    use deskdo::lunar::{gregorian_to_lunar, lunar_cell_label, lunar_header_label, solar_term};
    use deskdo::model::CalendarEvent;

    // 1. Offline Chinese Lunar Calendar accuracy for 2025–2027 key festivals
    let sf_2025 = NaiveDate::from_ymd_opt(2025, 1, 29).unwrap();
    let l_2025 = gregorian_to_lunar(sf_2025).unwrap();
    assert_eq!((l_2025.year, l_2025.month, l_2025.day), (2025, 1, 1));
    assert_eq!(lunar_cell_label(sf_2025), Some(("春节".to_string(), true)));

    let sf_2026 = NaiveDate::from_ymd_opt(2026, 2, 17).unwrap();
    let l_2026 = gregorian_to_lunar(sf_2026).unwrap();
    assert_eq!((l_2026.year, l_2026.month, l_2026.day), (2026, 1, 1));
    assert_eq!(lunar_cell_label(sf_2026), Some(("春节".to_string(), true)));

    let mid_autumn_2026 = NaiveDate::from_ymd_opt(2026, 9, 25).unwrap();
    let l_ma = gregorian_to_lunar(mid_autumn_2026).unwrap();
    assert_eq!((l_ma.month, l_ma.day), (8, 15));
    assert_eq!(lunar_cell_label(mid_autumn_2026), Some(("中秋".to_string(), true)));

    let sf_2027 = NaiveDate::from_ymd_opt(2027, 2, 6).unwrap();
    let l_2027 = gregorian_to_lunar(sf_2027).unwrap();
    assert_eq!((l_2027.year, l_2027.month, l_2027.day), (2027, 1, 1));

    // Solar terms (Qingming 2026-04-05) & header string
    let qingming = NaiveDate::from_ymd_opt(2026, 4, 5).unwrap();
    assert_eq!(solar_term(qingming), Some("清明"));
    let hdr = lunar_header_label(sf_2026).unwrap();
    assert!(hdr.contains("正月初一") && hdr.contains("春节"));

    // 2. Event countdown badge (ongoing, minutes, hours, outside 2h window, finished)
    let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let ev = CalendarEvent {
        id: "ev-1".into(),
        calendar_id: "primary".into(),
        summary: "产品同步".into(),
        description: None,
        location: None,
        color_hex: "#10B981".into(),
        start_date: today,
        end_date: today,
        all_day: false,
        start_time: NaiveTime::from_hms_opt(14, 30, 0),
        end_time: NaiveTime::from_hms_opt(15, 30, 0),
        start_rfc3339: None,
        end_rfc3339: None,
        html_link: None,
    };
    assert_eq!(
        ev.countdown_badge(today, NaiveTime::from_hms_opt(14, 15, 0).unwrap(), true),
        Some(("15分钟后".to_string(), false))
    );
    assert_eq!(
        ev.countdown_badge(today, NaiveTime::from_hms_opt(13, 0, 0).unwrap(), false),
        Some(("in 1h30m".to_string(), false))
    );
    assert_eq!(
        ev.countdown_badge(today, NaiveTime::from_hms_opt(14, 45, 0).unwrap(), true),
        Some(("进行中".to_string(), true))
    );
    assert_eq!(
        ev.countdown_badge(today, NaiveTime::from_hms_opt(15, 35, 0).unwrap(), true),
        None
    );
    assert_eq!(
        ev.countdown_badge(today, NaiveTime::from_hms_opt(11, 0, 0).unwrap(), true),
        None
    );

    // 3. New config toggles default to true and persist cleanly
    let dir = std::env::temp_dir().join(format!("deskdo-v049-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).unwrap();
    let mut cfg = AppConfig::default();
    assert!(cfg.show_lunar_calendar);
    assert!(cfg.enable_reminder_sound);
    cfg.show_lunar_calendar = false;
    cfg.enable_reminder_sound = false;
    store.save_config(&cfg).unwrap();
    let reloaded = store.load_config();
    assert!(!reloaded.show_lunar_calendar);
    assert!(!reloaded.enable_reminder_sound);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_v050_holidays_pin_undo_delete_batch_and_meeting_url() {
    use deskdo::config::AppConfig;
    use deskdo::lunar::{legal_holiday_badge, HolidayKind};
    use deskdo::model::{CachedData, CalendarEvent, CalendarLayoutMode, PendingOp, TaskPriority};
    use deskdo::storage::{extract_pinned_from_notes, strip_metadata_from_notes};

    // 1. Offline 2026-2027 China statutory holiday Rest (休) & Workday (班) lookup
    assert_eq!(
        legal_holiday_badge(NaiveDate::from_ymd_opt(2026, 2, 17).unwrap()),
        Some(HolidayKind::Rest)
    );
    assert_eq!(
        legal_holiday_badge(NaiveDate::from_ymd_opt(2026, 2, 14).unwrap()),
        Some(HolidayKind::Work)
    );
    assert_eq!(
        legal_holiday_badge(NaiveDate::from_ymd_opt(2026, 10, 1).unwrap()),
        Some(HolidayKind::Rest)
    );
    assert_eq!(
        legal_holiday_badge(NaiveDate::from_ymd_opt(2026, 10, 10).unwrap()),
        Some(HolidayKind::Work)
    );
    assert_eq!(
        legal_holiday_badge(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()),
        Some(HolidayKind::Rest)
    );
    assert_eq!(
        legal_holiday_badge(NaiveDate::from_ymd_opt(2026, 3, 12).unwrap()),
        None
    );

    // 2. Pinned/starred task floats to top and syncs [★] cleanly in Google Tasks notes
    let mut cache = CachedData::new_local_empty();
    let list_id = cache.task_lists[0].id.clone();
    let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let t1 = cache.add_task(
        list_id.clone(),
        "普通高优任务".into(),
        None,
        Some(today),
        None,
        TaskPriority::High,
        None,
        true,
    );
    let t2 = cache.add_task(
        list_id.clone(),
        "置顶关键任务".into(),
        Some("重要备注".into()),
        Some(today + chrono::Duration::days(3)),
        None,
        TaskPriority::Low,
        None,
        true,
    );
    assert_eq!(cache.toggle_task_pin(&t2.id, true), Some(true));
    let pinned_task = cache.tasks.iter().find(|t| t.id == t2.id).unwrap();
    assert!(pinned_task.pinned);
    assert!(extract_pinned_from_notes(pinned_task.notes.as_deref()));
    assert_eq!(
        strip_metadata_from_notes(pinned_task.notes.as_deref()).as_deref(),
        Some("重要备注")
    );
    let sorted = cache.sorted_tasks(|t| t.is_active());
    assert_eq!(sorted[0].id, t2.id, "Pinned task must always float to top");

    // 3. Soft-delete + undo_delete_task restores item and cancels queued remote DeleteTask
    cache.pending_ops.clear();
    assert!(cache.delete_task(&t1.id, true));
    assert!(cache.tasks.iter().find(|t| t.id == t1.id).unwrap().deleted);
    assert!(cache.pending_ops.iter().any(|op| matches!(
        &op.op,
        PendingOp::DeleteTask { task_id, .. } if task_id == &t1.id
    )));
    assert!(cache.undo_delete_task(&t1.id, true));
    assert!(!cache.tasks.iter().find(|t| t.id == t1.id).unwrap().deleted);
    assert!(!cache.pending_ops.iter().any(|op| matches!(
        &op.op,
        PendingOp::DeleteTask { task_id, .. } if task_id == &t1.id
    )));

    // 4. Batch operations (due date, move list, complete, delete)
    let work_list = cache.add_task_list("工作".into(), true);
    let t3 = cache.add_task(list_id.clone(), "批量A".into(), None, None, None, TaskPriority::Medium, None, true);
    let t4 = cache.add_task(list_id.clone(), "批量B".into(), None, None, None, TaskPriority::Medium, None, true);
    let ids = vec![t3.id.clone(), t4.id.clone()];
    assert_eq!(cache.batch_set_due_date(&ids, Some(today), true), 2);
    assert_eq!(cache.batch_move_to_list(&ids, &work_list.id, true), 2);
    assert!(cache.tasks.iter().filter(|t| ids.contains(&t.id)).all(|t| t.list_id == work_list.id && t.due_date == Some(today)));
    assert_eq!(cache.batch_complete_tasks(&ids, true), 2);
    assert!(cache.tasks.iter().filter(|t| ids.contains(&t.id)).all(|t| t.is_completed()));
    assert_eq!(cache.batch_delete_tasks(&ids, true), 2);
    assert!(cache.tasks.iter().filter(|t| ids.contains(&t.id)).all(|t| t.deleted));

    // 5. Video meeting URL auto-detection (Google Meet / Zoom / Teams / Tencent Meeting)
    let ev = CalendarEvent {
        id: "ev-meet".into(),
        calendar_id: "primary".into(),
        summary: "架构评审".into(),
        description: Some("Join here: https://meet.google.com/abc-defg-hij".into()),
        location: None,
        html_link: None,
        color_hex: "#10B981".into(),
        all_day: false,
        start_date: today,
        end_date: today,
        start_time: NaiveTime::from_hms_opt(10, 0, 0),
        end_time: NaiveTime::from_hms_opt(11, 0, 0),
        start_rfc3339: None,
        end_rfc3339: None,
    };
    assert_eq!(
        ev.meeting_url().as_deref(),
        Some("https://meet.google.com/abc-defg-hij")
    );

    // 6. CalendarLayoutMode::Day & v0.5.0 config defaults + sanitize
    assert_ne!(CalendarLayoutMode::Day, CalendarLayoutMode::Month);
    let mut cfg = AppConfig::default();
    assert!(cfg.show_holiday_badges);
    assert_eq!(cfg.daily_focus_goal_pomodoros, 4);
    assert!(!cfg.show_mini_pomodoro_widget);
    cfg.daily_focus_goal_pomodoros = 99;
    cfg.sanitize();
    assert_eq!(cfg.daily_focus_goal_pomodoros, 24);
}



