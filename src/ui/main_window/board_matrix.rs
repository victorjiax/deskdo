use super::*;

pub(super) fn render_board_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(i18n.tab_board()).font(semibold_font(21.0)).color(p.text));
            ui.label(
                RichText::new(i18n.pick(
                    "新任务默认「中」，支持 !高/!低、详情或拖拽修改（无标记时按四象限 Q1→高 / Q4→低推导）",
                    "New tasks default to Medium — drag cards, use arrows, or !high/!low (syncs across devices)",
                ))
                .size(12.5)
                .color(p.muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let scope_filtered = !app.board_show_all_active;
            if compact_chip_button(
                ui,
                None,
                i18n.pick("当前筛选", "Current Filter"),
                24.0,
                11.5,
                if scope_filtered { p.accent_soft } else { p.card_bg },
                p.card_hover,
                if scope_filtered { p.accent } else { p.text_secondary },
                Stroke::new(
                    1.0_f32,
                    if scope_filtered {
                        Palette::with_alpha(p.accent, 0.42)
                    } else {
                        p.hairline
                    },
                ),
            )
            .clicked()
            {
                app.board_show_all_active = false;
            }
            let scope_all = app.board_show_all_active;
            if compact_chip_button(
                ui,
                None,
                i18n.pick("全部活跃任务", "All Active"),
                24.0,
                11.5,
                if scope_all { p.accent_soft } else { p.card_bg },
                p.card_hover,
                if scope_all { p.accent } else { p.text_secondary },
                Stroke::new(
                    1.0_f32,
                    if scope_all {
                        Palette::with_alpha(p.accent, 0.42)
                    } else {
                        p.hairline
                    },
                ),
            )
            .clicked()
            {
                app.board_show_all_active = true;
            }
        });
    });
    ui.add_space(10.0);

    let all_items: Vec<TaskItem> = if app.board_show_all_active {
        let q = app.search_query.trim().to_lowercase();
        app.cache
            .tasks
            .iter()
            .filter(|t| {
                t.is_active()
                    && t.parent_id.is_none()
                    && (q.is_empty()
                        || t.title.to_lowercase().contains(&q)
                        || t.notes
                            .as_deref()
                            .is_some_and(|n| n.to_lowercase().contains(&q)))
            })
            .cloned()
            .collect()
    } else {
        filtered_tasks(app, today)
            .into_iter()
            .filter(|t| t.is_active() && t.parent_id.is_none())
            .cloned()
            .collect()
    };

    let col_h = (ui.available_height() - 6.0).max(240.0);
    let pointer_pos = ui
        .ctx()
        .pointer_latest_pos()
        .or_else(|| ui.ctx().pointer_interact_pos());
    let pointer_down = ui.input(|i| i.pointer.primary_down());
    let dragging_id = app.board_drag_task_id.clone();

    let mut col_rects: [Option<(TaskPriority, Rect)>; 3] = [None, None, None];
    let mut started_drag_id: Option<String> = None;

    ui.columns(3, |cols| {
        for (idx, priority) in TaskPriority::ALL.iter().copied().enumerate() {
            let col_ui = &mut cols[idx];
            let col_color = priority_color(priority, p);
            let col_items: Vec<&TaskItem> =
                all_items.iter().filter(|t| t.priority == priority).collect();

            // Check if pointer is currently hovering this column during an active drag
            let est_rect = Rect::from_min_size(
                col_ui.cursor().min,
                Vec2::new(col_ui.available_width(), col_h),
            );
            let is_drop_target = dragging_id.is_some()
                && pointer_pos.is_some_and(|pos| est_rect.contains(pos));

            let frame_resp = egui::Frame::NONE
                .fill(if is_drop_target {
                    Palette::with_alpha(col_color, 0.10)
                } else {
                    p.sidebar_bg
                })
                .stroke(Stroke::new(
                    if is_drop_target { 1.6_f32 } else { 1.0_f32 },
                    if is_drop_target { col_color } else { p.hairline },
                ))
                .corner_radius(CornerRadius::same(13))
                .inner_margin(Margin::same(11))
                .show(col_ui, |ui| {
                    ui.set_min_height(col_h - 22.0);
                    let (bar, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 3.0),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(2), col_color);
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.priority_label(priority))
                                .strong()
                                .size(13.5)
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            soft_badge(ui, None, &col_items.len().to_string(), col_color);
                        });
                    });
                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .id_salt(("board_col", idx))
                        .scroll_source(
                            egui::scroll_area::ScrollSource::MOUSE_WHEEL
                                | egui::scroll_area::ScrollSource::SCROLL_BAR,
                        )
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            if col_items.is_empty() && !is_drop_target {
                                ui.label(
                                    RichText::new(i18n.pick("拖拽任务到此列", "Drop tasks here"))
                                        .size(12.5)
                                        .color(p.muted),
                                );
                            }
                            for task in col_items {
                                let is_being_dragged =
                                    dragging_id.as_deref() == Some(task.id.as_str());
                                let list_info = app
                                    .cache
                                    .task_lists
                                    .iter()
                                    .enumerate()
                                    .find(|(_, l)| l.id == task.list_id)
                                    .map(|(li, l)| (l.title.clone(), list_dot_color(li, p)));
                                let mut child_acted = false;

                                let card_resp = egui::Frame::NONE
                                    .fill(if is_being_dragged {
                                        Palette::with_alpha(p.card_bg, 0.45)
                                    } else {
                                        p.card_bg
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_being_dragged {
                                            Palette::with_alpha(col_color, 0.70)
                                        } else {
                                            p.hairline
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(11))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            // 6-dot drag grip handle
                                            let (grip_rect, grip_resp) = ui.allocate_exact_size(
                                                Vec2::new(14.0, 18.0),
                                                Sense::drag(),
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                grip_rect,
                                                Icon::Grip,
                                                if grip_resp.hovered() || is_being_dragged {
                                                    p.text_secondary
                                                } else {
                                                    p.muted
                                                },
                                            );
                                            if grip_resp.drag_started() {
                                                started_drag_id = Some(task.id.clone());
                                                child_acted = true;
                                            }
                                            if grip_resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                            }

                                            if circular_checkbox(
                                                ui,
                                                false,
                                                col_color,
                                                p.accent,
                                                18.0,
                                            ) {
                                                child_acted = true;
                                                app.toggle_task_complete(&task.id, 5);
                                            }
                                            let title_resp = ui.add(
                                                egui::Label::new(
                                                    RichText::new(&task.title)
                                                        .size(13.0)
                                                        .color(if is_being_dragged {
                                                            p.muted
                                                        } else {
                                                            p.text
                                                        }),
                                                )
                                                .wrap()
                                                .sense(Sense::click_and_drag()),
                                            );
                                            if title_resp.drag_started() {
                                                started_drag_id = Some(task.id.clone());
                                                child_acted = true;
                                            } else if title_resp.clicked() {
                                                child_acted = true;
                                                app.edit_draft =
                                                    Some(TaskEditDraft::from_task(task));
                                                app.event_edit_draft = None;
                                                app.readonly_event_detail = None;
                                                app.subtask_input.clear();
                                            }
                                        });

                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            if let Some((ref lname, lcol)) = list_info {
                                                soft_badge(ui, None, lname, lcol);
                                            }
                                            if let Some(d) = task.due_date {
                                                let dlbl = if d.year() != today.year() {
                                                    d.format("%Y-%m-%d").to_string()
                                                } else {
                                                    d.format("%m-%d").to_string()
                                                };
                                                soft_badge(
                                                    ui,
                                                    Some(Icon::Calendar),
                                                    &dlbl,
                                                    if task.is_overdue(today) {
                                                        p.danger
                                                    } else {
                                                        p.accent
                                                    },
                                                );
                                            }
                                            if task.recurrence != TaskRecurrence::None {
                                                soft_badge(
                                                    ui,
                                                    Some(Icon::Repeat),
                                                    task.recurrence.label(is_zh),
                                                    p.accent,
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if idx < 2
                                                        && icon_button(
                                                            ui,
                                                            Icon::ChevronRight,
                                                            22.0,
                                                            p.muted,
                                                            p.card_hover,
                                                            i18n.pick("降低优先级", "Lower priority"),
                                                        )
                                                        .clicked()
                                                    {
                                                        child_acted = true;
                                                        app.cache.set_task_priority_synced(
                                                            &task.id,
                                                            TaskPriority::ALL[idx + 1],
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
                                                    }
                                                    if idx > 0
                                                        && icon_button(
                                                            ui,
                                                            Icon::ChevronLeft,
                                                            22.0,
                                                            p.muted,
                                                            p.card_hover,
                                                            i18n.pick("提高优先级", "Raise priority"),
                                                        )
                                                        .clicked()
                                                    {
                                                        child_acted = true;
                                                        app.cache.set_task_priority_synced(
                                                            &task.id,
                                                            TaskPriority::ALL[idx - 1],
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
                                                    }
                                                },
                                            );
                                        });
                                    });

                                if !child_acted {
                                    let surface =
                                        card_resp.response.interact(Sense::click_and_drag());
                                    if surface.drag_started() {
                                        started_drag_id = Some(task.id.clone());
                                    } else if surface.clicked() {
                                        app.edit_draft = Some(TaskEditDraft::from_task(task));
                                        app.event_edit_draft = None;
                                        app.readonly_event_detail = None;
                                        app.subtask_input.clear();
                                    }
                                }
                            }
                            if is_drop_target {
                                egui::Frame::NONE
                                    .fill(Palette::with_alpha(col_color, 0.14))
                                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(col_color, 0.60)))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(i18n.pick(
                                                "松开鼠标以移动到此列",
                                                "Release to move here",
                                            ))
                                            .size(12.5)
                                            .color(col_color),
                                        );
                                    });
                            }
                        });
                });
            col_rects[idx] = Some((priority, frame_resp.response.rect));
        }
    });

    if let Some(id) = started_drag_id {
        app.board_drag_task_id = Some(id);
    }

    // Active drag overlay + drop completion
    if let Some(drag_id) = app.board_drag_task_id.clone() {
        if pointer_down {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pos) = pointer_pos {
                let title = all_items
                    .iter()
                    .find(|t| t.id == drag_id)
                    .map(|t| t.title.clone())
                    .unwrap_or_default();
                egui::Area::new(egui::Id::new("board_drag_ghost"))
                    .order(Order::Tooltip)
                    .interactable(false)
                    .fixed_pos(pos + Vec2::new(10.0, 10.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.4_f32, p.accent))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_max_width(220.0);
                                ui.horizontal(|ui| {
                                    let (gr, _) =
                                        ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
                                    paint_icon(ui.painter(), gr, Icon::Grip, p.accent);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&title).size(12.5).strong().color(p.text),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                    });
            }
        } else {
            // Pointer released: apply drop if over a column
            if let Some(pos) = pointer_pos {
                for (target_prio, rect) in col_rects.into_iter().flatten() {
                    if rect.contains(pos) {
                        let current_prio = all_items
                            .iter()
                            .find(|t| t.id == drag_id)
                            .map(|t| t.priority);
                        if current_prio != Some(target_prio) {
                            app.cache.set_task_priority_synced(
                                &drag_id,
                                target_prio,
                                platform::has_saved_tokens(),
                            );
                            app.save_cache();
                            app.trigger_sync();
                        }
                        break;
                    }
                }
            }
            app.board_drag_task_id = None;
        }
    }
}

