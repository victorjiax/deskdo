use super::*;

pub(super) fn filtered_tasks(app: &DeskDoApp, today: NaiveDate) -> Vec<&TaskItem> {
    let tomorrow = today + Duration::days(1);
    let q = app.search_query.trim().to_lowercase();
    let show_completed = app.config.show_completed_tasks;
    let filter = &app.sidebar_filter;

    app.cache.sorted_tasks_by(app.task_sort_mode, |t| {
        let matches_view = match filter {
            SidebarFilter::Today => {
                !t.deleted && (show_completed || !t.is_completed()) && t.due_date == Some(today)
            }
            SidebarFilter::Tomorrow => {
                !t.deleted
                    && (show_completed || !t.is_completed())
                    && t.due_date == Some(tomorrow)
            }
            SidebarFilter::Overdue => t.is_overdue(today),
            SidebarFilter::AllTasks => !t.deleted && (show_completed || !t.is_completed()),
            SidebarFilter::Archive => t.deleted || t.is_completed(),
            SidebarFilter::List(id) => {
                !t.deleted && (show_completed || !t.is_completed()) && &t.list_id == id
            }
        };
        if !matches_view {
            return false;
        }
        if q.is_empty() {
            return true;
        }
        t.title.to_lowercase().contains(&q)
            || t.notes
                .as_deref()
                .is_some_and(|n| n.to_lowercase().contains(&q))
    })
}

