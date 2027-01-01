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

    // 4. Verify offline sync queue canceled redundant ops on unsynced delete and re-queued CreateTask on restore
    assert!(!cache.pending_ops.is_empty());
    assert!(cache.pending_ops.iter().any(|r| matches!(r.op, PendingOp::CreateTask { .. })));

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

    // 1. Version incremented cleanly to 0.8.2
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.8.2");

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

    // 3. Soft-delete + undo_delete_task on a synced remote task restores item and cancels queued DeleteTask
    cache.pending_ops.clear();
    let synced_id = "gtask-remote-1".to_string();
    cache.tasks.iter_mut().find(|t| t.id == t1.id).unwrap().id = synced_id.clone();
    assert!(cache.delete_task(&synced_id, true));
    assert!(cache.tasks.iter().find(|t| t.id == synced_id).unwrap().deleted);
    assert!(cache.pending_ops.iter().any(|op| matches!(
        &op.op,
        PendingOp::DeleteTask { task_id, .. } if task_id == &synced_id
    )));
    assert!(cache.undo_delete_task(&synced_id, true));
    assert!(!cache.tasks.iter().find(|t| t.id == synced_id).unwrap().deleted);
    assert!(!cache.pending_ops.iter().any(|op| matches!(
        &op.op,
        PendingOp::DeleteTask { task_id, .. } if task_id == &synced_id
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

#[test]
fn e2e_v060_bugfixes_metadata_quadrant_today_and_font_safety() {
    use chrono::Local;
    use deskdo::config::AppConfig;
    use deskdo::model::{CachedData, TaskRecurrence};
    use deskdo::ui::quadrant_widget::is_task_completed_today;
    use deskdo::ui::ttc_has_face_index;

    let today = Local::now().date_naive();
    let mut cache = CachedData::default();
    let list_id = cache.ensure_default_list();

    // 1. Metadata preservation: [★] + [EST:45m] + recurrence + priority survive updates
    let t = cache.add_task_with_options(
        list_id.clone(),
        "核心任务 #UI #v060".into(),
        Some("原始备注".into()),
        Some(today),
        NaiveTime::from_hms_opt(14, 0, 0),
        TaskPriority::High,
        TaskQuadrant::Q1UrgentImportant,
        TaskRecurrence::Daily,
        None,
        true,
    );
    assert_eq!(t.extract_tags(), vec!["#UI".to_string(), "#v060".to_string()]);
    assert_eq!(cache.toggle_task_pin(&t.id, true), Some(true));
    assert!(cache.set_task_estimate(&t.id, Some(45), true));
    assert!(cache.add_task_focus_minutes(&t.id, 25));

    // Verify metadata embedded cleanly into sync notes and survives task update
    assert!(cache.update_task(
        &t.id,
        "核心任务 #UI #v060".into(),
        Some("更新后的备注".into()),
        Some(today),
        NaiveTime::from_hms_opt(15, 0, 0),
        TaskPriority::High,
        TaskQuadrant::Q1UrgentImportant,
        true,
    ));
    let updated = cache.tasks.iter().find(|x| x.id == t.id).unwrap();
    assert!(updated.pinned);
    assert_eq!(updated.estimate_minutes, Some(45));
    assert_eq!(updated.focused_minutes, 25);

    // 2. Recurring complete + undo cleans up spawned next occurrence
    let (_title, prev, spawned_id) = cache
        .set_task_status_with_spawn(&t.id, TaskStatus::Completed, true)
        .expect("complete should succeed");
    assert_eq!(prev, TaskStatus::NeedsAction);
    let spawned = spawned_id.expect("daily recurring task must spawn next occurrence");
    assert!(cache.tasks.iter().any(|x| x.id == spawned));

    // Completed task must appear in Desktop Quadrant's "Done today" section
    let done_task = cache.tasks.iter().find(|x| x.id == t.id).unwrap();
    assert!(is_task_completed_today(done_task, today));
    assert!(!is_task_completed_today(done_task, today + chrono::Duration::days(1)));

    // Undo completion restores status and cleans up spawned duplicate
    cache.remove_spawned_task_for_undo(&spawned, true);
    assert!(!cache.tasks.iter().any(|x| x.id == spawned));
    assert!(cache.set_task_status(&t.id, prev, true).is_some());
    assert!(!is_task_completed_today(
        cache.tasks.iter().find(|x| x.id == t.id).unwrap(),
        today
    ));

    // 3. Unsynced local task deletion cancels CreateTask instead of queuing DeleteTask
    let local_only = cache.add_task(
        list_id.clone(),
        "仅本地新建后立即删除".into(),
        None,
        None,
        None,
        TaskPriority::Medium,
        None,
        true,
    );
    assert!(cache.delete_task(&local_only.id, true));
    assert!(!cache.pending_ops.iter().any(|op| matches!(
        &op.op,
        PendingOp::CreateTask { local_id, .. } if local_id == &local_only.id
    )));
    assert!(!cache.pending_ops.iter().any(|op| matches!(
        &op.op,
        PendingOp::DeleteTask { task_id, .. } if task_id == &local_only.id
    )));

    // 4. Duplicate task creates an active independent copy
    let dup = cache.duplicate_task(&t.id, false).expect("duplicate must succeed");
    assert_ne!(dup.id, t.id);
    assert!(dup.is_active());
    assert_eq!(dup.estimate_minutes, Some(45));

    // 5. TTC font face-index validator never allows out-of-range panics
    let mut fake_ttc_2 = Vec::from(&b"ttcf\x00\x01\x00\x00"[..]);
    fake_ttc_2.extend_from_slice(&2u32.to_be_bytes());
    assert!(ttc_has_face_index(&fake_ttc_2, 0));
    assert!(ttc_has_face_index(&fake_ttc_2, 1));
    assert!(!ttc_has_face_index(&fake_ttc_2, 2));
    let fake_ttf = b"\x00\x01\x00\x00\x00\x0c\x00\x80\x00\x03\x00\x40";
    assert!(ttc_has_face_index(fake_ttf, 0));
    assert!(!ttc_has_face_index(fake_ttf, 1));

    // 6. Legacy config migration sets font_v2_migrated = true on sanitize
    let mut legacy_cfg: AppConfig = serde_json::from_str(r#"{"use_full_system_font": false}"#)
        .expect("legacy config deserializes");
    assert!(!legacy_cfg.font_v2_migrated);
    legacy_cfg.sanitize();
    assert!(legacy_cfg.font_v2_migrated);
    assert_eq!(legacy_cfg.use_full_system_font, cfg!(windows));
}

#[test]
fn e2e_v060_habits_interop_dav_and_local_mcp_api() {
    use chrono::{Local, Utc};
    use deskdo::dav::{extract_caldav_ics_blocks, merge_webdav_snapshot, WebDavSnapshot};
    use deskdo::interop::{
        export_events_ics, export_tasks_csv, export_todo_txt, import_events_ics,
        import_tasks_csv, import_todo_txt,
    };
    use deskdo::local_api::{handle_http_request, LocalApiCommand, LocalApiSnapshot};
    use deskdo::model::{CachedData, CalendarEvent, TaskRecurrence};
    use std::sync::{Arc, RwLock};

    let today = Local::now().date_naive();
    let mut cache = CachedData::default();
    let list_id = cache.ensure_default_list();

    // 1. Daily Habit Tracker & Weekly Markdown Report
    let habit = cache
        .add_habit("阅读 30 分钟".into(), "#10B981".into())
        .expect("habit must be created");
    assert_eq!(cache.toggle_habit_on_date(&habit.id, today), Some(true));
    assert_eq!(
        cache.toggle_habit_on_date(&habit.id, today - chrono::Duration::days(1)),
        Some(true)
    );
    let h_ref = cache.habits.iter().find(|h| h.id == habit.id).unwrap();
    assert_eq!(h_ref.streak(today), 2);
    let md = cache.export_weekly_markdown(today, true);
    assert!(md.contains("阅读 30 分钟"));
    assert!(md.contains("连胜 2 天"));

    // 2. Offline Interop round-trip: todo.txt, CSV, .ics
    let _ = cache.add_task_with_options(
        list_id.clone(),
        "整理周报 #work".into(),
        Some("关键产出".into()),
        Some(today),
        NaiveTime::from_hms_opt(17, 30, 0),
        TaskPriority::High,
        TaskQuadrant::Q1UrgentImportant,
        TaskRecurrence::Weekly,
        None,
        false,
    );
    let todo_txt = export_todo_txt(&cache);
    assert!(todo_txt.contains("整理周报"));
    let mut imported_txt = CachedData::default();
    let _ = imported_txt.ensure_default_list();
    assert!(import_todo_txt(&mut imported_txt, &todo_txt, false) >= 1);

    let csv = export_tasks_csv(&cache);
    let mut imported_csv = CachedData::default();
    let _ = imported_csv.ensure_default_list();
    assert!(import_tasks_csv(&mut imported_csv, &csv, false) >= 1);

    let ev = CalendarEvent {
        id: "ev-interop".into(),
        calendar_id: "local".into(),
        summary: "项目里程碑".into(),
        description: Some("验收测试".into()),
        location: None,
        html_link: None,
        color_hex: "#0EA5E9".into(),
        all_day: false,
        start_date: today,
        end_date: today,
        start_time: NaiveTime::from_hms_opt(10, 0, 0),
        end_time: NaiveTime::from_hms_opt(11, 0, 0),
        start_rfc3339: None,
        end_rfc3339: None,
    };
    cache.events.push(ev);
    let ics = export_events_ics(&cache);
    assert!(ics.contains("BEGIN:VEVENT"));
    let mut imported_ics = CachedData::default();
    assert_eq!(import_events_ics(&mut imported_ics, &ics, false), 1);

    // 3. WebDAV snapshot merge & CalDAV non-ASCII XML extraction
    let remote = WebDavSnapshot {
        version: 1,
        updated_at: Utc::now(),
        task_lists: vec![],
        tasks: vec![],
        events: vec![],
        habits: vec![],
        deleted_event_ids: Default::default(),
    };
    let merged = merge_webdav_snapshot(&cache, &remote);
    assert_eq!(merged.habits.len(), 1);
    assert_eq!(merged.events.len(), 1);

    let xml = r#"<d:multistatus><d:response><d:propstat><d:prop><cal:calendar-data>BEGIN:VCALENDAR
BEGIN:VEVENT
SUMMARY:中文会议 İ测试
DTSTART:20261231T100000Z
END:VEVENT
END:VCALENDAR</cal:calendar-data></d:prop></d:propstat></d:response></d:multistatus>"#;
    let blocks = extract_caldav_ics_blocks(xml);
    assert_eq!(blocks.len(), 1);
    assert!(blocks[0].contains("中文会议"));

    // 4. Localhost REST API & MCP JSON-RPC 2.0
    let snap = Arc::new(RwLock::new(LocalApiSnapshot {
        version: "0.7.0".into(),
        task_lists: cache.task_lists.clone(),
        tasks: cache.tasks.clone(),
        events: cache.events.clone(),
        habits: cache.habits.clone(),
        weekly_markdown: md.clone(),
        pomodoro_running: false,
        pomodoro_remaining_secs: 1500,
        pomodoro_task_title: None,
    }));
    let (tx, rx) = std::sync::mpsc::channel();
    let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});

    let (st_health, body_health) =
        handle_http_request("GET /api/v1/health HTTP/1.1\r\n\r\n", "secret123", &snap, &tx, &repaint);
    assert_eq!(st_health, "200 OK");
    assert!(body_health.contains("DeskDo"));

    let (st_unauth, _) =
        handle_http_request("GET /api/v1/today HTTP/1.1\r\n\r\n", "secret123", &snap, &tx, &repaint);
    assert_eq!(st_unauth, "401 Unauthorized");

    let (st_today, body_today) = handle_http_request(
        "GET /api/v1/today HTTP/1.1\r\nAuthorization: Bearer secret123\r\n\r\n",
        "secret123",
        &snap,
        &tx,
        &repaint,
    );
    assert_eq!(st_today, "200 OK");
    assert!(body_today.contains("整理周报"));

    let mcp_add = "POST /mcp HTTP/1.1\r\nAuthorization: Bearer secret123\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"add_task\",\"arguments\":{\"text\":\"明天 9:00 发布 v0.6.0\"}}}";
    let (st_mcp, body_mcp) = handle_http_request(mcp_add, "secret123", &snap, &tx, &repaint);
    assert_eq!(st_mcp, "200 OK");
    assert!(body_mcp.contains("result"));
    match rx.try_recv().expect("MCP add_task must enqueue command") {
        LocalApiCommand::AddTask { text, .. } => assert!(text.contains("v0.6.0")),
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn e2e_v070_security_clamping_tombstones_backup_postpone_and_mcp() {
    use chrono::{Duration, Local, Utc};
    use deskdo::config::{AppConfig, TaskGroupMode, WindowBackdrop};
    use deskdo::dav::{merge_webdav_snapshot, WebDavSnapshot};
    use deskdo::interop::{export_full_backup_json, parse_full_backup_json};
    use deskdo::local_api::{handle_http_request, LocalApiCommand, LocalApiSnapshot};
    use deskdo::model::{CachedData, CalendarEvent};
    use deskdo::platform::clamp_widget_pos_to_screen;
    use std::collections::HashMap;
    use std::sync::{Arc, RwLock};

    let today = Local::now().date_naive();
    let tomorrow = today + Duration::days(1);

    // 1. P0.1: DavConfig::password must NEVER serialize to plaintext JSON, yet deserializes legacy configs
    let mut cfg = AppConfig::default();
    cfg.dav.enabled = true;
    cfg.dav.username = "alice@example.com".into();
    cfg.dav.password = "super-secret-dav-pass".into();
    cfg.window_backdrop = WindowBackdrop::Mica;
    cfg.task_group_mode = TaskGroupMode::Priority;
    cfg.detail_drawer_width = 380.0;
    let cfg_json = serde_json::to_string(&cfg).expect("config serializes");
    assert!(
        !cfg_json.contains("super-secret-dav-pass"),
        "DAV password must never appear in serialized config.json"
    );
    let legacy_dav_cfg: AppConfig =
        serde_json::from_str(r#"{"dav":{"enabled":true,"password":"legacy-plaintext-password"}}"#)
            .expect("legacy config with plaintext password must still deserialize for one-time migration");
    assert_eq!(legacy_dav_cfg.dav.password, "legacy-plaintext-password");

    // 2. P0.4: Multi-monitor virtual desktop clamping preserves secondary monitors & rescues offscreen widgets
    let primary = (0.0, 0.0, 1920.0, 1080.0);
    let dual_bounds = Some((-1920.0, 0.0, 1920.0, 1080.0));
    assert_eq!(
        clamp_widget_pos_to_screen([-800.0, 120.0], [380.0, 440.0], dual_bounds, primary),
        [-800.0, 120.0]
    );
    let rescued = clamp_widget_pos_to_screen([2600.0, 1400.0], [400.0, 500.0], Some(primary), primary);
    assert!(rescued[0] >= 0.0 && rescued[0] <= 1920.0 - 400.0);
    assert!(rescued[1] >= 0.0 && rescued[1] <= 1080.0 - 500.0);

    // 3. P0.5: WebDAV event deletion tombstones prevent resurrection + prune >30d tombstones & deleted tasks
    let mut cache = CachedData::default();
    let list_id = cache.ensure_default_list();
    let ev_deleted = CalendarEvent {
        id: "ev-to-delete".into(),
        calendar_id: "local".into(),
        summary: "已删会议".into(),
        description: None,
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
    cache.events.push(ev_deleted.clone());
    assert!(cache.delete_calendar_event("ev-to-delete", false));
    assert!(cache.deleted_event_ids.contains_key("ev-to-delete"));
    // Insert an ancient 45-day-old tombstone that must be pruned
    cache
        .deleted_event_ids
        .insert("ev-ancient".into(), Utc::now() - Duration::days(45));
    let mut old_deleted_task = cache.add_task(
        list_id.clone(),
        "45天前删除的旧任务".into(),
        None,
        None,
        None,
        TaskPriority::Low,
        None,
        false,
    );
    old_deleted_task.deleted = true;
    old_deleted_task.updated_at = Utc::now() - Duration::days(45);
    if let Some(slot) = cache.tasks.iter_mut().find(|t| t.id == old_deleted_task.id) {
        *slot = old_deleted_task.clone();
    }

    let remote_with_resurrect = WebDavSnapshot {
        version: 1,
        updated_at: Utc::now(),
        task_lists: vec![],
        tasks: vec![],
        events: vec![ev_deleted],
        habits: vec![],
        deleted_event_ids: HashMap::new(),
    };
    let merged = merge_webdav_snapshot(&cache, &remote_with_resurrect);
    assert!(
        !merged.events.iter().any(|e| e.id == "ev-to-delete"),
        "Deleted event must not resurrect from remote snapshot"
    );
    assert!(merged.deleted_event_ids.contains_key("ev-to-delete"));
    assert!(!merged.deleted_event_ids.contains_key("ev-ancient"));
    assert!(!merged.tasks.iter().any(|t| t.id == old_deleted_task.id));

    // 4. P2.1: Postpone unfinished today tasks to tomorrow (completed tasks stay on today)
    let active_today = cache.add_task(
        list_id.clone(),
        "今天未完成任务".into(),
        None,
        Some(today),
        None,
        TaskPriority::High,
        None,
        false,
    );
    let done_today = cache.add_task(
        list_id.clone(),
        "今天已完成任务".into(),
        None,
        Some(today),
        None,
        TaskPriority::Medium,
        None,
        false,
    );
    assert!(cache.set_task_status(&done_today.id, TaskStatus::Completed, false).is_some());
    assert_eq!(cache.postpone_unfinished_today_to_tomorrow(today, false), 1);
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == active_today.id).unwrap().due_date,
        Some(tomorrow)
    );
    assert_eq!(
        cache.tasks.iter().find(|t| t.id == done_today.id).unwrap().due_date,
        Some(today)
    );

    // 5. P2.2: Single-file portable FullBackupSnapshot roundtrip (strips plaintext DAV secret)
    let habit = cache
        .add_habit("拉伸 10 分钟".into(), "#0EA5E9".into())
        .expect("habit created");
    let backup_json = export_full_backup_json(&cfg, &cache).expect("export backup");
    assert!(!backup_json.contains("super-secret-dav-pass"));
    let restored = parse_full_backup_json(&backup_json).expect("parse backup");
    assert_eq!(restored.config.window_backdrop, WindowBackdrop::Mica);
    assert_eq!(restored.config.task_group_mode, TaskGroupMode::Priority);
    assert!((restored.config.detail_drawer_width - 380.0).abs() < 0.01);
    assert_eq!(restored.cache.habits.len(), 1);
    assert!(restored.config.dav.password.is_empty());

    // 6. P2.3: Extended Local REST API & MCP JSON-RPC 2.0 (events, habits, weekly-report)
    let md = cache.export_weekly_markdown(today, true);
    let snap = Arc::new(RwLock::new(LocalApiSnapshot {
        version: "0.7.0".into(),
        task_lists: cache.task_lists.clone(),
        tasks: cache.tasks.clone(),
        events: cache.events.clone(),
        habits: cache.habits.clone(),
        weekly_markdown: md,
        pomodoro_running: false,
        pomodoro_remaining_secs: 1500,
        pomodoro_task_title: None,
    }));
    let (tx, rx) = std::sync::mpsc::channel();
    let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});

    let (st_habits, body_habits) = handle_http_request(
        "GET /api/v1/habits HTTP/1.1\r\nAuthorization: Bearer tok7\r\n\r\n",
        "tok7",
        &snap,
        &tx,
        &repaint,
    );
    assert_eq!(st_habits, "200 OK");
    assert!(body_habits.contains("拉伸 10 分钟"));

    let (st_report, body_report) = handle_http_request(
        "GET /api/v1/weekly-report HTTP/1.1\r\nAuthorization: Bearer tok7\r\n\r\n",
        "tok7",
        &snap,
        &tx,
        &repaint,
    );
    assert_eq!(st_report, "200 OK");
    assert!(body_report.contains("markdown"));

    let rest_add_ev = format!(
        "POST /api/v1/events HTTP/1.1\r\nAuthorization: Bearer tok7\r\n\r\n{{\"summary\":\"发布评审\",\"date\":\"{}\",\"start_time\":\"15:00\",\"end_time\":\"16:00\"}}",
        today.format("%Y-%m-%d")
    );
    let (st_ev, _) = handle_http_request(&rest_add_ev, "tok7", &snap, &tx, &repaint);
    assert_eq!(st_ev, "201 Created");
    match rx.try_recv().expect("REST add_event must enqueue command") {
        LocalApiCommand::AddEvent { summary, .. } => assert_eq!(summary, "发布评审"),
        other => panic!("unexpected command: {other:?}"),
    }

    let rest_toggle_h = format!(
        "POST /api/v1/habits/{}/toggle HTTP/1.1\r\nAuthorization: Bearer tok7\r\n\r\n{{}}",
        habit.id
    );
    let (st_th, _) = handle_http_request(&rest_toggle_h, "tok7", &snap, &tx, &repaint);
    assert_eq!(st_th, "200 OK");
    match rx.try_recv().expect("REST toggle_habit must enqueue command") {
        LocalApiCommand::ToggleHabit { habit_id, .. } => assert_eq!(habit_id, habit.id),
        other => panic!("unexpected command: {other:?}"),
    }

    let mcp_tools = "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok7\r\n\r\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{}}";
    let (st_list, body_list) = handle_http_request(mcp_tools, "tok7", &snap, &tx, &repaint);
    assert_eq!(st_list, "200 OK");
    for tool_name in [
        "list_events",
        "add_event",
        "list_habits",
        "toggle_habit",
        "get_weekly_report",
    ] {
        assert!(body_list.contains(tool_name), "MCP tools/list missing {tool_name}");
    }

    let mcp_add_ev = format!(
        "POST /mcp HTTP/1.1\r\nAuthorization: Bearer tok7\r\n\r\n{{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{{\"name\":\"add_event\",\"arguments\":{{\"summary\":\"MCP 日程\",\"date\":\"{}\"}}}}}}",
        today.format("%Y-%m-%d")
    );
    let (st_mev, _) = handle_http_request(&mcp_add_ev, "tok7", &snap, &tx, &repaint);
    assert_eq!(st_mev, "200 OK");
    match rx.try_recv().expect("MCP add_event must enqueue command") {
        LocalApiCommand::AddEvent { summary, .. } => assert_eq!(summary, "MCP 日程"),
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn e2e_v071_sync_migration_sha256_hotkeys_and_multiday_events() {
    use chrono::{Duration, Local};
    use deskdo::interop::{export_events_ics, import_events_ics};
    use deskdo::model::{CachedData, PendingOp, TaskPriority};
    use deskdo::platform::{
        global_hotkey_status, HOTKEY_STATUS_CONFLICT, HOTKEY_STATUS_INVALID, HOTKEY_STATUS_OK,
    };
    use deskdo::updater::extract_sha256_from_notes;

    let today = Local::now().date_naive();

    // 1. P0.3: extract_sha256_from_notes handles SHA-256 (hyphenated), SHA256:, and SHA 256
    let hex = "f196ff055209faa53f9fd92c37d69e263cadf0bef1a90e7ef3ac6fc50ff27d69";
    assert_eq!(
        extract_sha256_from_notes(&format!("### 校验信息 (SHA-256)\n```text\n{hex}  deskdo.exe\n```"))
            .as_deref(),
        Some(hex)
    );
    assert_eq!(
        extract_sha256_from_notes(&format!("SHA 256: {hex}")).as_deref(),
        Some(hex)
    );
    assert_eq!(
        extract_sha256_from_notes(&format!("SHA256: {hex}")).as_deref(),
        Some(hex)
    );

    // 2. P0.1: Offline local-only items migrate cleanly into pending_ops before Google sign-in
    let mut cache = CachedData::new_local_empty();
    let custom_list = cache.add_task_list("离线项目".into(), false);
    let parent = cache.add_task(
        custom_list.id.clone(),
        "离线父任务".into(),
        None,
        Some(today),
        None,
        TaskPriority::High,
        None,
        false,
    );
    let child = cache.add_task(
        custom_list.id.clone(),
        "离线子任务".into(),
        None,
        Some(today),
        None,
        TaskPriority::Medium,
        Some(parent.id.clone()),
        false,
    );
    let trip_end = today + Duration::days(2);
    let trip = cache.add_calendar_event_range(
        "local_calendar".into(),
        "上海出差 3 天".into(),
        Some("客户拜访".into()),
        today,
        Some(trip_end),
        None,
        None,
        true,
        false,
    );
    assert!(cache.pending_ops.is_empty());
    assert_eq!(cache.enqueue_unsynced_local_items_for_google(true), 4);
    // Re-running must be idempotent (0 duplicates queued)
    assert_eq!(cache.enqueue_unsynced_local_items_for_google(true), 0);
    // Verify parent task is queued before subtask and multi-day event preserves end_date
    let parent_idx = cache
        .pending_ops
        .iter()
        .position(|r| matches!(&r.op, PendingOp::CreateTask { local_id, .. } if local_id == &parent.id))
        .expect("parent CreateTask queued");
    let child_idx = cache
        .pending_ops
        .iter()
        .position(|r| matches!(&r.op, PendingOp::CreateTask { local_id, .. } if local_id == &child.id))
        .expect("child CreateTask queued");
    assert!(parent_idx < child_idx, "parent must be created before subtask");
    assert!(cache.pending_ops.iter().any(|r| matches!(
        &r.op,
        PendingOp::CreateCalendarEvent { local_id, end_date, .. }
            if local_id == &trip.id && *end_date == Some(trip_end)
    )));

    // 3. Feature B: Multi-day calendar event spans all days, updates end_date, and roundtrips via ICS
    assert!(trip.occurs_on(today));
    assert!(trip.occurs_on(today + Duration::days(1)));
    assert!(trip.occurs_on(trip_end));
    assert!(!trip.occurs_on(today + Duration::days(3)));

    let extended_end = today + Duration::days(4);
    assert!(cache.update_calendar_event_range(
        &trip.id,
        "上海出差 5 天".into(),
        Some("延长两天".into()),
        today,
        Some(extended_end),
        None,
        None,
        true,
        true,
    ));
    let updated_trip = cache.events.iter().find(|e| e.id == trip.id).unwrap();
    assert_eq!(updated_trip.end_date, extended_end);
    assert!(updated_trip.occurs_on(today + Duration::days(4)));
    assert!(cache.pending_ops.iter().any(|r| matches!(
        &r.op,
        PendingOp::UpdateCalendarEvent { event_id, end_date, .. }
            if event_id == &trip.id && *end_date == Some(extended_end)
    )));

    let ics = export_events_ics(&cache);
    let mut imported_cache = CachedData::new_local_empty();
    assert_eq!(import_events_ics(&mut imported_cache, &ics, false), 1);
    let reimported = &imported_cache.events[0];
    assert_eq!(reimported.start_date, today);
    assert_eq!(reimported.end_date, extended_end);
    assert!(reimported.all_day);

    // 4. Feature A: Global hotkey status API & constants are well-formed
    let (qa, tm, fl) = global_hotkey_status();
    assert!(qa <= HOTKEY_STATUS_INVALID);
    assert!(tm <= HOTKEY_STATUS_INVALID);
    assert!(fl <= HOTKEY_STATUS_INVALID);
    assert_ne!(HOTKEY_STATUS_OK, HOTKEY_STATUS_CONFLICT);
}

#[test]
fn e2e_v072_nlp_ranges_multiday_badges_and_taskbar_dirty_state() {
    use chrono::{NaiveDate, NaiveTime};
    use deskdo::model::CalendarEvent;
    use deskdo::nlp::parse_quick_add;
    use deskdo::platform::EmbeddedTaskbarState;

    let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();

    // 1. NLP 24h time range (`明天 14:00-16:00 架构评审`)
    let r1 = parse_quick_add("明天 14:00-16:00 架构评审", today);
    assert_eq!(r1.clean_title, "架构评审");
    assert_eq!(r1.due_date, NaiveDate::from_ymd_opt(2027, 1, 1));
    assert_eq!(r1.time, NaiveTime::from_hms_opt(14, 0, 0));
    assert_eq!(r1.end_time, NaiveTime::from_hms_opt(16, 0, 0));

    // 2. NLP Chinese colloquial time range (`下午2点到4点半 团队同步`)
    let r2 = parse_quick_add("下午2点到4点半 团队同步", today);
    assert_eq!(r2.clean_title, "团队同步");
    assert_eq!(r2.time, NaiveTime::from_hms_opt(14, 0, 0));
    assert_eq!(r2.end_time, NaiveTime::from_hms_opt(16, 30, 0));

    // 3. NLP English am/pm time range (`tomorrow 2pm-4pm Design Review`)
    let r3 = parse_quick_add("tomorrow 2pm-4pm Design Review", today);
    assert_eq!(r3.clean_title, "Design Review");
    assert_eq!(r3.due_date, NaiveDate::from_ymd_opt(2027, 1, 1));
    assert_eq!(r3.time, NaiveTime::from_hms_opt(14, 0, 0));
    assert_eq!(r3.end_time, NaiveTime::from_hms_opt(16, 0, 0));

    // 4. NLP Chinese date range (`1月3日到1月5日 上海出差` & `1/3-1/5 休假`)
    let r4 = parse_quick_add("1月3日到1月5日 上海出差", today);
    assert_eq!(r4.clean_title, "上海出差");
    assert_eq!(r4.due_date, NaiveDate::from_ymd_opt(2027, 1, 3));
    assert_eq!(r4.end_date, NaiveDate::from_ymd_opt(2027, 1, 5));

    let r5 = parse_quick_add("1/3-1/5 休假", today);
    assert_eq!(r5.clean_title, "休假");
    assert_eq!(r5.due_date, NaiveDate::from_ymd_opt(2027, 1, 3));
    assert_eq!(r5.end_date, NaiveDate::from_ymd_opt(2027, 1, 5));

    let r6 = parse_quick_add("2027-02-01~2027-02-03 年会", today);
    assert_eq!(r6.clean_title, "年会");
    assert_eq!(r6.due_date, NaiveDate::from_ymd_opt(2027, 2, 1));
    assert_eq!(r6.end_date, NaiveDate::from_ymd_opt(2027, 2, 3));

    // 5. Multi-day event span badge (`CalendarEvent::day_span_label`)
    let mut ev = CalendarEvent {
        id: "ev-span".into(),
        calendar_id: "primary".into(),
        summary: "上海出差".into(),
        description: None,
        location: None,
        html_link: None,
        color_hex: "#10B981".into(),
        all_day: true,
        start_date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
        end_date: NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(),
        start_time: None,
        end_time: None,
        start_rfc3339: None,
        end_rfc3339: None,
    };
    assert_eq!(
        ev.day_span_label(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(), true)
            .as_deref(),
        Some("12/31–01/02 · 第1/3天")
    );
    assert_eq!(
        ev.day_span_label(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(), true)
            .as_deref(),
        Some("12/31–01/02 · 第2/3天")
    );
    assert_eq!(
        ev.day_span_label(NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(), false)
            .as_deref(),
        Some("12/31–01/02 · Day 3/3")
    );
    ev.end_date = ev.start_date;
    assert_eq!(ev.day_span_label(ev.start_date, true), None);

    // 6. EmbeddedTaskbarState structural equality powers zero-waste GDI dirty check
    let st_a = EmbeddedTaskbarState {
        enabled: true,
        dock_left: true,
        offset_x: 0,
        is_dark: true,
        is_zh: true,
        dot_rgb: (16, 185, 129),
        text: "晴 22°C".into(),
        bg_rgb: (30, 34, 42),
        border_rgb: (50, 56, 68),
        text_rgb: (240, 244, 248),
    };
    let mut st_b = st_a.clone();
    assert_eq!(st_a, st_b);
    st_b.text = "专注 24:59".into();
    assert_ne!(st_a, st_b);
}

#[test]
fn e2e_v073_sync_interval_migration_midnight_clamp_and_theme_contrast() {
    use deskdo::config::{AccentPreset, AppConfig, ThemePreset};
    use deskdo::model::CalendarEvent;
    use deskdo::theme::Palette;

    // 1. Fresh config defaults to 30 minutes (1800s) and is already marked migrated
    let fresh = AppConfig::default();
    assert_eq!(fresh.auto_sync_interval_secs, 1800);
    assert!(fresh.sync_interval_v073_migrated);

    // 2. Legacy v0.7.2 config.json using old 300s default migrates once to 1800s
    let dir = std::env::temp_dir().join(format!("deskdo-v073-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).unwrap();
    let legacy_json = r#"{"auto_sync_interval_secs": 300}"#;
    std::fs::write(store.config_path(), legacy_json).unwrap();
    let mut loaded = store.load_config();
    assert_eq!(loaded.auto_sync_interval_secs, 1800);
    assert!(loaded.sync_interval_v073_migrated);

    // 3. After migration, if a user explicitly chooses 5 min (300s), subsequent reloads keep 300s
    loaded.auto_sync_interval_secs = 300;
    store.save_config(&loaded).unwrap();
    let reloaded = store.load_config();
    assert_eq!(reloaded.auto_sync_interval_secs, 300);
    assert!(reloaded.sync_interval_v073_migrated);

    // 4. Legacy config with a custom interval (e.g. 600s = 10 min) is preserved untouched
    std::fs::write(store.config_path(), r#"{"auto_sync_interval_secs": 600}"#).unwrap();
    let custom = store.load_config();
    assert_eq!(custom.auto_sync_interval_secs, 600);
    assert!(custom.sync_interval_v073_migrated);
    let _ = std::fs::remove_dir_all(&dir);

    // 5. Midnight-safe single-day end-time clamping (23:30 + 60m -> 23:59, never 00:30!)
    assert_eq!(
        CalendarEvent::clamp_single_day_end_time(
            NaiveTime::from_hms_opt(14, 15, 0).unwrap(),
            60,
        ),
        NaiveTime::from_hms_opt(15, 15, 0).unwrap()
    );
    assert_eq!(
        CalendarEvent::clamp_single_day_end_time(
            NaiveTime::from_hms_opt(23, 30, 0).unwrap(),
            60,
        ),
        NaiveTime::from_hms_opt(23, 59, 0).unwrap()
    );
    assert_eq!(
        CalendarEvent::clamp_single_day_end_time(
            NaiveTime::from_hms_opt(23, 55, 0).unwrap(),
            45,
        ),
        NaiveTime::from_hms_opt(23, 59, 0).unwrap()
    );

    // 6. Theme-aware sky/amber/emerald colors are darker on Light/Paper for crisp contrast
    let dark = Palette::from_config(ThemePreset::Dark, AccentPreset::Emerald);
    let light = Palette::from_config(ThemePreset::Light, AccentPreset::Emerald);
    let paper = Palette::from_config(ThemePreset::Paper, AccentPreset::Emerald);
    assert!(light.sky().b() < dark.sky().b());
    assert!(light.amber().g() < dark.amber().g());
    assert!(light.emerald().g() < dark.emerald().g());
    assert_eq!(light.sky(), paper.sky());
    assert_eq!(light.amber(), paper.amber());
}

#[test]
fn e2e_v074_sync_retry_backoff_proxy_candidates_and_drawer_autosave() {
    use deskdo::google::sync::next_pending_op_retry_delay_secs;
    use deskdo::model::{CachedData, TaskList, TaskPriority, TaskQuadrant, TaskRecurrence};
    use deskdo::ui::{
        apply_event_draft_if_dirty, apply_task_draft_if_dirty, EventEditDraft, TaskEditDraft,
    };
    use deskdo::updater::{build_update_proxy_candidates, DEFAULT_GITHUB_PROXY};

    // 1. Short-backoff automatic retry schedule for failed pending_ops: 30s -> 120s -> 300s -> stop
    assert_eq!(next_pending_op_retry_delay_secs(0), Some(30));
    assert_eq!(next_pending_op_retry_delay_secs(1), Some(120));
    assert_eq!(next_pending_op_retry_delay_secs(2), Some(300));
    assert_eq!(next_pending_op_retry_delay_secs(3), None);
    assert_eq!(next_pending_op_retry_delay_secs(10), None);

    // 2. Update check multi-proxy failover candidates (custom -> fallback mirrors, deduped)
    let custom = build_update_proxy_candidates("https://custom.gh.example/");
    assert_eq!(custom.first().map(String::as_str), Some("https://custom.gh.example/"));
    assert!(custom.iter().any(|p| p == DEFAULT_GITHUB_PROXY));
    assert!(custom.len() >= 3);

    let default_list = build_update_proxy_candidates(DEFAULT_GITHUB_PROXY);
    assert_eq!(default_list.first().map(String::as_str), Some(DEFAULT_GITHUB_PROXY));
    assert_eq!(
        default_list.iter().filter(|p| p.as_str() == DEFAULT_GITHUB_PROXY).count(),
        1,
        "default proxy must not be duplicated"
    );
    assert!(build_update_proxy_candidates("").is_empty());

    // 3. Task Detail Drawer auto-save dirty check: clean inspection MUST NOT mutate or enqueue sync
    let mut cache = CachedData::new_local_empty();
    cache.task_lists.push(TaskList {
        id: "list-work".into(),
        title: "工作".into(),
        updated: None,
        is_local_only: false,
    });
    let default_list_id = cache.task_lists[0].id.clone();
    let d1 = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let t = cache.add_task_in_quadrant(
        default_list_id.clone(),
        "整理季度路线图".into(),
        Some("原始备注".into()),
        Some(d1),
        NaiveTime::from_hms_opt(10, 0, 0),
        TaskPriority::Medium,
        TaskQuadrant::Q2NotUrgentImportant,
        None,
        false,
    );
    let clean_draft = TaskEditDraft::from_task(&t);
    assert!(
        !apply_task_draft_if_dirty(&mut cache, &clean_draft, true),
        "closing untouched Task Drawer must not trigger mutation or sync"
    );
    assert!(cache.pending_ops.is_empty());

    // Modifying task fields + moving list + recurrence + estimate auto-saves cleanly
    let mut dirty_draft = clean_draft;
    dirty_draft.title = "整理 Q1 产品路线图".into();
    dirty_draft.notes = "补充风险项".into();
    dirty_draft.due_text = "invalid-partial-date".into(); // must preserve original valid d1!
    dirty_draft.priority = TaskPriority::High;
    dirty_draft.recurrence = TaskRecurrence::Weekly;
    dirty_draft.estimate_minutes = Some(45);
    dirty_draft.list_id = "list-work".into();
    assert!(apply_task_draft_if_dirty(&mut cache, &dirty_draft, true));
    let updated = cache.tasks.iter().find(|x| x.id == t.id).unwrap();
    assert_eq!(updated.title, "整理 Q1 产品路线图");
    assert_eq!(updated.due_date, Some(d1), "invalid partial text must not wipe existing date");
    assert_eq!(updated.priority, TaskPriority::High);
    assert_eq!(updated.recurrence, TaskRecurrence::Weekly);
    assert_eq!(updated.estimate_minutes, Some(45));
    assert_eq!(updated.list_id, "list-work");
    assert!(!cache.pending_ops.is_empty());

    // 4. Event Detail Drawer auto-save dirty check (both all-day & timed)
    cache.pending_ops.clear();
    let ev_all_day = cache.add_calendar_event(
        "local_calendar".into(),
        "元旦假期".into(),
        None,
        d1,
        None,
        None,
        true,
        false,
    );
    let clean_ev_draft = EventEditDraft::from_event(&ev_all_day);
    assert!(
        !apply_event_draft_if_dirty(&mut cache, &clean_ev_draft, true),
        "closing untouched all-day Event Drawer must not trigger mutation"
    );
    assert!(cache.pending_ops.is_empty());

    let mut dirty_ev_draft = clean_ev_draft;
    dirty_ev_draft.summary = "元旦三天假期".into();
    dirty_ev_draft.end_date_text = "2027-01-02".into();
    assert!(apply_event_draft_if_dirty(&mut cache, &dirty_ev_draft, true));
    let updated_ev = cache.events.iter().find(|e| e.id == ev_all_day.id).unwrap();
    assert_eq!(updated_ev.summary, "元旦三天假期");
    assert_eq!(
        updated_ev.end_date,
        NaiveDate::from_ymd_opt(2027, 1, 2).unwrap()
    );
    assert!(!cache.pending_ops.is_empty());
}

#[test]
fn e2e_v080_google_mirror_and_bidirectional_caldav_lifecycle() {
    use deskdo::config::AppConfig;
    use deskdo::dav::{
        extract_caldav_resources, friendly_caldav_http_error, resolve_caldav_href,
        CALDAV_CALENDAR_ID,
    };
    use deskdo::google::auth::resolve_google_endpoints;
    use deskdo::interop::format_single_event_ics;
    use deskdo::model::CachedData;
    use deskdo::ui::{apply_event_draft_if_dirty, EventEditDraft};

    // 1. Google personal reverse-proxy mirror endpoint resolution
    assert!(resolve_google_endpoints("").is_none());
    assert!(resolve_google_endpoints("   ").is_none());
    let (tok, tasks, cal) =
        resolve_google_endpoints("gapi.my-domain.com/").expect("bare domain resolves");
    assert_eq!(tok, "https://gapi.my-domain.com/oauth2/token");
    assert_eq!(tasks, "https://gapi.my-domain.com/tasks/v1");
    assert_eq!(cal, "https://gapi.my-domain.com/calendar/v3");

    let (tok2, _, _) =
        resolve_google_endpoints("https://worker.example.org///").expect("https trims slash");
    assert_eq!(tok2, "https://worker.example.org/oauth2/token");

    // 2. AppConfig persists google_api_mirror_url cleanly
    let dir = std::env::temp_dir().join(format!("deskdo-v080-{}", Uuid::new_v4()));
    let store = LocalStore::new(dir.clone()).unwrap();
    let cfg = AppConfig {
        google_api_mirror_url: "https://gapi.my-domain.com".into(),
        ..Default::default()
    };
    store.save_config(&cfg).unwrap();
    let reloaded = store.load_config();
    assert_eq!(reloaded.google_api_mirror_url, "https://gapi.my-domain.com");
    let _ = std::fs::remove_dir_all(&dir);

    // 3. CalDAV XML parser extracts href, ETag, and unescaped calendar-data accurately
    let sample_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav">
  <d:response>
    <d:href>/remote.php/dav/calendars/alice/personal/ev-uuid-1.ics</d:href>
    <d:propstat>
      <d:prop>
        <d:getetag>&quot;etag-abc-123&quot;</d:getetag>
        <cal:calendar-data>BEGIN:VCALENDAR
BEGIN:VEVENT
UID:remote-uid-99@icloud.com
DTSTART:20261231T060000Z
DTEND:20261231T070000Z
SUMMARY:Sync Review &amp; Plan
END:VEVENT
END:VCALENDAR</cal:calendar-data>
      </d:prop>
    </d:propstat>
  </d:response>
</d:multistatus>"#;
    let res = extract_caldav_resources(sample_xml);
    assert_eq!(res.len(), 1);
    assert_eq!(res[0].href, "/remote.php/dav/calendars/alice/personal/ev-uuid-1.ics");
    assert_eq!(res[0].etag.as_deref(), Some("\"etag-abc-123\""));
    assert!(res[0].ics.contains("SUMMARY:Sync Review & Plan"));

    // 4. CalDAV href resolution (absolute, root-relative with port, filename)
    assert_eq!(
        resolve_caldav_href(
            "https://nas.example.com:5006/caldav/alice/home/",
            "/caldav/alice/home/item1.ics"
        ),
        "https://nas.example.com:5006/caldav/alice/home/item1.ics"
    );
    assert_eq!(
        resolve_caldav_href(
            "https://cloud.example.com/dav/personal/",
            "item2.ics"
        ),
        "https://cloud.example.com/dav/personal/item2.ics"
    );
    assert!(friendly_caldav_http_error(401, "https://caldav.icloud.com/").contains("应用专用密码"));

    // 5. ICS UID preservation & UTC Z timestamp formatting (no duplicate @deskdo, no floating-time drift)
    let mut cache = CachedData::new_local_empty();
    let d1 = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let created = cache.add_calendar_event(
        CALDAV_CALENDAR_ID.to_string(),
        "团队同步会".into(),
        Some("讨论 v0.8.0".into()),
        d1,
        NaiveTime::from_hms_opt(14, 0, 0),
        NaiveTime::from_hms_opt(15, 0, 0),
        false,
        true,
    );
    assert!(created.id.starts_with("caldav-") && created.id.ends_with("@deskdo"));
    assert!(cache.caldav_dirty_ids.contains(&created.id));
    assert!(
        cache.pending_ops.is_empty(),
        "CalDAV events must NEVER pollute Google pending_ops"
    );
    let ics_out = format_single_event_ics(&created);
    assert!(
        ics_out.contains(&format!("UID:{}\r\n", created.id)),
        "UID with @ must be preserved verbatim without appending a second @deskdo"
    );
    assert!(
        ics_out.contains("DTSTART:") && ics_out.contains("Z\r\n"),
        "Timed VEVENT must emit UTC Z timestamps for cross-device timezone fidelity"
    );

    // 6. Remote CalDAV event edit via drawer marks dirty (0 Google ops) and delete queues exact href
    let mut remote_ev = created.clone();
    remote_ev.id = "remote-uid-99@icloud.com".into();
    cache.events.push(remote_ev.clone());
    cache.caldav_meta.insert(
        remote_ev.id.clone(),
        ("/calendars/alice/remote-99.ics".into(), Some("\"etag-1\"".into())),
    );
    let mut draft = EventEditDraft::from_event(&remote_ev);
    draft.summary = "已修改的远端 CalDAV 日程".into();
    assert!(apply_event_draft_if_dirty(&mut cache, &draft, true));
    assert!(cache.caldav_dirty_ids.contains("remote-uid-99@icloud.com"));
    assert!(cache.pending_ops.is_empty());

    assert!(cache.delete_calendar_event("remote-uid-99@icloud.com", true));
    assert!(!cache.caldav_dirty_ids.contains("remote-uid-99@icloud.com"));
    assert_eq!(
        cache
            .caldav_pending_deletes
            .get("remote-uid-99@icloud.com")
            .map(String::as_str),
        Some("/calendars/alice/remote-99.ics")
    );
    assert!(cache.pending_ops.is_empty());

    // Deleting an unpushed local CalDAV event (no remote meta) leaves pending_deletes clean
    assert!(cache.delete_calendar_event(&created.id, true));
    assert!(!cache.caldav_pending_deletes.contains_key(&created.id));
    assert_eq!(cache.enqueue_unsynced_local_items_for_google(true), 0);
}

#[test]
fn e2e_v081_caldav_uid_discovery_socks_and_backup_hardening() {
    use deskdo::config::AppConfig;
    use deskdo::dav::{
        build_caldav_report_body, extract_first_vevent_calendar_href, extract_xml_href_inside,
        looks_like_caldav_root_url, CALDAV_CALENDAR_ID,
    };
    use deskdo::google::sync::{is_unsupported_socks_proxy, resolve_effective_proxy};
    use deskdo::interop::{export_full_backup_json, parse_full_backup_json};
    use deskdo::model::ics::{is_rrule_expanded_event_id, parse_ics_events_with_anchor};
    use deskdo::model::CachedData;

    let anchor = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();

    // 1. CalDAV parser MUST preserve raw UID (no `ics:` prefix) for single events, while
    //    keeping `ics:` prefix for read-only ICS feeds AND flagging RRULE-expanded CalDAV events
    let single_ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:caldav-abc123@deskdo\r\nDTSTART;VALUE=DATE:20270105\r\nDTEND;VALUE=DATE:20270106\r\nSUMMARY:单次 CalDAV 日程\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let caldav_evs = parse_ics_events_with_anchor(single_ics, CALDAV_CALENDAR_ID, "#8B5CF6", anchor);
    assert_eq!(caldav_evs.len(), 1);
    assert_eq!(caldav_evs[0].id, "caldav-abc123@deskdo");
    assert!(!caldav_evs[0].id.starts_with("ics:"));
    assert!(!is_rrule_expanded_event_id(&caldav_evs[0].id));

    let readonly_ics_evs = parse_ics_events_with_anchor(single_ics, "ics:work", "#0078D4", anchor);
    assert_eq!(readonly_ics_evs.len(), 1);
    assert_eq!(readonly_ics_evs[0].id, "ics:ics:work:caldav-abc123@deskdo");

    let rrule_ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:weekly-standup@icloud.com\r\nDTSTART;VALUE=DATE:20261231\r\nDTEND;VALUE=DATE:20270101\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nSUMMARY:周例会\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let rrule_evs = parse_ics_events_with_anchor(rrule_ics, CALDAV_CALENDAR_ID, "#8B5CF6", anchor);
    assert_eq!(rrule_evs.len(), 3);
    for ev in &rrule_evs {
        assert!(ev.id.starts_with("weekly-standup@icloud.com#"));
        assert!(
            is_rrule_expanded_event_id(&ev.id),
            "RRULE-expanded CalDAV instance must be flagged read-only: {}",
            ev.id
        );
    }

    // 2. CalDAV 3-step PROPFIND XML discovery helpers
    assert!(looks_like_caldav_root_url("https://caldav.icloud.com/"));
    assert!(looks_like_caldav_root_url("https://nas.local/remote.php/dav/"));
    assert!(!looks_like_caldav_root_url(
        "https://nas.local/remote.php/dav/calendars/alice/personal/"
    ));

    let step1_xml = r#"<d:multistatus xmlns:d="DAV:">
      <d:response>
        <d:href>/</d:href>
        <d:propstat><d:prop>
          <d:current-user-principal><d:href>/123456/principal/</d:href></d:current-user-principal>
        </d:prop></d:propstat>
      </d:response>
    </d:multistatus>"#;
    assert_eq!(
        extract_xml_href_inside(step1_xml, "current-user-principal").as_deref(),
        Some("/123456/principal/")
    );

    let step3_xml = r#"<D:multistatus xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
      <D:response>
        <D:href>/123456/calendars/reminders/</D:href>
        <D:propstat><D:prop>
          <D:resourcetype><D:collection/><C:calendar/></D:resourcetype>
          <C:supported-calendar-component-set><C:comp name="VTODO"/></C:supported-calendar-component-set>
        </D:prop></D:propstat>
      </D:response>
      <D:response>
        <D:href>/123456/calendars/inbox/</D:href>
        <D:propstat><D:prop>
          <D:resourcetype><D:collection/><C:calendar/><C:schedule-inbox/></D:resourcetype>
        </D:prop></D:propstat>
      </D:response>
      <D:response>
        <D:href>/123456/calendars/home/</D:href>
        <D:propstat><D:prop>
          <D:resourcetype><D:collection/><C:calendar/></D:resourcetype>
          <C:supported-calendar-component-set><C:comp name="VEVENT"/></C:supported-calendar-component-set>
        </D:prop></D:propstat>
      </D:response>
    </D:multistatus>"#;
    assert_eq!(
        extract_first_vevent_calendar_href(
            step3_xml,
            "https://p42-caldav.icloud.com/123456/calendars/"
        )
        .as_deref(),
        Some("https://p42-caldav.icloud.com/123456/calendars/home/")
    );

    // 3. CalDAV REPORT time-range query bounds (-90d .. +365d)
    let now_utc = chrono::DateTime::parse_from_rfc3339("2026-12-31T12:00:00Z")
        .unwrap()
        .with_timezone(&chrono::Utc);
    let report = build_caldav_report_body(now_utc);
    assert!(report.contains(r#"<C:time-range start="20261002T000000Z" end="20271231T235959Z"/>"#));

    // 4. SOCKS manual proxy detection & filtering
    assert!(is_unsupported_socks_proxy("socks5://127.0.0.1:7891"));
    assert!(is_unsupported_socks_proxy("SOCKS5H://127.0.0.1:1080"));
    assert!(is_unsupported_socks_proxy("socks=127.0.0.1:1080"));
    assert!(!is_unsupported_socks_proxy("http://127.0.0.1:7890"));
    assert_eq!(
        resolve_effective_proxy("127.0.0.1:7890").as_deref(),
        Some("http://127.0.0.1:7890")
    );
    assert_ne!(
        resolve_effective_proxy("socks5://127.0.0.1:7891").as_deref(),
        Some("socks5://127.0.0.1:7891")
    );

    // 5. Full backup roundtrip + legacy string-versioned backup compatibility + default_calendar_id persistence
    let mut cfg = AppConfig {
        default_calendar_id: CALDAV_CALENDAR_ID.to_string(),
        ..AppConfig::default()
    };
    cfg.dav.password = "super-secret-app-password".to_string();
    let cache = CachedData::new_local_empty();
    let exported = export_full_backup_json(&cfg, &cache).expect("export backup");
    assert!(
        !exported.contains("super-secret-app-password"),
        "backup JSON must NEVER serialize dav.password"
    );
    let parsed = parse_full_backup_json(&exported).expect("parse modern backup");
    assert_eq!(parsed.config.default_calendar_id, CALDAV_CALENDAR_ID);
    assert!(parsed.config.dav.password.is_empty());

    let legacy_json = serde_json::json!({
        "version": "0.8.0",
        "exported_at": "2026-12-31T00:00:00Z",
        "config": &cfg,
        "cache": &cache,
    })
    .to_string();
    let parsed_legacy = parse_full_backup_json(&legacy_json).expect("parse legacy backup");
    assert_eq!(parsed_legacy.config.default_calendar_id, CALDAV_CALENDAR_ID);
}

#[test]
fn e2e_v082_event_undo_drag_reschedule_duplicate_and_caldav_multi_calendar() {
    use deskdo::dav::{extract_vevent_calendars, CALDAV_CALENDAR_ID};
    use deskdo::model::{CachedData, CalendarEvent, PendingOp};

    let mut cache = CachedData::new_local_empty();
    let d1 = NaiveDate::from_ymd_opt(2027, 1, 10).unwrap();
    let d3 = NaiveDate::from_ymd_opt(2027, 1, 12).unwrap();
    let target = NaiveDate::from_ymd_opt(2027, 1, 20).unwrap();

    // 1. Multi-day Google event drag-reschedule preserves span (3 days) & queues UpdateCalendarEvent
    let g_ev = cache.add_calendar_event_range(
        "primary".into(),
        "产品峰会".into(),
        Some("https://meet.google.com/abc-defg-hij".into()),
        d1,
        Some(d3),
        NaiveTime::from_hms_opt(9, 0, 0),
        NaiveTime::from_hms_opt(18, 0, 0),
        false,
        true,
    );
    cache.pending_ops.clear();
    let moved_cal = cache
        .reschedule_calendar_event_to_date(&g_ev.id, target, true)
        .expect("google event rescheduled");
    assert_eq!(moved_cal, "primary");
    let moved = cache.events.iter().find(|e| e.id == g_ev.id).unwrap();
    assert_eq!(moved.start_date, target);
    assert_eq!(moved.end_date, NaiveDate::from_ymd_opt(2027, 1, 22).unwrap());
    assert!(cache
        .pending_ops
        .iter()
        .any(|r| matches!(&r.op, PendingOp::UpdateCalendarEvent { event_id, .. } if event_id == &g_ev.id)));

    // 2. Duplicate event preserves dates, times, and calendar source
    let dup = cache
        .duplicate_calendar_event(&g_ev.id, true)
        .expect("event duplicated");
    assert_ne!(dup.id, g_ev.id);
    assert_eq!(dup.summary, "产品峰会");
    assert_eq!(dup.start_date, target);
    assert_eq!(dup.end_date, NaiveDate::from_ymd_opt(2027, 1, 22).unwrap());

    // 3. Undoable delete for Google event cancels queued DeleteCalendarEvent & removes tombstone
    cache.pending_ops.clear();
    let (removed_g, meta_g, dirty_g) = cache
        .delete_calendar_event_for_undo(&g_ev.id, true)
        .expect("delete for undo");
    assert!(!cache.events.iter().any(|e| e.id == g_ev.id));
    assert!(cache.deleted_event_ids.contains_key(&g_ev.id));
    assert_eq!(cache.pending_ops.len(), 1);
    let restored_cal = cache.undo_delete_calendar_event(removed_g, meta_g, dirty_g, true);
    assert_eq!(restored_cal, "primary");
    assert!(cache.events.iter().any(|e| e.id == g_ev.id));
    assert!(!cache.deleted_event_ids.contains_key(&g_ev.id));
    assert!(
        cache.pending_ops.is_empty(),
        "undoing before sync should cleanly cancel queued DeleteCalendarEvent"
    );

    // 4. CalDAV single event reschedule + undoable delete restores href/etag & clears pending delete
    let dav_ev = CalendarEvent {
        id: "caldav-uid-77@icloud.com".into(),
        calendar_id: CALDAV_CALENDAR_ID.into(),
        summary: "家庭聚餐".into(),
        description: None,
        location: None,
        html_link: None,
        color_hex: "#8B5CF6".into(),
        all_day: true,
        start_date: d1,
        end_date: d1,
        start_time: None,
        end_time: None,
        start_rfc3339: None,
        end_rfc3339: None,
    };
    cache.events.push(dav_ev.clone());
    cache.caldav_meta.insert(
        dav_ev.id.clone(),
        ("/calendars/u/home/77.ics".into(), Some("\"e-77\"".into())),
    );
    assert_eq!(
        cache
            .reschedule_calendar_event_to_date(&dav_ev.id, target, true)
            .as_deref(),
        Some(CALDAV_CALENDAR_ID)
    );
    assert!(cache.caldav_dirty_ids.contains(&dav_ev.id));
    assert!(cache.pending_ops.is_empty());

    let (removed_d, meta_d, dirty_d) = cache
        .delete_calendar_event_for_undo(&dav_ev.id, true)
        .expect("caldav delete for undo");
    assert!(cache.caldav_pending_deletes.contains_key(&dav_ev.id));
    assert!(!cache.caldav_meta.contains_key(&dav_ev.id));
    cache.undo_delete_calendar_event(removed_d, meta_d, dirty_d, true);
    assert!(!cache.caldav_pending_deletes.contains_key(&dav_ev.id));
    assert_eq!(
        cache.caldav_meta.get(&dav_ev.id).map(|(h, _)| h.as_str()),
        Some("/calendars/u/home/77.ics")
    );
    assert!(cache.caldav_dirty_ids.contains(&dav_ev.id));

    // 5. Read-only ICS and RRULE-expanded CalDAV events MUST refuse reschedule
    let rrule_ev = CalendarEvent {
        id: "weekly-99@icloud.com#20270110".into(),
        calendar_id: CALDAV_CALENDAR_ID.into(),
        ..dav_ev.clone()
    };
    cache.events.push(rrule_ev.clone());
    assert!(cache
        .reschedule_calendar_event_to_date(&rrule_ev.id, target, true)
        .is_none());

    // 6. Multi-calendar CalDAV PROPFIND discovery extracts ALL VEVENT calendars with display names
    let xml = r#"<D:multistatus xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
      <D:response>
        <D:href>/u/calendars/reminders/</D:href>
        <D:propstat><D:prop>
          <D:displayname>提醒事项</D:displayname>
          <D:resourcetype><D:collection/><C:calendar/></D:resourcetype>
          <C:supported-calendar-component-set><C:comp name="VTODO"/></C:supported-calendar-component-set>
        </D:prop></D:propstat>
      </D:response>
      <D:response>
        <D:href>/u/calendars/work/</D:href>
        <D:propstat><D:prop>
          <D:displayname>工作日程</D:displayname>
          <D:resourcetype><D:collection/><C:calendar/></D:resourcetype>
          <C:supported-calendar-component-set><C:comp name="VEVENT"/></C:supported-calendar-component-set>
        </D:prop></D:propstat>
      </D:response>
      <D:response>
        <D:href>/u/calendars/personal/</D:href>
        <D:propstat><D:prop>
          <D:displayname>个人日历</D:displayname>
          <D:resourcetype><D:collection/><C:calendar/></D:resourcetype>
          <C:supported-calendar-component-set><C:comp name="VEVENT"/></C:supported-calendar-component-set>
        </D:prop></D:propstat>
      </D:response>
    </D:multistatus>"#;
    let discovered = extract_vevent_calendars(xml, "https://caldav.example.com/u/calendars/");
    assert_eq!(discovered.len(), 2);
    assert_eq!(discovered[0].display_name, "工作日程");
    assert_eq!(discovered[0].url, "https://caldav.example.com/u/calendars/work/");
    assert_eq!(discovered[1].display_name, "个人日历");
    assert_eq!(
        discovered[1].url,
        "https://caldav.example.com/u/calendars/personal/"
    );
}







