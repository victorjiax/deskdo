use super::*;

pub(super) fn render_task_detail_drawer(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let Some(mut draft) = app.edit_draft.take() else {
        return;
    };
    let mut keep_open = true;
    let mut save_clicked = false;
    let mut delete_clicked = false;

    let is_pinned = app
        .cache
        .tasks
        .iter()
        .find(|t| t.id == draft.task_id)
        .is_some_and(|t| t.pinned);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n.pick("任务详情", "Task Details"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if icon_button(ui, Icon::Close, 24.0, p.muted, p.card_hover, "").clicked() {
                keep_open = false;
            }
            if icon_button(
                ui,
                Icon::Play,
                24.0,
                p.accent,
                p.accent_soft,
                i18n.pick("开始 25 分钟番茄钟专注此任务", "Focus 25m on this task"),
            )
            .clicked()
            {
                app.pomodoro
                    .focus_on_task_with_id(Some(draft.task_id.clone()), draft.title.clone());
                app.sync_tray_tooltip();
            }
            if icon_button(
                ui,
                if is_pinned { Icon::StarFilled } else { Icon::Star },
                24.0,
                if is_pinned {
                    p.amber()
                } else {
                    p.muted
                },
                Palette::with_alpha(p.amber(), 0.14),
                if is_pinned {
                    i18n.pick("取消星标置顶", "Unpin task")
                } else {
                    i18n.pick("星标置顶", "Pin to top")
                },
            )
            .clicked()
            {
                app.cache
                    .toggle_task_pin(&draft.task_id, platform::has_saved_tokens());
                app.save_cache();
                app.trigger_all_syncs();
            }
            if icon_button(
                ui,
                Icon::Copy,
                24.0,
                p.muted,
                p.card_hover,
                i18n.pick("复制任务标题", "Copy title"),
            )
            .clicked()
            {
                ui.ctx().copy_text(draft.title.clone());
                app.set_banner(i18n.pick("已复制任务标题", "Copied task title").to_string());
            }
        });
    });
    ui.add_space(6.0);
    paint_hairline(ui, p.hairline);
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("deskdo_task_detail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(i18n.pick("标题", "Title")).size(12.0).color(p.muted));
                    ui.add(egui::TextEdit::singleline(&mut draft.title).desired_width(f32::INFINITY));

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.pick("所属清单（支持跨清单移动）", "Task List"))
                                .size(12.0)
                                .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if compact_chip_button(
                                ui,
                                None,
                                i18n.pick("前往所属清单 →", "Open List →"),
                                20.0,
                                10.5,
                                p.accent_soft,
                                p.card_hover,
                                p.accent,
                                Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)),
                            )
                            .on_hover_text(i18n.pick(
                                "将左侧清单切换到此任务所属的清单（可在设置中设为打开任务时自动联动）",
                                "Switch sidebar to this task's parent list",
                            ))
                            .clicked()
                            {
                                app.set_sidebar_filter(SidebarFilter::List(draft.list_id.clone()));
                                app.active_tab = MainTab::List;
                            }
                        });
                    });
                    let list_opts: Vec<(String, String, Option<Color32>)> = app
                        .cache
                        .task_lists
                        .iter()
                        .enumerate()
                        .map(|(idx, l)| (l.id.clone(), l.title.clone(), Some(list_dot_color(idx, p))))
                        .collect();
                    let (current_list_title, current_list_dot) = list_opts
                        .iter()
                        .find(|(id, _, _)| id == &draft.list_id)
                        .map(|(_, title, dot)| (title.clone(), *dot))
                        .unwrap_or_else(|| {
                            (
                                i18n.pick("默认清单", "Default").to_string(),
                                Some(p.accent),
                            )
                        });
                    if let Some(next_id) = crate::ui::components::modern_dropdown(
                        ui,
                        "deskdo_detail_list_picker",
                        &draft.list_id,
                        &current_list_title,
                        current_list_dot,
                        &list_opts,
                        ui.available_width(),
                        p,
                    ) {
                        draft.list_id = next_id;
                    }
                });

            ui.add_space(8.0);
            // Micro-card 2: Schedule (Due Date + Reminder Time + Repeat + Time Estimate)
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(i18n.pick("截止日期 (YYYY-MM-DD)", "Due Date (YYYY-MM-DD)"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.due_text)
                            .hint_text(soft_hint("YYYY-MM-DD", 12.5, p))
                            .desired_width(f32::INFINITY),
                    );
                    let today = Local::now().date_naive();
                    let tomorrow = today + Duration::days(1);
                    let is_zh = i18n.is_zh();
                    let mut cur_d =
                        NaiveDate::parse_from_str(draft.due_text.trim(), "%Y-%m-%d").ok();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let is_today = cur_d == Some(today);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.today(),
                            24.0,
                            11.5,
                            if is_today { p.accent_soft } else { p.card_bg },
                            p.card_hover,
                            if is_today { p.accent } else { p.text_secondary },
                            Stroke::new(1.0_f32, if is_today { p.accent } else { p.border }),
                        )
                        .clicked()
                        {
                            draft.due_text = today.format("%Y-%m-%d").to_string();
                        }
                        let is_tmrw = cur_d == Some(tomorrow);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.tomorrow(),
                            24.0,
                            11.5,
                            if is_tmrw { p.accent_soft } else { p.card_bg },
                            p.card_hover,
                            if is_tmrw { p.accent } else { p.text_secondary },
                            Stroke::new(1.0_f32, if is_tmrw { p.accent } else { p.border }),
                        )
                        .clicked()
                        {
                            draft.due_text = tomorrow.format("%Y-%m-%d").to_string();
                        }
                        if date_picker_popup_button(
                            ui,
                            "task_detail_date",
                            &mut cur_d,
                            true,
                            is_zh,
                            p,
                        ) {
                            draft.due_text = cur_d
                                .map(|d| d.format("%Y-%m-%d").to_string())
                                .unwrap_or_default();
                        }
                        if !draft.due_text.trim().is_empty()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("无日期", "Clear"),
                                24.0,
                                11.5,
                                p.card_bg,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.border),
                            )
                            .clicked()
                        {
                            draft.due_text.clear();
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick(
                            "提醒时间 (HH:MM，可选，随备注同步)",
                            "Reminder Time (HH:MM, optional)",
                        ))
                        .size(12.0)
                        .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.time_text)
                            .hint_text(soft_hint("HH:MM", 12.5, p))
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("当前时间", "Now"),
                            24.0,
                            11.5,
                            p.card_bg,
                            p.card_hover,
                            p.text_secondary,
                            Stroke::new(1.0_f32, p.border),
                        )
                        .clicked()
                        {
                            let now = Local::now().time();
                            draft.time_text = format!("{:02}:{:02}", now.hour(), now.minute());
                        }
                        let mut cur_t =
                            NaiveTime::parse_from_str(draft.time_text.trim(), "%H:%M").ok();
                        if time_picker_popup_button(
                            ui,
                            "task_detail_time",
                            &mut cur_t,
                            i18n.pick("不设时间", "No time"),
                            is_zh,
                            p,
                        ) {
                            draft.time_text = cur_t
                                .map(|t| t.format("%H:%M").to_string())
                                .unwrap_or_default();
                        }
                        if !draft.time_text.trim().is_empty()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("不设时间", "Clear"),
                                24.0,
                                11.5,
                                p.card_bg,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.border),
                            )
                            .clicked()
                        {
                            draft.time_text.clear();
                        }
                    });

                    ui.add_space(6.0);
                    let spent_mins = app
                        .cache
                        .tasks
                        .iter()
                        .find(|t| t.id == draft.task_id)
                        .map(|t| t.focused_minutes)
                        .unwrap_or(0);
                    let est_hdr = if spent_mins > 0 {
                        if is_zh {
                            format!("预估耗时（已专注 {spent_mins} 分钟）")
                        } else {
                            format!("Time Estimate ({spent_mins}m focused)")
                        }
                    } else {
                        i18n.pick("预估耗时（同步 [EST:XXm]）", "Time Estimate ([EST:XXm])")
                            .to_string()
                    };
                    ui.label(RichText::new(est_hdr).size(12.0).color(p.muted));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for mins in [15u32, 25, 30, 45, 60, 90] {
                            let active = draft.estimate_minutes == Some(mins);
                            if pill_chip(ui, &format!("{mins}m"), active, p).clicked() {
                                draft.estimate_minutes = if active { None } else { Some(mins) };
                            }
                        }
                        if draft.estimate_minutes.is_some()
                            && pill_chip(ui, i18n.pick("清除", "Clear"), false, p).clicked()
                        {
                            draft.estimate_minutes = None;
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick(
                            "重复规则（完成后自动生成下一次）",
                            "Repeat (auto-spawns next on done)",
                        ))
                        .size(12.0)
                        .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for rec in TaskRecurrence::ALL.iter().copied() {
                            if pill_chip(ui, rec.label(i18n.is_zh()), draft.recurrence == rec, p)
                                .clicked()
                            {
                                draft.recurrence = rec;
                            }
                        }
                    });
                });

            ui.add_space(8.0);
            // Micro-card 3: Classification (Quadrant + Priority + Notes)
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(i18n.pick(
                            "四象限（同步 Google Tasks）",
                            "Quadrant (Syncs to Google)",
                        ))
                        .size(12.0)
                        .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for q in TaskQuadrant::ALL.iter().copied() {
                            let qcol = quadrant_color(q, p);
                            if pill_chip_colored(ui, q.code(), draft.quadrant == q, Some(qcol), p)
                                .clicked()
                            {
                                draft.quadrant = q;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick("优先级", "Priority"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for prio in TaskPriority::ALL.iter().copied() {
                            let pcol = priority_color(prio, p);
                            if pill_chip_colored(
                                ui,
                                i18n.priority_label(prio),
                                draft.priority == prio,
                                Some(pcol),
                                p,
                            )
                            .clicked()
                            {
                                draft.priority = prio;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick("备注", "Notes"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut draft.notes)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                });

            // ── Subtasks Section (Google Tasks parent_id support) ──
            ui.add_space(10.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(8.0);
            let subtasks: Vec<TaskItem> = app
                .cache
                .subtasks_of(&draft.task_id)
                .into_iter()
                .cloned()
                .collect();
            let done_sub = subtasks.iter().filter(|s| s.is_completed()).count();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("子任务", "Subtasks"))
                        .size(12.5)
                        .strong()
                        .color(p.muted),
                );
                if !subtasks.is_empty() {
                    soft_badge(
                        ui,
                        None,
                        &format!("{done_sub}/{}", subtasks.len()),
                        if done_sub == subtasks.len() {
                            p.success
                        } else {
                            p.accent
                        },
                    );
                }
            });
            ui.add_space(4.0);
            for sub in &subtasks {
                ui.horizontal(|ui| {
                    if circular_checkbox(ui, sub.is_completed(), p.muted, p.accent, 16.0) {
                        app.toggle_task_complete(&sub.id, 5);
                    }
                    let mut srt = RichText::new(&sub.title).size(12.0);
                    if sub.is_completed() {
                        srt = srt.strikethrough().color(p.muted);
                    } else {
                        srt = srt.color(p.text);
                    }
                    ui.add(egui::Label::new(srt).wrap());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Trash,
                            18.0,
                            p.danger,
                            Palette::with_alpha(p.danger, 0.14),
                            i18n.pick("删除子任务（可撤销）", "Delete subtask (undoable)"),
                        )
                        .clicked()
                        {
                            app.delete_task_with_undo(&sub.id, 8);
                        }
                    });
                });
            }
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut app.subtask_input)
                                .frame(false)
                                .font(egui::FontId::proportional(12.0))
                                .desired_width((ui.available_width() - 24.0).max(80.0))
                                .hint_text(soft_hint(
                                    i18n.pick("添加子任务，回车保存...", "Add subtask, press Enter..."),
                                    12.0,
                                    p,
                                )),
                        );
                        let enter = (r.lost_focus() || r.has_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let add = icon_button(
                            ui,
                            Icon::Plus,
                            19.0,
                            p.accent,
                            p.accent_soft,
                            i18n.pick("添加子任务", "Add subtask"),
                        )
                        .clicked();
                        if (enter || add) && !app.subtask_input.trim().is_empty() {
                            let st_title = app.subtask_input.trim().to_string();
                            app.subtask_input.clear();
                            let parent_list_id = app
                                .cache
                                .tasks
                                .iter()
                                .find(|t| t.id == draft.task_id)
                                .map(|t| t.list_id.clone())
                                .unwrap_or_else(|| app.cache.ensure_default_list());
                            app.cache.add_task_in_quadrant(
                                parent_list_id,
                                st_title,
                                None,
                                None,
                                None,
                                TaskPriority::Medium,
                                draft.quadrant,
                                Some(draft.task_id.clone()),
                                platform::has_saved_tokens(),
                            );
                            app.save_cache();
                            app.trigger_all_syncs();
                        }
                    });
                });

            ui.add_space(14.0);
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter)) {
                save_clicked = true;
            }
            ui.horizontal(|ui| {
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("保存更改 (Ctrl+Enter)", "Save (Ctrl+Enter)"),
                    p,
                )
                .clicked()
                {
                    save_clicked = true;
                }
                if icon_button(
                    ui,
                    Icon::Trash,
                    32.0,
                    p.danger,
                    Palette::with_alpha(p.danger, 0.14),
                    i18n.pick("删除任务", "Delete task"),
                )
                .clicked()
                {
                    delete_clicked = true;
                }
            });

            // Auto-sync footer inside detail drawer
            ui.add_space(12.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let connected = platform::has_saved_tokens();
                let (cr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                paint_icon(
                    ui.painter(),
                    cr,
                    Icon::Cloud,
                    if connected { p.success } else { p.muted },
                );
                let footer_lbl = if connected {
                    i18n.pick(
                        "切换或关闭自动保存 · 已启用 Google 同步",
                        "Auto-saves on close/switch · Google Sync active",
                    )
                } else {
                    i18n.pick(
                        "切换或关闭自动保存到本地",
                        "Auto-saves locally on close/switch",
                    )
                };
                ui.label(RichText::new(footer_lbl).size(12.0).color(p.muted));
            });
        });

    if save_clicked {
        let enqueue = platform::has_saved_tokens();
        if crate::ui::apply_task_draft_if_dirty(&mut app.cache, &draft, enqueue) {
            app.save_cache();
            app.trigger_all_syncs();
        }
        keep_open = false;
    } else if delete_clicked {
        app.delete_task_with_undo(&draft.task_id, 8);
        keep_open = false;
    } else if !keep_open {
        let enqueue = platform::has_saved_tokens();
        if crate::ui::apply_task_draft_if_dirty(&mut app.cache, &draft, enqueue) {
            app.save_cache();
            app.trigger_all_syncs();
        }
    }

    if keep_open {
        app.edit_draft = Some(draft);
    }
}