pub(super) fn render_list_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let heading = match &app.sidebar_filter {
        SidebarFilter::Today => i18n.today().to_string(),
        SidebarFilter::Tomorrow => i18n.tomorrow().to_string(),
        SidebarFilter::Overdue => i18n.overdue().to_string(),
        SidebarFilter::AllTasks => i18n.all_tasks().to_string(),
        SidebarFilter::Archive => i18n.archive().to_string(),
        SidebarFilter::List(id) => app
            .cache
            .task_lists
            .iter()
            .find(|l| &l.id == id)
            .map(|l| l.title.clone())
            .unwrap_or_else(|| "List".to_string()),
    };

    let all_items: Vec<TaskItem> = filtered_tasks(app, today).into_iter().cloned().collect();
    let all_overdue_in_today: Vec<TaskItem> = if app.sidebar_filter == SidebarFilter::Today {
        let q = app.search_query.trim().to_lowercase();
        app.cache
            .sorted_tasks_by(app.task_sort_mode, |t| {
                t.is_overdue(today)
                    && (q.is_empty()
                        || t.title.to_lowercase().contains(&q)
                        || t.notes
                            .as_deref()
                            .is_some_and(|n| n.to_lowercase().contains(&q)))
            })
            .into_iter()
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    // Auto-extract unique `#tags` from visible tasks in this view
    let mut tag_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for t in all_items.iter().chain(all_overdue_in_today.iter()) {
        for tag in t.extract_tags() {
            *tag_counts.entry(tag).or_insert(0) += 1;
        }
    }
    if let Some(ref active_tag) = app.selected_tag_filter {
        if !tag_counts.contains_key(active_tag) {
            app.selected_tag_filter = None;
        }
    }
    let tag_filter = app.selected_tag_filter.clone();
    let matches_tag = |t: &TaskItem| -> bool {
        match tag_filter.as_deref() {
            None => true,
            Some(tf) => t.extract_tags().iter().any(|tg| tg == tf),
        }
    };
    let items: Vec<TaskItem> = all_items.into_iter().filter(&matches_tag).collect();
    let overdue_in_today: Vec<TaskItem> = all_overdue_in_today
        .into_iter()
        .filter(&matches_tag)
        .collect();

    // Hide subtasks from top-level if their parent is also visible in this view
    let mut visible_ids: std::collections::HashSet<&str> =
        items.iter().map(|t| t.id.as_str()).collect();
    for t in &overdue_in_today {
        visible_ids.insert(t.id.as_str());
    }
    let top_items: Vec<TaskItem> = items
        .iter()
        .filter(|t| {
            t.parent_id
                .as_deref()
                .is_none_or(|pid| !visible_ids.contains(pid))
        })
        .cloned()
        .collect();
    let top_overdue: Vec<TaskItem> = overdue_in_today
        .iter()
        .filter(|t| {
            t.parent_id
                .as_deref()
                .is_none_or(|pid| !visible_ids.contains(pid))
        })
        .cloned()
        .collect();
    let total_visible = top_items.len() + top_overdue.len();

    // Precompute summary metrics (including total estimate & focused minutes)
    let total_est_mins: u32 = top_overdue
        .iter()
        .chain(top_items.iter())
        .filter(|t| t.is_active())
        .filter_map(|t| t.estimate_minutes)
        .sum();
    let total_spent_mins: u32 = top_overdue
        .iter()
        .chain(top_items.iter())
        .map(|t| t.focused_minutes)
        .sum();

    // Pure keyboard flow when no text box or modal has focus (↑/↓ move, Space done, Enter open, P pin, F focus, Delete undoable)
    let modal_open = app.quick_add.open
        || app.show_settings
        || app.command_palette_open
        || app.pomodoro_modal != PomodoroModalMode::Closed;
    if !modal_open && !ui.ctx().wants_keyboard_input() && total_visible > 0 {
        let ordered: Vec<&TaskItem> = top_overdue.iter().chain(top_items.iter()).collect();
        let cur_idx = app
            .list_focused_task_id
            .as_deref()
            .and_then(|fid| ordered.iter().position(|t| t.id == fid));
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
            let next_i = match cur_idx {
                Some(i) => (i + 1).min(ordered.len() - 1),
                None => 0,
            };
            app.list_focused_task_id = Some(ordered[next_i].id.clone());
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
            let next_i = match cur_idx {
                Some(i) => i.saturating_sub(1),
                None => ordered.len().saturating_sub(1),
            };
            app.list_focused_task_id = Some(ordered[next_i].id.clone());
        } else if let Some(idx) = cur_idx {
            let focused_task = ordered[idx].clone();
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                app.toggle_task_complete(&focused_task.id, 5);
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                app.open_task_detail(&focused_task);
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::P)) {
                app.cache
                    .toggle_task_pin(&focused_task.id, platform::has_saved_tokens());
                app.save_cache();
                app.trigger_all_syncs();
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F)) {
                app.pomodoro
                    .focus_on_task_with_id(Some(focused_task.id.clone()), focused_task.title.clone());
                app.sync_tray_tooltip();
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
                app.delete_task_with_undo(&focused_task.id, 8);
            }
        }
    }

    let completed_in_view = app
        .cache
        .tasks
        .iter()
        .filter(|t| {
            !t.deleted
                && t.is_completed()
                && match &app.sidebar_filter {
                    SidebarFilter::Today => t.due_date == Some(today),
                    SidebarFilter::Tomorrow => t.due_date == Some(today + Duration::days(1)),
                    SidebarFilter::Overdue => false,
                    SidebarFilter::AllTasks => true,
                    SidebarFilter::Archive => true,
                    SidebarFilter::List(id) => &t.list_id == id,
                }
        })
        .count();
    let active_in_view = top_items.iter().filter(|t| t.is_active()).count()
        + top_overdue.iter().filter(|t| t.is_active()).count();
    let today_active_count = app
        .cache
        .tasks
        .iter()
        .filter(|t| t.is_active() && t.due_date == Some(today))
        .count();
    let today_events_count = app
        .cache
        .all_events()
        .filter(|e| {
            e.occurs_on(today) && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
        })
        .count();
    let weekday_zh = match today.weekday() {
        chrono::Weekday::Mon => "星期一",
        chrono::Weekday::Tue => "星期二",
        chrono::Weekday::Wed => "星期三",
        chrono::Weekday::Thu => "星期四",
        chrono::Weekday::Fri => "星期五",
        chrono::Weekday::Sat => "星期六",
        chrono::Weekday::Sun => "星期日",
    };

    // Editorial Header: Date Eyebrow + Title + Summary Counters + Completed Pill
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let eyebrow = if i18n.is_zh() {
                format!("{}月{}日 {}", today.month(), today.day(), weekday_zh)
            } else {
                today.format("%a, %b %d").to_string()
            };
            ui.label(RichText::new(eyebrow).size(12.5).color(p.muted));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(&heading).font(semibold_font(22.0)).color(p.text));
                let mut summary = if i18n.is_zh() {
                    format!(
                        "{active_in_view} 未完成 · {today_active_count} 今天 · {today_events_count} 日程"
                    )
                } else {
                    format!(
                        "{active_in_view} active · {today_active_count} today · {today_events_count} events"
                    )
                };
                if total_est_mins > 0 || total_spent_mins > 0 {
                    if i18n.is_zh() {
                        summary.push_str(&format!(" · 预估 {total_est_mins}m / 实耗 {total_spent_mins}m"));
                    } else {
                        summary.push_str(&format!(" · Est {total_est_mins}m / Spent {total_spent_mins}m"));
                    }
                }
                ui.label(RichText::new(summary).size(12.0).color(p.muted));
            });
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if app.sidebar_filter != SidebarFilter::Archive
                && app.sidebar_filter != SidebarFilter::Overdue
            {
                let active_pill = app.config.show_completed_tasks;
                let pill_label = if i18n.is_zh() {
                    format!("已完成 ({completed_in_view})")
                } else {
                    format!("Completed ({completed_in_view})")
                };
                let pill_btn = egui::Button::new(
                    RichText::new(pill_label)
                        .size(12.5)
                        .color(if active_pill { p.accent } else { p.text_secondary }),
                )
                .fill(if active_pill {
                    p.accent_soft
                } else {
                    p.card_bg
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if active_pill {
                        Palette::with_alpha(p.accent, 0.55)
                    } else {
                        p.hairline
                    },
                ))
                .corner_radius(CornerRadius::same(14));
                if ui.add(pill_btn).clicked() {
                    app.config.show_completed_tasks = !app.config.show_completed_tasks;
                    app.save_config();
                }
            }

            // Multi-select batch mode toggle pill
            if app.sidebar_filter != SidebarFilter::Archive {
                let batch_active = app.batch_select_mode || !app.selected_task_ids.is_empty();
                let batch_lbl = if !app.selected_task_ids.is_empty() {
                    if i18n.is_zh() {
                        format!("多选 ({})", app.selected_task_ids.len())
                    } else {
                        format!("Select ({})", app.selected_task_ids.len())
                    }
                } else {
                    i18n.pick("多选", "Select").to_string()
                };
                if pill_chip(ui, &batch_lbl, batch_active, p)
                    .on_hover_text(i18n.pick(
                        "开启多选模式（也支持 Ctrl+点击卡片快速多选）",
                        "Toggle multi-select batch actions (or Ctrl+Click cards)",
                    ))
                    .clicked()
                {
                    if batch_active {
                        app.batch_select_mode = false;
                        app.selected_task_ids.clear();
                    } else {
                        app.batch_select_mode = true;
                    }
                }
            }

            // Lightweight Task Sort Toggle Pill (Smart / DueDate / Priority / Quadrant)
            if app.sidebar_filter != SidebarFilter::Archive {
                let sort_lbl = format!(
                    "{}: {}",
                    i18n.pick("排序", "Sort"),
                    app.task_sort_mode.label(i18n.is_zh())
                );
                let sort_btn = egui::Button::new(
                    RichText::new(sort_lbl).size(12.5).color(p.text_secondary),
                )
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(14));
                if ui
                    .add(sort_btn)
                    .on_hover_text(i18n.pick(
                        "点击切换排序方式：智能 / 截止日期 / 优先级 / 四象限",
                        "Click to cycle sort: Smart / Due Date / Priority / Quadrant",
                    ))
                    .clicked()
                {
                    let all = crate::model::TaskSortMode::ALL;
                    let idx = all
                        .iter()
                        .position(|m| *m == app.task_sort_mode)
                        .unwrap_or(0);
                    app.task_sort_mode = all[(idx + 1) % all.len()];
                }

                // Lightweight Task Grouping Pill (Flat / By Date / By Priority / By Quadrant)
                let grp_lbl = format!(
                    "{}: {}",
                    i18n.pick("分组", "Group"),
                    app.config.task_group_mode.label(i18n.is_zh())
                );
                let grp_active = app.config.task_group_mode != crate::config::TaskGroupMode::None;
                let grp_btn = egui::Button::new(
                    RichText::new(grp_lbl)
                        .size(12.5)
                        .color(if grp_active { p.accent } else { p.text_secondary }),
                )
                .fill(if grp_active { p.accent_soft } else { p.card_bg })
                .stroke(Stroke::new(
                    1.0_f32,
                    if grp_active {
                        Palette::with_alpha(p.accent, 0.55)
                    } else {
                        p.hairline
                    },
                ))
                .corner_radius(CornerRadius::same(14));
                if ui
                    .add(grp_btn)
                    .on_hover_text(i18n.pick(
                        "点击切换分组方式：不分组 / 按日期 / 按优先级 / 按四象限",
                        "Click to cycle grouping: Flat / By Date / By Priority / By Quadrant",
                    ))
                    .clicked()
                {
                    app.config.task_group_mode = match app.config.task_group_mode {
                        crate::config::TaskGroupMode::None => {
                            crate::config::TaskGroupMode::DueBucket
                        }
                        crate::config::TaskGroupMode::DueBucket => {
                            crate::config::TaskGroupMode::Priority
                        }
                        crate::config::TaskGroupMode::Priority => {
                            crate::config::TaskGroupMode::Quadrant
                        }
                        crate::config::TaskGroupMode::Quadrant => {
                            crate::config::TaskGroupMode::None
                        }
                    };
                    app.save_config();
                }
            }

            // Today view: one-click "Postpone unfinished → Tomorrow" evening wrap-up button
            if app.sidebar_filter == SidebarFilter::Today
                && (top_items.iter().any(|t| t.is_active()) || !top_overdue.is_empty())
                && surface_button(
                    ui,
                    None,
                    i18n.pick("未完成顺延→明天", "Postpone → Tmrw"),
                    true,
                    p,
                )
                .on_hover_text(i18n.pick(
                    "一键将今日及已逾期未完成任务顺延到明天",
                    "Move all unfinished today & overdue tasks to tomorrow in one click",
                ))
                .clicked()
            {
                let n = app
                    .cache
                    .postpone_unfinished_today_to_tomorrow(today, platform::has_saved_tokens());
                if n > 0 {
                    app.save_cache();
                    app.trigger_all_syncs();
                    app.set_banner(if i18n.is_zh() {
                        format!("已将 {n} 项未完成任务顺延至明天")
                    } else {
                        format!("Postponed {n} unfinished tasks to tomorrow")
                    });
                }
            }

            // Overdue view direct batch-reschedule buttons
            if app.sidebar_filter == SidebarFilter::Overdue && !top_items.is_empty() {
                if surface_button(
                    ui,
                    None,
                    i18n.pick("全部顺延到明天", "Move All → Tomorrow"),
                    true,
                    p,
                )
                .clicked()
                {
                    let n = app.cache.reschedule_overdue_tasks(
                        today,
                        today + Duration::days(1),
                        platform::has_saved_tokens(),
                    );
                    if n > 0 {
                        app.save_cache();
                        app.trigger_sync();
                        app.set_banner(if i18n.is_zh() {
                            format!("已将 {n} 项过期任务顺延至明天")
                        } else {
                            format!("Moved {n} overdue tasks to tomorrow")
                        });
                    }
                }
                if accent_button(
                    ui,
                    Some(Icon::Calendar),
                    i18n.pick("全部顺延到今天", "Move All → Today"),
                    p,
                )
                .clicked()
                {
                    let n = app.cache.reschedule_overdue_tasks(
                        today,
                        today,
                        platform::has_saved_tokens(),
                    );
                    if n > 0 {
                        app.save_cache();
                        app.trigger_sync();
                        app.set_banner(if i18n.is_zh() {
                            format!("已将 {n} 项过期任务顺延至今天")
                        } else {
                            format!("Moved {n} overdue tasks to today")
                        });
                    }
                }
            }
        });
    });

    ui.add_space(10.0);

    // Inline Quick-Add Bar inside List View (NLP + manual Date / Time / Repeat / Priority pickers)
    if app.sidebar_filter != SidebarFilter::Archive {
        let has_manual_overrides = app.inline_list_date.is_some()
            || app.inline_list_time.is_some()
            || app.inline_list_recurrence != TaskRecurrence::None
            || app.inline_list_priority.is_some();
        let is_zh = i18n.is_zh();
        let tomorrow = today + Duration::days(1);

        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(
                1.0_f32,
                if app.inline_list_manual_open || has_manual_overrides {
                    Palette::with_alpha(p.accent, 0.45)
                } else {
                    p.hairline
                },
            ))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                let mut submit_inline = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (pr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(ui.painter(), pr, Icon::Plus, p.accent);
                    let toggle_lbl = if has_manual_overrides {
                        i18n.pick("已设选项", "Options ●")
                    } else if app.inline_list_manual_open {
                        i18n.pick("收起选项", "Hide")
                    } else {
                        i18n.pick("日期/时间/重复", "Date / Time")
                    };
                    let right_reserved = if is_zh { 166.0 } else { 154.0 };
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.inline_list_quick_add)
                            .frame(false)
                            .font(egui::FontId::proportional(12.5))
                            .desired_width((ui.available_width() - right_reserved).max(120.0))
                            .hint_text(soft_hint(
                                i18n.pick(
                                    "添加任务（支持 14:30+开会、2027年3月15日、每周一，或右侧手动选）...",
                                    "Add a task (e.g. 14:30+Standup, 2027-03-15, every Mon)...",
                                ),
                                12.5,
                                p,
                            )),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit_inline = true;
                    }
                    if compact_chip_button(
                        ui,
                        Some(Icon::Calendar),
                        toggle_lbl,
                        24.0,
                        11.0,
                        if app.inline_list_manual_open || has_manual_overrides {
                            p.accent_soft
                        } else {
                            p.sidebar_bg
                        },
                        p.card_hover,
                        if app.inline_list_manual_open || has_manual_overrides {
                            p.accent
                        } else {
                            p.text_secondary
                        },
                        Stroke::new(
                            1.0_f32,
                            if app.inline_list_manual_open || has_manual_overrides {
                                Palette::with_alpha(p.accent, 0.38)
                            } else {
                                p.hairline
                            },
                        ),
                    )
                    .clicked()
                    {
                        app.inline_list_manual_open = !app.inline_list_manual_open;
                    }
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.pick("添加", "Add"),
                        24.0,
                        12.0,
                        p.accent_soft,
                        Palette::with_alpha(p.accent, 0.24),
                        p.accent,
                        Stroke::NONE,
                    )
                    .clicked()
                    {
                        submit_inline = true;
                    }
                });

                if app.inline_list_manual_open || has_manual_overrides {
                    ui.add_space(7.0);
                    paint_hairline(ui, p.hairline);
                    ui.add_space(7.0);

                    // Row 1: Date (Today / Tomorrow / Date Picker / No Date) + Time (Now / Time Picker / No Time)
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(i18n.pick("日期", "Date"))
                                .size(12.0)
                                .color(p.muted),
                        );
                        let is_today = app.inline_list_date == Some(today);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.today(),
                            24.0,
                            11.5,
                            if is_today { p.accent_soft } else { p.sidebar_bg },
                            p.card_hover,
                            if is_today { p.accent } else { p.text_secondary },
                            Stroke::new(
                                1.0_f32,
                                if is_today {
                                    Palette::with_alpha(p.accent, 0.42)
                                } else {
                                    p.hairline
                                },
                            ),
                        )
                        .clicked()
                        {
                            app.inline_list_date = if is_today { None } else { Some(today) };
                        }
                        let is_tmrw = app.inline_list_date == Some(tomorrow);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.tomorrow(),
                            24.0,
                            11.5,
                            if is_tmrw { p.accent_soft } else { p.sidebar_bg },
                            p.card_hover,
                            if is_tmrw { p.accent } else { p.text_secondary },
                            Stroke::new(
                                1.0_f32,
                                if is_tmrw {
                                    Palette::with_alpha(p.accent, 0.42)
                                } else {
                                    p.hairline
                                },
                            ),
                        )
                        .clicked()
                        {
                            app.inline_list_date = if is_tmrw { None } else { Some(tomorrow) };
                        }
                        date_picker_popup_button(
                            ui,
                            "list_inline_date",
                            &mut app.inline_list_date,
                            true,
                            is_zh,
                            p,
                        );
                        if app.inline_list_date.is_some()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("无日期", "Clear"),
                                24.0,
                                11.0,
                                Color32::TRANSPARENT,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.hairline),
                            )
                            .clicked()
                        {
                            app.inline_list_date = None;
                        }

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(i18n.pick("时间", "Time"))
                                .size(12.0)
                                .color(p.muted),
                        );
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("当前时间", "Now"),
                            24.0,
                            11.5,
                            p.sidebar_bg,
                            p.card_hover,
                            p.text_secondary,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            let now = Local::now().time();
                            app.inline_list_time =
                                NaiveTime::from_hms_opt(now.hour(), now.minute(), 0);
                        }
                        time_picker_popup_button(
                            ui,
                            "list_inline_time",
                            &mut app.inline_list_time,
                            i18n.pick("不设时间", "No time"),
                            is_zh,
                            p,
                        );
                        if app.inline_list_time.is_some()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("不设时间", "Clear"),
                                24.0,
                                11.0,
                                Color32::TRANSPARENT,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.hairline),
                            )
                            .clicked()
                        {
                            app.inline_list_time = None;
                        }
                    });

                    ui.add_space(5.0);
                    // Row 2: Repeat + Priority
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(i18n.pick("重复", "Repeat"))
                                .size(12.0)
                                .color(p.muted),
                        );
                        for rec in TaskRecurrence::ALL.iter().copied() {
                            let active = app.inline_list_recurrence == rec;
                            if compact_chip_button(
                                ui,
                                if rec != TaskRecurrence::None {
                                    Some(Icon::Repeat)
                                } else {
                                    None
                                },
                                rec.label(is_zh),
                                22.0,
                                11.0,
                                if active { p.accent_soft } else { p.sidebar_bg },
                                p.card_hover,
                                if active { p.accent } else { p.text_secondary },
                                Stroke::new(
                                    1.0_f32,
                                    if active {
                                        Palette::with_alpha(p.accent, 0.42)
                                    } else {
                                        p.hairline
                                    },
                                ),
                            )
                            .clicked()
                            {
                                app.inline_list_recurrence = rec;
                            }
                        }

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(i18n.pick("优先级", "Priority"))
                                .size(12.0)
                                .color(p.muted),
                        );
                        for prio in TaskPriority::ALL.iter().copied() {
                            let active = app.inline_list_priority == Some(prio);
                            let pc = priority_color(prio, p);
                            if compact_chip_button(
                                ui,
                                None,
                                i18n.priority_label(prio),
                                22.0,
                                11.0,
                                if active {
                                    Palette::with_alpha(pc, 0.16)
                                } else {
                                    p.sidebar_bg
                                },
                                p.card_hover,
                                if active { pc } else { p.text_secondary },
                                Stroke::new(
                                    1.0_f32,
                                    if active {
                                        Palette::with_alpha(pc, 0.45)
                                    } else {
                                        p.hairline
                                    },
                                ),
                            )
                            .clicked()
                            {
                                app.inline_list_priority =
                                    if active { None } else { Some(prio) };
                            }
                        }
                    });
                }

                if submit_inline && !app.inline_list_quick_add.trim().is_empty() {
                    let raw = app.inline_list_quick_add.trim().to_string();
                    app.inline_list_quick_add.clear();
                    let default_date = match &app.sidebar_filter {
                        SidebarFilter::Today => Some(today),
                        SidebarFilter::Tomorrow => Some(today + Duration::days(1)),
                        _ => None,
                    };
                    let fallback_list = match &app.sidebar_filter {
                        SidebarFilter::List(id) => Some(id.clone()),
                        _ => None,
                    };
                    let manual_rec = if app.inline_list_recurrence != TaskRecurrence::None {
                        Some(app.inline_list_recurrence)
                    } else {
                        None
                    };
                    if app
                        .cache
                        .add_task_from_quick_text_with_overrides(
                            &raw,
                            today,
                            fallback_list,
                            default_date,
                            None,
                            app.inline_list_date,
                            app.inline_list_time,
                            manual_rec,
                            app.inline_list_priority,
                            platform::has_saved_tokens(),
                        )
                        .is_some()
                    {
                        app.inline_list_date = None;
                        app.inline_list_time = None;
                        app.inline_list_recurrence = TaskRecurrence::None;
                        app.inline_list_priority = None;
                        app.save_cache();
                        app.trigger_sync();
                    }
                }
            });
        ui.add_space(6.0);
    }

    // Auto-extracted `#tag` filter bar (zero extra setup — type `#tag` in any task title or note!)
    if !tag_counts.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            if pill_chip(
                ui,
                i18n.pick("全部标签", "All Tags"),
                app.selected_tag_filter.is_none(),
                p,
            )
            .clicked()
            {
                app.selected_tag_filter = None;
            }
            for (tag, cnt) in &tag_counts {
                let active = app.selected_tag_filter.as_deref() == Some(tag.as_str());
                let lbl = format!("{tag} ({cnt})");
                if pill_chip(ui, &lbl, active, p).clicked() {
                    app.selected_tag_filter = if active { None } else { Some(tag.clone()) };
                }
            }
            ui.label(
                RichText::new(i18n.pick(
                    "↑↓ 选择 · Space 完成 · Enter 详情 · P 置顶 · F 专注",
                    "↑↓ Nav · Space Done · Enter Edit · P Pin · F Focus",
                ))
                .size(10.5)
                .color(p.muted),
            );
        });
        ui.add_space(6.0);
    }

    if total_visible == 0 {
        render_vector_empty_state(
            ui,
            Icon::Check,
            i18n.pick("一切井井有条", "All clear here"),
            i18n.pick(
                "在上方直接输入自然语言，或按 Ctrl+N 快速记下一条任务",
                "Type in the bar above or press Ctrl+N to capture a new task.",
            ),
            p,
        );
        return;
    }

    let is_archive = app.sidebar_filter == SidebarFilter::Archive;

    if !is_archive && (app.batch_select_mode || !app.selected_task_ids.is_empty()) {
        let sel_ids: Vec<String> = app.selected_task_ids.iter().cloned().collect();
        let sel_cnt = sel_ids.len();
        egui::Frame::NONE
            .fill(p.accent_soft)
            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.45)))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.label(
                        RichText::new(if i18n.is_zh() {
                            format!("已选 {sel_cnt} 项")
                        } else {
                            format!("{sel_cnt} selected")
                        })
                        .size(12.0)
                        .strong()
                        .color(p.accent),
                    );
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.pick("全选", "All"),
                        22.0,
                        11.0,
                        p.card_bg,
                        p.card_hover,
                        p.text,
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                    {
                        for t in top_overdue.iter().chain(top_items.iter()) {
                            app.selected_task_ids.insert(t.id.clone());
                        }
                    }
                    if sel_cnt > 0 {
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("→ 今天", "→ Today"),
                            22.0,
                            11.0,
                            p.card_bg,
                            p.card_hover,
                            p.text,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            let n = app.cache.batch_set_due_date(
                                &sel_ids,
                                Some(today),
                                platform::has_saved_tokens(),
                            );
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已将 {n} 项任务移至今天")
                            } else {
                                format!("Moved {n} tasks to Today")
                            });
                        }
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("→ 明天", "→ Tmrw"),
                            22.0,
                            11.0,
                            p.card_bg,
                            p.card_hover,
                            p.text,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            let n = app.cache.batch_set_due_date(
                                &sel_ids,
                                Some(today + Duration::days(1)),
                                platform::has_saved_tokens(),
                            );
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已将 {n} 项任务移至明天")
                            } else {
                                format!("Moved {n} tasks to Tomorrow")
                            });
                        }
                        let list_opts: Vec<(String, String, Option<Color32>)> = app
                            .cache
                            .task_lists
                            .iter()
                            .enumerate()
                            .map(|(idx, l)| {
                                (l.id.clone(), l.title.clone(), Some(list_dot_color(idx, p)))
                            })
                            .collect();
                        if let Some(target_list_id) = crate::ui::components::modern_dropdown(
                            ui,
                            "batch_move_list_dd",
                            "",
                            i18n.pick("移动到清单", "Move List"),
                            None,
                            &list_opts,
                            110.0,
                            p,
                        ) {
                            let n = app.cache.batch_move_to_list(
                                &sel_ids,
                                &target_list_id,
                                platform::has_saved_tokens(),
                            );
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已将 {n} 项任务移动到目标清单")
                            } else {
                                format!("Moved {n} tasks to list")
                            });
                        }
                        if compact_chip_button(
                            ui,
                            Some(Icon::Check),
                            i18n.pick("完成", "Complete"),
                            22.0,
                            11.0,
                            Palette::with_alpha(p.success, 0.16),
                            Palette::with_alpha(p.success, 0.28),
                            p.success,
                            Stroke::NONE,
                        )
                        .clicked()
                        {
                            let n = app
                                .cache
                                .batch_complete_tasks(&sel_ids, platform::has_saved_tokens());
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已批量完成 {n} 项任务")
                            } else {
                                format!("Completed {n} tasks")
                            });
                        }
                        if compact_chip_button(
                            ui,
                            Some(Icon::Trash),
                            i18n.pick("删除", "Delete"),
                            22.0,
                            11.0,
                            Palette::with_alpha(p.danger, 0.16),
                            Palette::with_alpha(p.danger, 0.28),
                            p.danger,
                            Stroke::NONE,
                        )
                        .clicked()
                        {
                            let n = app
                                .cache
                                .batch_delete_tasks(&sel_ids, platform::has_saved_tokens());
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已批量删除 {n} 项任务（可在归档中恢复）")
                            } else {
                                format!("Deleted {n} tasks (restorable from Archive)")
                            });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if compact_chip_button(
                            ui,
                            Some(Icon::Close),
                            i18n.pick("退出多选", "Done"),
                            22.0,
                            11.0,
                            p.card_bg,
                            p.card_hover,
                            p.muted,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            app.batch_select_mode = false;
                            app.selected_task_ids.clear();
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    egui::ScrollArea::vertical()
        .id_salt("main_task_list_scroll")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            if !top_overdue.is_empty() {
                ui.horizontal(|ui| {
                    section_group_header(ui, i18n.overdue(), top_overdue.len(), p.danger, p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let btn_tmrw = egui::Button::new(
                            RichText::new(i18n.pick("顺延到明天", "→ Tomorrow"))
                                .size(12.0)
                                .color(p.text_secondary),
                        )
                        .fill(p.card_bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(btn_tmrw).clicked() {
                            let n = app.cache.reschedule_overdue_tasks(
                                today,
                                today + Duration::days(1),
                                platform::has_saved_tokens(),
                            );
                            if n > 0 {
                                app.save_cache();
                                app.trigger_sync();
                                app.set_banner(if i18n.is_zh() {
                                    format!("已将 {n} 项过期任务顺延至明天")
                                } else {
                                    format!("Moved {n} overdue tasks to tomorrow")
                                });
                            }
                        }
                        let btn_today = egui::Button::new(
                            RichText::new(i18n.pick("顺延到今天", "→ Today"))
                                .size(12.0)
                                .color(p.danger),
                        )
                        .fill(Palette::with_alpha(p.danger, 0.12))
                        .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.danger, 0.35)))
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(btn_today).clicked() {
                            let n = app.cache.reschedule_overdue_tasks(
                                today,
                                today,
                                platform::has_saved_tokens(),
                            );
                            if n > 0 {
                                app.save_cache();
                                app.trigger_sync();
                                app.set_banner(if i18n.is_zh() {
                                    format!("已将 {n} 项过期任务顺延至今天")
                                } else {
                                    format!("Moved {n} overdue tasks to today")
                                });
                            }
                        }
                    });
                });
                ui.add_space(2.0);
                for task in top_overdue {
                    render_task_card(app, ui, &task, is_archive, p, today);
                }
                if !top_items.is_empty() {
                    ui.add_space(10.0);
                    section_group_header(ui, i18n.today(), top_items.len(), p.accent, p);
                    ui.add_space(2.0);
                }
            }
            if is_archive || app.config.task_group_mode == crate::config::TaskGroupMode::None {
                for task in top_items {
                    render_task_card(app, ui, &task, is_archive, p, today);
                }
            } else {
                use crate::config::TaskGroupMode;
                use crate::model::{TaskPriority, TaskQuadrant};
                let mut sections: Vec<(&str, Color32, Vec<TaskItem>)> = match app.config.task_group_mode {
                    TaskGroupMode::DueBucket => {
                        let week_end = today + Duration::days(7);
                        let mut overdue = Vec::new();
                        let mut due_today = Vec::new();
                        let mut this_week = Vec::new();
                        let mut later = Vec::new();
                        let mut no_date = Vec::new();
                        for t in top_items {
                            match t.due_date {
                                Some(d) if d < today && !t.is_completed() => overdue.push(t),
                                Some(d) if d == today => due_today.push(t),
                                Some(d) if d > today && d <= week_end => this_week.push(t),
                                Some(_) => later.push(t),
                                None => no_date.push(t),
                            }
                        }
                        vec![
                            (i18n.pick("已逾期", "Overdue"), p.danger, overdue),
                            (i18n.pick("今天", "Today"), p.accent, due_today),
                            (
                                i18n.pick("未来 7 天", "Next 7 Days"),
                                Color32::from_rgb(56, 189, 248),
                                this_week,
                            ),
                            (i18n.pick("更晚", "Later"), p.text_secondary, later),
                            (i18n.pick("无日期", "No Date"), p.muted, no_date),
                        ]
                    }
                    TaskGroupMode::Priority => {
                        let mut high = Vec::new();
                        let mut med = Vec::new();
                        let mut low = Vec::new();
                        for t in top_items {
                            match t.priority {
                                TaskPriority::High => high.push(t),
                                TaskPriority::Medium => med.push(t),
                                TaskPriority::Low => low.push(t),
                            }
                        }
                        vec![
                            (i18n.pick("高优先级", "High Priority"), p.danger, high),
                            (i18n.pick("中优先级", "Medium Priority"), p.warning, med),
                            (
                                i18n.pick("低优先级", "Low Priority"),
                                Color32::from_rgb(56, 189, 248),
                                low,
                            ),
                        ]
                    }
                    TaskGroupMode::Quadrant => {
                        let mut q1 = Vec::new();
                        let mut q2 = Vec::new();
                        let mut q3 = Vec::new();
                        let mut q4 = Vec::new();
                        for t in top_items {
                            match t.quadrant {
                                TaskQuadrant::Q1UrgentImportant => q1.push(t),
                                TaskQuadrant::Q2NotUrgentImportant => q2.push(t),
                                TaskQuadrant::Q3UrgentNotImportant => q3.push(t),
                                TaskQuadrant::Q4Neither => q4.push(t),
                            }
                        }
                        vec![
                            (i18n.pick("Q1 重要且紧急", "Q1 Urgent & Important"), p.danger, q1),
                            (i18n.pick("Q2 重要不紧急", "Q2 Important"), p.accent, q2),
                            (i18n.pick("Q3 紧急不重要", "Q3 Urgent"), p.warning, q3),
                            (i18n.pick("Q4 不重要不紧急", "Q4 Later"), p.muted, q4),
                        ]
                    }
                    TaskGroupMode::None => unreachable!(),
                };
                sections.retain(|(_, _, items)| !items.is_empty());
                for (idx, (label, color, items)) in sections.into_iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(10.0);
                    }
                    section_group_header(ui, label, items.len(), color, p);
                    ui.add_space(2.0);
                    for task in items {
                        render_task_card(app, ui, &task, is_archive, p, today);
                    }
                }
            }
        });
}