/// Main workspace Four-Quadrant (Eisenhower Matrix) view synced with Google Tasks `[Q1]`..`[Q4]`.
pub(super) fn render_matrix_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(i18n.pick("四象限待办矩阵", "Eisenhower Matrix"))
                    .size(22.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new(i18n.pick(
                    "按重要/紧急程度分配任务，分类标记自动通过 [Q1]~[Q4] 同步至 Google Tasks",
                    "Categorize tasks by urgency & importance — synced via [Q1]–[Q4] in Google Tasks",
                ))
                .size(12.0)
                .color(p.muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let lbl = if app.config.quadrant_widget.enabled {
                i18n.pick("隐藏四象限桌面插件", "Hide Quadrant Widget")
            } else {
                i18n.pick("开启四象限桌面插件", "Show Quadrant Widget")
            };
            if surface_button(ui, Some(Icon::Matrix), lbl, true, p).clicked() {
                app.config.quadrant_widget.enabled = !app.config.quadrant_widget.enabled;
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }
            let _ = pill_toggle_switch(ui, &mut app.matrix_show_all_active, p);
            ui.label(
                RichText::new(i18n.pick("全部活跃待办", "All active"))
                    .size(12.0)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(10.0);

    let avail_h = (ui.available_height() - 10.0).max(200.0);
    let row_h = ((avail_h - 8.0) * 0.5).max(96.0);
    let rows = [
        [
            (0usize, TaskQuadrant::Q1UrgentImportant),
            (1usize, TaskQuadrant::Q2NotUrgentImportant),
        ],
        [
            (2usize, TaskQuadrant::Q3UrgentNotImportant),
            (3usize, TaskQuadrant::Q4Neither),
        ],
    ];

    for (ri, pair) in rows.iter().enumerate() {
        ui.columns(2, |cols| {
            for (ci, &(q_idx, q)) in pair.iter().enumerate() {
                let q_col = quadrant_color(q, p);
                let q_search = app.search_query.trim().to_lowercase();
                let items: Vec<TaskItem> = if app.matrix_show_all_active {
                    app.cache
                        .sorted_tasks(|t| {
                            t.is_active()
                                && t.quadrant == q
                                && (q_search.is_empty()
                                    || t.title.to_lowercase().contains(&q_search))
                        })
                        .into_iter()
                        .cloned()
                        .collect()
                } else {
                    filtered_tasks(app, today)
                        .into_iter()
                        .filter(|t| t.is_active() && t.quadrant == q)
                        .cloned()
                        .collect()
                };

                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(13))
                    .inner_margin(Margin::same(12))
                    .show(&mut cols[ci], |ui| {
                        ui.set_min_height(row_h - 24.0);
                        ui.set_max_height(row_h - 24.0);
                        ui.set_width(ui.available_width());

                        // Top accent line
                        let (bar, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 3.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(bar, CornerRadius::same(2), q_col);
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.quadrant_title(q))
                                    .size(13.5)
                                    .strong()
                                    .color(q_col),
                            );
                            ui.label(
                                RichText::new(format!("· {}", i18n.quadrant_subtitle(q)))
                                    .size(12.5)
                                    .color(p.muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                soft_badge(ui, None, &items.len().to_string(), q_col);
                            });
                        });
                        ui.add_space(6.0);

                        // Per-quadrant quick-add input
                        egui::Frame::NONE
                            .fill(p.input_bg)
                            .stroke(Stroke::new(1.0_f32, p.hairline))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(
                                            &mut app.matrix_quick_inputs[q_idx],
                                        )
                                        .frame(false)
                                        .font(egui::FontId::proportional(12.0))
                                        .desired_width(ui.available_width() - 24.0)
                                        .hint_text(soft_hint(
                                            i18n.pick(
                                                "在此象限快速添加待办，回车保存...",
                                                "Quick-add task here, press Enter...",
                                            ),
                                            12.0,
                                            p,
                                        )),
                                    );
                                    let enter = (resp.lost_focus() || resp.has_focus())
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let add = icon_button(
                                        ui,
                                        Icon::Plus,
                                        19.0,
                                        q_col,
                                        Palette::with_alpha(q_col, 0.14),
                                        "",
                                    )
                                    .clicked();
                                    if (enter || add)
                                        && !app.matrix_quick_inputs[q_idx].trim().is_empty()
                                    {
                                        let raw = app.matrix_quick_inputs[q_idx].trim().to_string();
                                        app.matrix_quick_inputs[q_idx].clear();
                                        if app
                                            .cache
                                            .add_task_from_quick_text(
                                                &raw,
                                                today,
                                                None,
                                                Some(today),
                                                Some(q),
                                                platform::has_saved_tokens(),
                                            )
                                            .is_some()
                                        {
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                        }
                                    }
                                });
                            });
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical()
                            .id_salt(("matrix_tab_scroll", q_idx))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 5.0;
                                if items.is_empty() {
                                    ui.label(
                                        RichText::new(i18n.pick("当前象限暂无待办", "No tasks here"))
                                            .size(12.0)
                                            .color(p.muted),
                                    );
                                }
                                for task in items {
                                    let card_resp = egui::Frame::NONE
                                        .fill(p.card_bg)
                                        .stroke(Stroke::new(1.0_f32, p.hairline))
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal_top(|ui| {
                                                if circular_checkbox(
                                                    ui,
                                                    false,
                                                    q_col,
                                                    p.accent,
                                                    18.0,
                                                ) {
                                                    app.toggle_task_complete(&task.id, 5);
                                                }
                                                ui.vertical(|ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    let title_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&task.title)
                                                                .size(13.0)
                                                                .color(p.text),
                                                        )
                                                        .wrap()
                                                        .sense(Sense::click()),
                                                    );
                                                    if title_resp.clicked() {
                                                        app.edit_draft =
                                                            Some(TaskEditDraft::from_task(&task));
                                                        app.event_edit_draft = None;
                                                        app.subtask_input.clear();
                                                    }
                                                    title_resp.context_menu(|ui| {
                                                        if ui
                                                            .button(i18n.pick(
                                                                "开始 25 分钟番茄钟专注",
                                                                "Start 25m Pomodoro Focus",
                                                            ))
                                                            .clicked()
                                                        {
                                                            app.pomodoro
                                                                .focus_on_task_with_id(Some(task.id.clone()), task.title.clone());
                                                            ui.close();
                                                        }
                                                        ui.separator();
                                                        for target_q in
                                                            TaskQuadrant::ALL.iter().copied()
                                                        {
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
                                                                    platform::has_saved_tokens(),
                                                                );
                                                                app.save_cache();
                                                                app.trigger_sync();
                                                                ui.close();
                                                            }
                                                        }
                                                    });
                                                    if let Some(d) = task.due_date {
                                                        ui.label(
                                                            RichText::new(
                                                                d.format("%m-%d").to_string(),
                                                            )
                                                            .size(10.5)
                                                            .color(if task.is_overdue(today) {
                                                                p.danger
                                                            } else {
                                                                p.muted
                                                            }),
                                                        );
                                                    }
                                                });
                                            });
                                        })
                                        .response;
                                    let _ = card_resp;
                                }
                            });
                    });
            }
        });
        if ri == 0 {
            ui.add_space(8.0);
        }
    }
}