/// Floating read-only Detail Drawer for Outlook / Google / subscribed `.ics` events,
/// with automatic Teams / Zoom / Google Meet / Webex link detection and 1-click browser launch!
pub(super) fn render_readonly_event_detail_drawer(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let Some(ev) = app.readonly_event_detail.clone() else {
        return;
    };
    let mut keep_open = true;
    let ev_col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
    let is_caldav_recurring = ev.calendar_id.starts_with("caldav:");
    let source_name = if is_caldav_recurring {
        i18n.pick("CalDAV 重复日程（只读保护）", "CalDAV Recurring (Read-only)")
            .to_string()
    } else {
        app.config
            .ics_subscriptions
            .iter()
            .find(|s| format!("ics:{}", s.id) == ev.calendar_id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| i18n.pick("Outlook / ICS 订阅", "Outlook / ICS Feed").to_string())
    };
    let meeting_url = crate::model::ics::extract_meeting_url(&ev);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n.pick("日程详情", "Event Details"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, 24.0, p.muted, p.card_hover, "").clicked() {
                keep_open = false;
            }
        });
    });
    ui.add_space(6.0);
    paint_hairline(ui, p.hairline);
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("deskdo_readonly_ics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;

            soft_badge(ui, Some(Icon::Calendar), &source_name, ev_col);
            if is_caldav_recurring {
                ui.label(
                    RichText::new(i18n.pick(
                        "该条属于 CalDAV 重复日程系列，为避免单次修改覆盖或误删整组重复规则，请在手机/网页端日历编辑。",
                        "This occurrence belongs to a CalDAV recurring series and is shown read-only to avoid overwriting the entire series.",
                    ))
                    .size(11.5)
                    .color(p.muted),
                );
            }

            ui.add(
                egui::Label::new(
                    RichText::new(&ev.summary)
                        .size(16.5)
                        .strong()
                        .color(p.text),
                )
                .wrap(),
            );

            let date_str = if ev.start_date == ev.end_date {
                ev.start_date.format("%Y-%m-%d").to_string()
            } else {
                format!(
                    "{} ~ {}",
                    ev.start_date.format("%Y-%m-%d"),
                    ev.end_date.format("%Y-%m-%d")
                )
            };
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_icon(ui.painter(), ir, Icon::Clock, p.accent);
                ui.label(
                    RichText::new(format!("{date_str} · {}", ev.time_label()))
                        .size(12.5)
                        .color(p.text_secondary),
                );
            });

            if let Some(loc) = ev.location.as_deref().filter(|s| !s.trim().is_empty()) {
                ui.horizontal_top(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(ui.painter(), ir, Icon::MapPin, p.warning);
                    ui.add(
                        egui::Label::new(
                            RichText::new(loc.trim()).size(12.5).color(p.text_secondary),
                        )
                        .wrap(),
                    );
                });
            }

            if let Some(url) = meeting_url {
                ui.add_space(4.0);
                if accent_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("一键加入会议 / 打开链接", "Join Meeting / Open Link"),
                    p,
                )
                .on_hover_text(&url)
                .clicked()
                {
                    let _ = open::that(&url);
                }
            }

            if let Some(desc) = ev.description.as_deref().filter(|s| !s.trim().is_empty()) {
                ui.add_space(4.0);
                paint_hairline(ui, p.hairline);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(i18n.pick("详细说明", "Description"))
                        .size(12.5)
                        .strong()
                        .color(p.muted),
                );
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(desc.trim()).size(12.0).color(p.text_secondary),
                            )
                            .wrap(),
                        );
                    });
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(i18n.pick(
                    "只读订阅日程（来自 Outlook / ICS 订阅源，随自动同步刷新）",
                    "Read-only subscribed event (synced automatically from Outlook / ICS feed)",
                ))
                .size(12.0)
                .color(p.muted),
            );
        });

    if !keep_open {
        app.readonly_event_detail = None;
    }
}


