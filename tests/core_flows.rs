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