pub(super) fn render_task_card(
    app: &mut DeskDoApp,
    ui: &mut egui::Ui,
    task: &TaskItem,
    is_archive: bool,
    p: Palette,
    today: NaiveDate,
) {
    let i18n = app.i18n();
    let list_info = app
        .cache
        .task_lists
        .iter()
        .enumerate()
        .find(|(_, l)| l.id == task.list_id)
        .map(|(idx, l)| (l.title.clone(), list_dot_color(idx, p)));
    let (list_name, list_col) = list_info.unwrap_or_else(|| (String::new(), p.muted));

    let subtasks: Vec<TaskItem> = if is_archive {
        Vec::new()
    } else {
        app.cache
            .subtasks_of(&task.id)
            .into_iter()
            .cloned()
            .collect()
    };

    let selected = app
        .edit_draft
        .as_ref()
        .is_some_and(|d| d.task_id == task.id);

    let mut child_acted = false;
    let mut open_this_task = false;

    let batch_selected = app.selected_task_ids.contains(&task.id);
    let kb_focused = app.list_focused_task_id.as_deref() == Some(task.id.as_str());
    let ctrl_held = ui.input(|i| i.modifiers.ctrl);

    let frame_resp = egui::Frame::NONE
        .fill(if batch_selected {
            p.accent_soft
        } else if selected || kb_focused {
            p.card_hover
        } else {
            p.card_bg
        })
        .stroke(Stroke::new(
            if batch_selected || kb_focused { 1.4_f32 } else { 1.0_f32 },
            if batch_selected {
                p.accent
            } else if selected || kb_focused {
                Palette::with_alpha(p.accent, 0.72)
            } else if task.pinned && !is_archive {
                Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.45)
            } else {
                p.hairline
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let card_hovered = ui.ui_contains_pointer();

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if is_archive {
                    if surface_button(ui, None, i18n.pick("恢复", "Restore"), true, p).clicked() {
                        child_acted = true;
                        app.cache.restore_task(
                            &task.id,
                            platform::has_saved_tokens(),
                        );
                        app.save_cache();
                        app.trigger_all_syncs();
                    }
                } else if app.batch_select_mode || !app.selected_task_ids.is_empty() {
                    let (box_r, box_resp) =
                        ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    ui.painter().rect(
                        box_r,
                        CornerRadius::same(5),
                        if batch_selected { p.accent } else { p.sidebar_bg },
                        Stroke::new(
                            1.3_f32,
                            if batch_selected { p.accent } else { p.border },
                        ),
                        StrokeKind::Inside,
                    );
                    if batch_selected {
                        paint_icon(ui.painter(), box_r.shrink(3.0), Icon::Check, Color32::WHITE);
                    }
                    if box_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if box_resp.clicked() {
                        child_acted = true;
                        if batch_selected {
                            app.selected_task_ids.remove(&task.id);
                        } else {
                            app.selected_task_ids.insert(task.id.clone());
                        }
                    }
                } else {
                    let ring = priority_color(task.priority, p);
                    if circular_checkbox(ui, task.is_completed(), ring, p.accent, 18.0) {
                        child_acted = true;
                        app.toggle_task_complete(&task.id, 5);
                    }
                }

                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;

                    // Main compact row: Left = Title, Right = Time pill + List Category dot + Pin + Hover actions
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Reserve compact right column for Time + Category (+ Pin + Hover actions)
                        let has_date = task.due_date.is_some();
                        let has_list = !list_name.is_empty();
                        let meta_w = (if has_date { 76.0 } else { 0.0 })
                            + (if has_list { 72.0 } else { 0.0 })
                            + (if task.pinned && !is_archive { 24.0 } else { 0.0 })
                            + (if !is_archive && (card_hovered || selected) {
                                122.0
                            } else {
                                0.0
                            });
                        let avail_w = ui.available_width();
                        let title_w = (avail_w - meta_w - 8.0).max(96.0);

                        ui.allocate_ui_with_layout(
                            Vec2::new(title_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                let mut title_rt = if selected && !task.is_completed() {
                                    RichText::new(&task.title).font(semibold_font(13.5))
                                } else {
                                    RichText::new(&task.title).size(13.5)
                                };
                                if task.is_completed() {
                                    title_rt = title_rt.strikethrough().color(p.muted);
                                } else {
                                    title_rt = title_rt.color(p.text);
                                }
                                let title_resp = ui.add(
                                    egui::Label::new(title_rt).truncate().sense(Sense::click()),
                                );
                                if title_resp.clicked() {
                                    open_this_task = true;
                                }
                                if !is_archive {
                                    title_resp.context_menu(|ui| {
                                        if ui
                                            .button(i18n.pick(
                                                "开始 25 分钟番茄钟专注",
                                                "Start 25m Focus",
                                            ))
                                            .clicked()
                                        {
                                            app.pomodoro.focus_on_task_with_id(
                                                Some(task.id.clone()),
                                                task.title.clone(),
                                            );
                                            app.sync_tray_tooltip();
                                            ui.close();
                                        }
                                        if ui
                                            .button(i18n.pick("排期到今天", "Schedule Today"))
                                            .clicked()
                                        {
                                            app.cache.set_task_due_date(
                                                &task.id,
                                                Some(today),
                                                platform::has_saved_tokens()
                                                   ,
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close();
                                        }
                                        if ui
                                            .button(i18n.pick("推迟到明天", "Postpone to Tomorrow"))
                                            .clicked()
                                        {
                                            app.cache.set_task_due_date(
                                                &task.id,
                                                Some(today + Duration::days(1)),
                                                platform::has_saved_tokens()
                                                   ,
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close();
                                        }
                                        if ui
                                            .button(i18n.pick("推迟到下周 (+7天)", "Postpone +7d"))
                                            .clicked()
                                        {
                                            app.cache.set_task_due_date(
                                                &task.id,
                                                Some(today + Duration::days(7)),
                                                platform::has_saved_tokens()
                                                   ,
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close();
                                        }
                                        ui.separator();
                                        ui.menu_button(
                                            i18n.pick("移动到四象限", "Move to Quadrant"),
                                            |ui| {
                                                for target_q in TaskQuadrant::ALL.iter().copied() {
                                                    if ui
                                                        .selectable_label(
                                                            task.quadrant == target_q,
                                                            i18n.quadrant_title(target_q),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.cache.set_task_quadrant(
                                                            &task.id,
                                                            target_q,
                                                            platform::has_saved_tokens()
                                                               ,
                                                        );
                                                        app.save_cache();
                                                        app.trigger_all_syncs();
                                                        ui.close();
                                                    }
                                                }
                                            },
                                        );
                                        if ui
                                            .button(if task.pinned {
                                                i18n.pick("取消星标置顶", "Unpin task")
                                            } else {
                                                i18n.pick("★ 星标置顶", "★ Pin to top")
                                            })
                                            .clicked()
                                        {
                                            app.cache.toggle_task_pin(
                                                &task.id,
                                                platform::has_saved_tokens(),
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close();
                                        }
                                        if ui
                                            .button(i18n.pick("复制任务副本", "Duplicate Task"))
                                            .clicked()
                                        {
                                            if app
                                                .cache
                                                .duplicate_task(
                                                    &task.id,
                                                    platform::has_saved_tokens(),
                                                )
                                                .is_some()
                                            {
                                                app.save_cache();
                                                app.trigger_all_syncs();
                                                app.set_banner(
                                                    i18n.pick("已创建任务副本", "Task duplicated")
                                                        .to_string(),
                                                );
                                            }
                                            ui.close();
                                        }
                                        if ui
                                            .button(
                                                RichText::new(i18n.pick("删除任务", "Delete"))
                                                    .color(p.danger),
                                            )
                                            .clicked()
                                        {
                                            app.delete_task_with_undo(&task.id, 8);
                                            ui.close();
                                        }
                                    });
                                }
                            },
                        );

                        // Right-aligned Time pill + Estimate/Spent pill + List category + Star/Pin + Hover quick actions
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // 1. Due Date / Time pill (far right)
                            if let Some(d) = task.due_date {
                                let overdue = task.is_overdue(today);
                                let date_lbl = if d == today {
                                    if let Some(rt) = task.reminder_time {
                                        rt.format("%H:%M").to_string()
                                    } else {
                                        i18n.pick("今天", "Today").to_string()
                                    }
                                } else if d == today + Duration::days(1) {
                                    if let Some(rt) = task.reminder_time {
                                        format!("{} {}", i18n.pick("明", "Tmrw"), rt.format("%H:%M"))
                                    } else {
                                        i18n.pick("明天", "Tmrw").to_string()
                                    }
                                } else {
                                    let mut s = if d.year() != today.year() {
                                        d.format("%Y-%m-%d").to_string()
                                    } else {
                                        d.format("%m-%d").to_string()
                                    };
                                    if let Some(rt) = task.reminder_time {
                                        s.push_str(&format!(" {}", rt.format("%H:%M")));
                                    }
                                    s
                                };
                                soft_badge(
                                    ui,
                                    None,
                                    &date_lbl,
                                    if overdue { p.danger } else { p.accent },
                                );
                            } else if let Some(rt) = task.reminder_time {
                                soft_badge(
                                    ui,
                                    Some(Icon::Clock),
                                    &rt.format("%H:%M").to_string(),
                                    p.accent,
                                );
                            }

                            // 1a. Time Estimate / Focused Spent pill
                            if task.estimate_minutes.is_some() || task.focused_minutes > 0 {
                                let est_lbl = match (task.focused_minutes, task.estimate_minutes) {
                                    (s, Some(e)) if s > 0 => format!("{s}m/{e}m"),
                                    (0, Some(e)) => format!("{e}m"),
                                    (s, None) => format!("{s}m"),
                                    _ => String::new(),
                                };
                                if !est_lbl.is_empty() {
                                    let over = task
                                        .estimate_minutes
                                        .is_some_and(|e| task.focused_minutes > e);
                                    soft_badge(
                                        ui,
                                        Some(Icon::Clock),
                                        &est_lbl,
                                        if over { p.warning } else { p.success },
                                    );
                                }
                            }

                            // 1b. Prominent Recurrence pill right on the main row (never hidden behind notes!)
                            if task.recurrence != TaskRecurrence::None {
                                soft_badge(
                                    ui,
                                    Some(Icon::Repeat),
                                    task.recurrence.label(i18n.is_zh()),
                                    p.accent,
                                );
                            }

                            // 2. Clean dot + List Category (right-aligned beside Time)
                            if !list_name.is_empty() {
                                let short_list: String = list_name.chars().take(10).collect();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.label(
                                        RichText::new(short_list).size(12.0).color(p.muted),
                                    );
                                    let (dr, _) =
                                        ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.0, list_col);
                                });
                            }

                            // 2b. Star/Pin button (always visible when pinned; appears on hover otherwise)
                            if !is_archive && (task.pinned || card_hovered || selected) {
                                let star_col = if task.pinned {
                                    Color32::from_rgb(245, 158, 11)
                                } else {
                                    p.muted
                                };
                                if icon_button(
                                    ui,
                                    if task.pinned {
                                        Icon::StarFilled
                                    } else {
                                        Icon::Star
                                    },
                                    20.0,
                                    star_col,
                                    Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.14),
                                    if task.pinned {
                                        i18n.pick("取消星标置顶", "Unpin task")
                                    } else {
                                        i18n.pick("星标置顶（同步 Google Tasks）", "Pin to top")
                                    },
                                )
                                .clicked()
                                {
                                    child_acted = true;
                                    app.cache.toggle_task_pin(
                                        &task.id,
                                        platform::has_saved_tokens(),
                                    );
                                    app.save_cache();
                                    app.trigger_all_syncs();
                                }
                            }

                            // 3. Hover quick actions (Delete / Focus / Postpone)
                            if !is_archive && (card_hovered || selected) {
                                if icon_button(
                                    ui,
                                    Icon::Trash,
                                    20.0,
                                    p.danger,
                                    Palette::with_alpha(p.danger, 0.14),
                                    i18n.pick("删除任务（支持 8 秒内撤销）", "Delete task (undoable)"),
                                )
                                .clicked()
                                {
                                    child_acted = true;
                                    app.delete_task_with_undo(&task.id, 8);
                                }
                                if icon_button(
                                    ui,
                                    Icon::Play,
                                    20.0,
                                    p.accent,
                                    p.accent_soft,
                                    i18n.pick(
                                        "原地开始 25m 专注（顶部胶囊显示计时）",
                                        "Start 25m Focus in-place",
                                    ),
                                )
                                .clicked()
                                {
                                    child_acted = true;
                                    app.pomodoro.focus_on_task_with_id(
                                        Some(task.id.clone()),
                                        task.title.clone(),
                                    );
                                    app.sync_tray_tooltip();
                                    app.set_banner(if i18n.is_zh() {
                                        format!("已开始专注「{}」", task.title)
                                    } else {
                                        format!("Focusing on \"{}\"", task.title)
                                    });
                                }
                                let target_d = if task.due_date == Some(today + Duration::days(1))
                                {
                                    today + Duration::days(7)
                                } else {
                                    today + Duration::days(1)
                                };
                                let post_lbl = if target_d == today + Duration::days(7) {
                                    i18n.pick("下周", "+7d")
                                } else {
                                    i18n.pick("明天", "Tmrw")
                                };
                                let post_btn = egui::Button::new(
                                    RichText::new(post_lbl).size(10.5).color(p.text_secondary),
                                )
                                .fill(p.sidebar_bg)
                                .stroke(Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(CornerRadius::same(7));
                                if ui
                                    .add(post_btn)
                                    .on_hover_text(i18n.pick("一键快捷排期", "Quick reschedule"))
                                    .clicked()
                                {
                                    child_acted = true;
                                    app.cache.set_task_due_date(
                                        &task.id,
                                        Some(target_d),
                                        platform::has_saved_tokens(),
                                    );
                                    app.save_cache();
                                    app.trigger_all_syncs();
                                }
                            }
                        });
                    });

                    // Compact optional second line ONLY when note / source / subtasks exist
                    let note_excerpt = strip_metadata_from_notes(task.notes.as_deref())
                        .and_then(|s| s.lines().find(|l| !l.trim().is_empty()).map(str::to_string));
                    let has_secondary = note_excerpt.is_some()
                        || !subtasks.is_empty()
                        || task.assignment_source.is_some();
                    if has_secondary {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if let Some(excerpt) = note_excerpt {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(excerpt).size(12.0).color(p.muted),
                                    )
                                    .truncate(),
                                );
                            }
                            if !subtasks.is_empty() {
                                let done_cnt = subtasks.iter().filter(|s| s.is_completed()).count();
                                ui.label(
                                    RichText::new(format!(
                                        "{} {done_cnt}/{}",
                                        i18n.pick("子任务", "Sub"),
                                        subtasks.len()
                                    ))
                                    .size(10.5)
                                    .color(if done_cnt == subtasks.len() {
                                        p.success
                                    } else {
                                        p.muted
                                    }),
                                );
                            }
                            if let Some(src) = &task.assignment_source {
                                ui.label(
                                    RichText::new(src)
                                        .size(10.5)
                                        .color(Color32::from_rgb(56, 189, 248)),
                                );
                            }
                        });
                    }

                    // Nested subtasks directly underneath parent task
                    if !subtasks.is_empty() {
                        ui.add_space(2.0);
                        for sub in &subtasks {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                if circular_checkbox(
                                    ui,
                                    sub.is_completed(),
                                    p.muted,
                                    p.accent,
                                    14.0,
                                ) {
                                    child_acted = true;
                                    app.toggle_task_complete(&sub.id, 5);
                                }
                                let mut srt = RichText::new(&sub.title).size(12.5);
                                if sub.is_completed() {
                                    srt = srt.strikethrough().color(p.muted);
                                } else {
                                    srt = srt.color(p.text_secondary);
                                }
                                if ui
                                    .add(egui::Label::new(srt).wrap().sense(Sense::click()))
                                    .clicked()
                                {
                                    child_acted = true;
                                    app.open_task_detail(sub);
                                    app.subtask_input.clear();
                                }
                            });
                        }
                    }
                });
            });
        });

    // Clicking ANYWHERE on the task card surface (not handled by a child button) opens complete task details
    // (or toggles batch selection when in multi-select mode / holding Ctrl!).
    if open_this_task || (!child_acted && frame_resp.response.interact(Sense::click()).clicked()) {
        if !is_archive && (ctrl_held || app.batch_select_mode || !app.selected_task_ids.is_empty()) {
            if batch_selected {
                app.selected_task_ids.remove(&task.id);
            } else {
                app.selected_task_ids.insert(task.id.clone());
            }
        } else {
            app.open_task_detail(task);
            app.subtask_input.clear();
        }
    }
}