pub(super) fn render_event_detail_drawer(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let Some(mut draft) = app.event_edit_draft.take() else {
        return;
    };
    let live_ev = app
        .cache
        .events
        .iter()
        .find(|e| e.id == draft.event_id)
        .cloned();
    let is_caldav_event = live_ev
        .as_ref()
        .is_some_and(|e| e.calendar_id.starts_with("caldav:"));
    let source_col = live_ev
        .as_ref()
        .map(|e| app.effective_calendar_color(&e.calendar_id, &e.color_hex))
        .unwrap_or(p.accent);
    let source_label = if is_caldav_event {
        i18n.pick("CalDAV 双向日历", "CalDAV Calendar").to_string()
    } else if let Some(ev) = live_ev.as_ref() {
        app.cache
            .calendars
            .iter()
            .find(|c| c.id == ev.calendar_id)
            .map(|c| c.summary.clone())
            .unwrap_or_else(|| i18n.pick("Google 日历", "Google Calendar").to_string())
    } else {
        i18n.pick("日历日程", "Calendar Event").to_string()
    };
    let meeting_url = live_ev.as_ref().and_then(CalendarEvent::meeting_url);

    let mut keep_open = true;
    let mut save_clicked = false;
    let mut delete_clicked = false;
    let mut duplicate_clicked = false;
    let mut focus_clicked = false;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n.pick("日程详情", "Event Details"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, 24.0, p.muted, p.card_hover, "").clicked() {
                keep_open = false;
            }
        });
    });
    ui.add_space(6.0);
    paint_hairline(ui, p.hairline);
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("deskdo_event_detail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                soft_badge(ui, Some(Icon::Calendar), &source_label, source_col);
                if let Some(url) = meeting_url.as_ref() {
                    if compact_chip_button(
                        ui,
                        Some(Icon::Video),
                        i18n.pick("一键入会", "Join Meeting"),
                        22.0,
                        11.5,
                        Palette::with_alpha(source_col, 0.16),
                        Palette::with_alpha(source_col, 0.28),
                        source_col,
                        Stroke::new(1.0_f32, Palette::with_alpha(source_col, 0.45)),
                    )
                    .on_hover_text(url)
                    .clicked()
                    {
                        let _ = open::that(url);
                    }
                }
            });
            ui.add_space(8.0);

            ui.label(RichText::new(i18n.pick("日程主题", "Event Title")).size(12.5).color(p.muted));
            ui.add(egui::TextEdit::singleline(&mut draft.summary).desired_width(f32::INFINITY));

            ui.add_space(8.0);
            ui.label(
                RichText::new(i18n.pick("日期 (YYYY-MM-DD)", "Date (YYYY-MM-DD)"))
                    .size(12.5)
                    .color(p.muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut draft.date_text)
                    .hint_text(soft_hint("YYYY-MM-DD", 12.5, p))
                    .desired_width(f32::INFINITY),
            );
            let today = Local::now().date_naive();
            let tomorrow = today + Duration::days(1);
            let is_zh = i18n.is_zh();
            let mut cur_d = NaiveDate::parse_from_str(draft.date_text.trim(), "%Y-%m-%d").ok();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let is_today = cur_d == Some(today);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.today(),
                    24.0,
                    11.5,
                    if is_today { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_today { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_today { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.date_text = today.format("%Y-%m-%d").to_string();
                    if let Ok(ed) =
                        NaiveDate::parse_from_str(draft.end_date_text.trim(), "%Y-%m-%d")
                    {
                        if ed < today {
                            draft.end_date_text = draft.date_text.clone();
                        }
                    }
                }
                let is_tmrw = cur_d == Some(tomorrow);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.tomorrow(),
                    24.0,
                    11.5,
                    if is_tmrw { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_tmrw { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_tmrw { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.date_text = tomorrow.format("%Y-%m-%d").to_string();
                    if let Ok(ed) =
                        NaiveDate::parse_from_str(draft.end_date_text.trim(), "%Y-%m-%d")
                    {
                        if ed < tomorrow {
                            draft.end_date_text = draft.date_text.clone();
                        }
                    }
                }
                if date_picker_popup_button(
                    ui,
                    "event_detail_date",
                    &mut cur_d,
                    false,
                    is_zh,
                    p,
                ) {
                    if let Some(d) = cur_d {
                        draft.date_text = d.format("%Y-%m-%d").to_string();
                        if let Ok(ed) =
                            NaiveDate::parse_from_str(draft.end_date_text.trim(), "%Y-%m-%d")
                        {
                            if ed < d {
                                draft.end_date_text = draft.date_text.clone();
                            }
                        }
                    }
                }
            });

            // End date row for multi-day events (e.g. trips, holidays, sprints)
            ui.add_space(6.0);
            let start_for_end = NaiveDate::parse_from_str(draft.date_text.trim(), "%Y-%m-%d")
                .unwrap_or(today);
            let mut cur_end = NaiveDate::parse_from_str(draft.end_date_text.trim(), "%Y-%m-%d")
                .ok()
                .map(|d| d.max(start_for_end))
                .or(Some(start_for_end));
            let span_days = cur_end
                .map(|ed| (ed - start_for_end).num_days().max(0) + 1)
                .unwrap_or(1);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("结束日期 (支持跨天)", "End Date (multi-day)"))
                        .size(12.5)
                        .color(p.muted),
                );
                if span_days > 1 {
                    let span_lbl = if is_zh {
                        format!("共 {span_days} 天")
                    } else {
                        format!("{span_days} days")
                    };
                    ui.label(
                        RichText::new(span_lbl)
                            .font(semibold_font(12.0))
                            .color(p.accent),
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let same_day = cur_end == Some(start_for_end);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.pick("当天", "Same day"),
                    24.0,
                    12.0,
                    if same_day { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if same_day { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if same_day { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.end_date_text = start_for_end.format("%Y-%m-%d").to_string();
                }
                let plus1 = start_for_end + Duration::days(1);
                let is_p1 = cur_end == Some(plus1);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.pick("+1天", "+1d"),
                    24.0,
                    12.0,
                    if is_p1 { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_p1 { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_p1 { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.end_date_text = plus1.format("%Y-%m-%d").to_string();
                }
                let plus2 = start_for_end + Duration::days(2);
                let is_p2 = cur_end == Some(plus2);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.pick("+2天", "+2d"),
                    24.0,
                    12.0,
                    if is_p2 { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_p2 { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_p2 { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.end_date_text = plus2.format("%Y-%m-%d").to_string();
                }
                if date_picker_popup_button(
                    ui,
                    "event_detail_end_date",
                    &mut cur_end,
                    false,
                    is_zh,
                    p,
                ) {
                    if let Some(d) = cur_end {
                        draft.end_date_text = d.max(start_for_end).format("%Y-%m-%d").to_string();
                    }
                }
            });

            ui.add_space(8.0);
            let _ = toggle_switch_row(
                ui,
                &mut draft.all_day,
                i18n.pick("全天日程", "All-day event"),
                p,
            );

            if !draft.all_day {
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    cols[0].label(
                        RichText::new(i18n.pick("开始时间 (HH:MM)", "Start (HH:MM)"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    cols[0].add(
                        egui::TextEdit::singleline(&mut draft.start_time_text)
                            .desired_width(f32::INFINITY),
                    );
                    let mut st =
                        NaiveTime::parse_from_str(draft.start_time_text.trim(), "%H:%M").ok();
                    if time_picker_popup_button(
                        &mut cols[0],
                        "event_detail_start",
                        &mut st,
                        i18n.pick("清除", "Clear"),
                        is_zh,
                        p,
                    ) {
                        draft.start_time_text =
                            st.map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                    }
                    cols[1].label(
                        RichText::new(i18n.pick("结束时间 (HH:MM)", "End (HH:MM)"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    cols[1].add(
                        egui::TextEdit::singleline(&mut draft.end_time_text)
                            .desired_width(f32::INFINITY),
                    );
                    let mut et =
                        NaiveTime::parse_from_str(draft.end_time_text.trim(), "%H:%M").ok();
                    if time_picker_popup_button(
                        &mut cols[1],
                        "event_detail_end",
                        &mut et,
                        i18n.pick("清除", "Clear"),
                        is_zh,
                        p,
                    ) {
                        draft.end_time_text =
                            et.map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                    }
                });
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(
                        RichText::new(i18n.pick("时长：", "Duration:"))
                            .size(11.5)
                            .color(p.muted),
                    );
                    let parsed_st =
                        NaiveTime::parse_from_str(draft.start_time_text.trim(), "%H:%M").ok();
                    let parsed_et =
                        NaiveTime::parse_from_str(draft.end_time_text.trim(), "%H:%M").ok();
                    let cur_mins = parsed_st
                        .zip(parsed_et)
                        .map(|(s, e)| (e - s).num_minutes());
                    for (mins, lbl) in [(30_i64, "30m"), (60, "1h"), (120, "2h")] {
                        let active = cur_mins == Some(mins);
                        if compact_chip_button(
                            ui,
                            None,
                            lbl,
                            22.0,
                            11.0,
                            if active { p.accent_soft } else { p.card_bg },
                            p.card_hover,
                            if active { p.accent } else { p.text_secondary },
                            Stroke::new(1.0_f32, if active { p.accent } else { p.border }),
                        )
                        .clicked()
                        {
                            let base_st = parsed_st
                                .unwrap_or_else(|| NaiveTime::from_hms_opt(9, 0, 0).unwrap());
                            draft.start_time_text = base_st.format("%H:%M").to_string();
                            let new_et = CalendarEvent::clamp_single_day_end_time(base_st, mins);
                            draft.end_time_text = new_et.format("%H:%M").to_string();
                        }
                    }
                });
            }

            ui.add_space(8.0);
            ui.label(RichText::new(i18n.pick("描述 / 备注", "Description")).size(12.5).color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut draft.description)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(14.0);
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter)) {
                save_clicked = true;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("保存 (Ctrl+Enter)", "Save (Ctrl+Enter)"),
                    p,
                )
                .clicked()
                {
                    save_clicked = true;
                }
                if icon_button(
                    ui,
                    Icon::Play,
                    32.0,
                    p.accent,
                    p.accent_soft,
                    i18n.pick("为此日程开启番茄专注", "Start Pomodoro Focus for this event"),
                )
                .clicked()
                {
                    focus_clicked = true;
                }
                if icon_button(
                    ui,
                    Icon::Plus,
                    32.0,
                    p.text_secondary,
                    p.card_hover,
                    i18n.pick("复制日程", "Duplicate event"),
                )
                .clicked()
                {
                    duplicate_clicked = true;
                }
                if icon_button(
                    ui,
                    Icon::Trash,
                    32.0,
                    p.danger,
                    Palette::with_alpha(p.danger, 0.14),
                    i18n.pick("删除日程（8 秒可撤销）", "Delete event (undoable)"),
                )
                .clicked()
                {
                    delete_clicked = true;
                }
            });
            ui.add_space(10.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(6.0);
            ui.label(
                RichText::new(i18n.pick(
                    "切换日程或关闭抽屉时自动保存修改",
                    "Changes auto-save when switching or closing",
                ))
                .size(12.0)
                .color(p.muted),
            );
        });

    if save_clicked {
        let enqueue = platform::has_saved_tokens() && !app.config.calendar_read_only;
        if crate::ui::apply_event_draft_if_dirty(&mut app.cache, &draft, enqueue) {
            app.save_cache();
            if is_caldav_event {
                app.trigger_dav_sync();
            } else {
                app.trigger_all_syncs();
            }
        }
        keep_open = false;
    } else if delete_clicked {
        app.delete_event_with_undo(&draft.event_id, 8);
        keep_open = false;
    } else if duplicate_clicked {
        let enqueue = platform::has_saved_tokens() && !app.config.calendar_read_only;
        let _ = crate::ui::apply_event_draft_if_dirty(&mut app.cache, &draft, enqueue);
        app.duplicate_event_and_sync(&draft.event_id);
    } else if focus_clicked {
        let enqueue = platform::has_saved_tokens() && !app.config.calendar_read_only;
        let _ = crate::ui::apply_event_draft_if_dirty(&mut app.cache, &draft, enqueue);
        if let Some(ev) = app.cache.events.iter().find(|e| e.id == draft.event_id).cloned() {
            app.focus_on_calendar_event(&ev);
        }
    } else if !keep_open {
        let enqueue = platform::has_saved_tokens() && !app.config.calendar_read_only;
        if crate::ui::apply_event_draft_if_dirty(&mut app.cache, &draft, enqueue) {
            app.save_cache();
            if is_caldav_event {
                app.trigger_dav_sync();
            } else {
                app.trigger_all_syncs();
            }
        }
    }

    if keep_open {
        app.event_edit_draft = Some(draft);
    }
}

impl TaskEditDraft {
    pub fn from_task(t: &TaskItem) -> Self {
        Self {
            task_id: t.id.clone(),
            list_id: t.list_id.clone(),
            title: t.title.clone(),
            notes: strip_metadata_from_notes(t.notes.as_deref()).unwrap_or_default(),
            due_text: t
                .due_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            time_text: t
                .reminder_time
                .map(|tm| tm.format("%H:%M").to_string())
                .unwrap_or_default(),
            priority: t.priority,
            quadrant: t.quadrant,
            recurrence: t.recurrence,
            estimate_minutes: t.estimate_minutes,
        }
    }
}

impl EventEditDraft {
    pub fn from_event(ev: &CalendarEvent) -> Self {
        Self {
            event_id: ev.id.clone(),
            summary: ev.summary.clone(),
            description: ev.description.clone().unwrap_or_default(),
            date_text: ev.start_date.format("%Y-%m-%d").to_string(),
            end_date_text: ev.end_date.max(ev.start_date).format("%Y-%m-%d").to_string(),
            start_time_text: ev
                .start_time
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_else(|| "09:00".to_string()),
            end_time_text: ev
                .end_time
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_else(|| "10:00".to_string()),
            all_day: ev.all_day,
        }
    }
}

