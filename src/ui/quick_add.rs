use crate::model::{TaskPriority, TaskRecurrence};
use crate::nlp::parse_quick_add;
use crate::theme::Palette;
use crate::ui::components::{accent_button, list_dot_color, segmented_tabs, soft_badge};
use crate::ui::icons::Icon;
use crate::ui::DeskDoApp;
use chrono::{Duration, Local};
use eframe::egui::{self, CornerRadius, Margin, Pos2, RichText, Sense, Stroke, Vec2};

/// Detects a trailing `#query` token preceded by start-of-string or whitespace (no spaces after `#`).
pub fn extract_trailing_hash_query(input: &str) -> Option<(usize, &str)> {
    let hash_idx = input.rfind('#')?;
    if hash_idx > 0 {
        let prev_char = input[..hash_idx].chars().next_back()?;
        if !prev_char.is_whitespace() {
            return None;
        }
    }
    let query = &input[hash_idx + 1..];
    if query.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    Some((hash_idx, query))
}

/// Refined Quick Add modal with vector segmented mode toggle, live `空格 + #` list-picker popover,
/// recurrence selector, multiline notes, and live NLP preview.
pub fn render_quick_add_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let today = Local::now().date_naive();
    let mut open = app.quick_add.open;
    let mut should_close = false;
    let mut submitted = false;

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(360.0, 560.0);
    let top_y = (screen.y * 0.08).clamp(16.0, 64.0);
    let max_h = (screen.y - top_y - 36.0).max(280.0);

    egui::Window::new(i18n.pick("快速添加 · Quick Add", "Quick Add"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, [0.0, top_y])
        .default_width(win_w)
        .max_width(win_w)
        .max_height(max_h)
        .frame(
            egui::Frame::NONE
                .fill(p.card_bg)
                .stroke(Stroke::new(1.2_f32, Palette::with_alpha(p.accent, 0.75)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width((win_w - 36.0).max(320.0));
            let (
                parsed,
                effective_date,
                effective_time,
                effective_priority,
                effective_quadrant,
                effective_recurrence,
            ) =
                egui::ScrollArea::vertical()
                    .id_salt("quick_add_body_scroll")
                    .auto_shrink([false, true])
                    .max_height((max_h - 92.0).max(190.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
            segmented_tabs(
                ui,
                &[
                    (false, Icon::Check, i18n.pick("Google Tasks 待办", "Google Task")),
                    (true, Icon::Calendar, i18n.pick("Google 日历日程", "Calendar Event")),
                ],
                &mut app.quick_add.create_as_event,
                p,
            );

            ui.add_space(10.0);

            // Detect active `空格 + #` list-picker popover BEFORE consuming Enter key
            let hash_match = if !app.quick_add.create_as_event {
                extract_trailing_hash_query(&app.quick_add.input)
                    .map(|(idx, q)| (idx, q.to_string()))
            } else {
                None
            };
            let filtered_lists: Vec<(usize, String, String, usize)> =
                if let Some((_, ref query)) = hash_match {
                    let ql = query.to_lowercase();
                    app.cache
                        .task_lists
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| ql.is_empty() || l.title.to_lowercase().contains(&ql))
                        .map(|(i, l)| {
                            let cnt = app
                                .cache
                                .tasks
                                .iter()
                                .filter(|t| t.is_active() && t.list_id == l.id)
                                .count();
                            (i, l.id.clone(), l.title.clone(), cnt)
                        })
                        .collect()
                } else {
                    Vec::new()
                };
            let hash_popover_active = hash_match.is_some() && !filtered_lists.is_empty();

            if hash_popover_active {
                if app.quick_add.hash_picker_idx >= filtered_lists.len() {
                    app.quick_add.hash_picker_idx = 0;
                }
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                    app.quick_add.hash_picker_idx =
                        (app.quick_add.hash_picker_idx + 1) % filtered_lists.len();
                }
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                    app.quick_add.hash_picker_idx = app
                        .quick_add
                        .hash_picker_idx
                        .checked_sub(1)
                        .unwrap_or(filtered_lists.len() - 1);
                }
            } else {
                app.quick_add.hash_picker_idx = 0;
            }

            let mut chosen_list: Option<(usize, String)> = None;
            if hash_popover_active {
                if ui.input_mut(|i| {
                    i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                        || (i.modifiers.is_none()
                            && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
                }) {
                    if let (Some((hash_idx, _)), Some((_, lid, _, _))) = (
                        &hash_match,
                        filtered_lists.get(app.quick_add.hash_picker_idx),
                    ) {
                        chosen_list = Some((*hash_idx, lid.clone()));
                    }
                } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    if let Some((hash_idx, _)) = hash_match {
                        app.quick_add.input.truncate(hash_idx);
                    }
                }
            }

            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(
                    1.0_f32,
                    if hash_popover_active { p.accent } else { p.border },
                ))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    let input_resp = ui.add(
                        egui::TextEdit::singleline(&mut app.quick_add.input)
                            .frame(false)
                            .desired_width(f32::INFINITY)
                            .font(egui::FontId::proportional(16.0))
                            .hint_text(i18n.pick(
                                "输入任务... 空格后输入 # 弹出清单选择，如：明天下午3点开会 #工作 !高",
                                "Type task... space + # opens list picker, e.g. Review tomorrow 3pm #Work !high",
                            )),
                    );
                    if app.quick_add.focus_requested {
                        input_resp.request_focus();
                        app.quick_add.focus_requested = false;
                    }
                    if !hash_popover_active
                        && input_resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        submitted = true;
                    }
                });

            // Live `空格 + #` list-picker dropdown popover (Go2Do style, scrollable for many lists)
            if hash_popover_active {
                if let Some((hash_idx, _)) = &hash_match {
                    ui.add_space(4.0);
                    egui::Frame::NONE
                        .fill(p.sidebar_bg)
                        .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.55)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(i18n.pick(
                                        "选择清单（↑/↓ 切换 · Enter/Tab 确认 · Esc 取消）",
                                        "Pick List (↑/↓ move · Enter/Tab select · Esc cancel)",
                                    ))
                                    .size(10.5)
                                    .color(p.muted),
                                );
                            });
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("qa_hash_picker_scroll")
                                .max_height(132.0)
                                .show(ui, |ui| {
                                    for (row_idx, (list_idx, lid, title, cnt)) in
                                        filtered_lists.iter().enumerate()
                                    {
                                        let is_sel = row_idx == app.quick_add.hash_picker_idx;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 28.0),
                                            Sense::click(),
                                        );
                                        if is_sel || resp.hovered() {
                                            ui.painter().rect_filled(
                                                rect,
                                                CornerRadius::same(7),
                                                if is_sel {
                                                    p.accent_soft
                                                } else {
                                                    p.card_hover
                                                },
                                            );
                                        }
                                        let dot_col = list_dot_color(*list_idx, p);
                                        ui.painter().circle_filled(
                                            Pos2::new(rect.left() + 14.0, rect.center().y),
                                            4.2,
                                            dot_col,
                                        );
                                        ui.painter().text(
                                            Pos2::new(rect.left() + 26.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            title,
                                            egui::FontId::proportional(12.5),
                                            if is_sel { p.text } else { p.text_secondary },
                                        );
                                        if *cnt > 0 {
                                            ui.painter().text(
                                                Pos2::new(rect.right() - 10.0, rect.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                                cnt.to_string(),
                                                egui::FontId::proportional(11.0),
                                                p.muted,
                                            );
                                        }
                                        if resp.hovered() {
                                            app.quick_add.hash_picker_idx = row_idx;
                                        }
                                        if resp.clicked() {
                                            chosen_list = Some((*hash_idx, lid.clone()));
                                        }
                                    }
                                });
                        });
                }
            }

            if let Some((hash_idx, lid)) = chosen_list {
                app.quick_add.selected_list_id = Some(lid);
                let trimmed = app.quick_add.input[..hash_idx].trim_end().to_string();
                app.quick_add.input = if trimmed.is_empty() {
                    String::new()
                } else {
                    format!("{trimmed} ")
                };
                app.quick_add.focus_requested = true;
                app.quick_add.hash_picker_idx = 0;
            }

            let parsed = parse_quick_add(&app.quick_add.input, today);

            if !hash_popover_active {
                if let Some(hint) = &parsed.list_hint {
                    let lower = hint.to_lowercase();
                    if let Some(matched) = app
                        .cache
                        .task_lists
                        .iter()
                        .find(|l| l.title.to_lowercase().contains(&lower))
                    {
                        app.quick_add.selected_list_id = Some(matched.id.clone());
                    }
                }
            }

            let effective_date = app.quick_add.manual_date.or(parsed.due_date);
            let effective_time = app.quick_add.manual_time.or(parsed.time);
            let effective_priority = app
                .quick_add
                .manual_priority
                .or(parsed.priority)
                .unwrap_or(TaskPriority::Medium);
            let effective_quadrant = app
                .quick_add
                .manual_quadrant
                .or(parsed.quadrant)
                .unwrap_or_else(|| {
                    crate::model::TaskQuadrant::infer(effective_priority, effective_date, today)
                });
            let effective_recurrence = if app.quick_add.manual_recurrence != TaskRecurrence::None {
                app.quick_add.manual_recurrence
            } else {
                parsed.recurrence.unwrap_or(TaskRecurrence::None)
            };

            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n.pick(
                    "支持自然语言：明天14:30开会 · 明晚8点 · 3天后 · 12-30 · 每天/工作日/每周一 · #清单 · !高 / !q1",
                    "Natural language: tomorrow 14:30 · in 3 days · 12-30 · daily/weekdays · #list · !high / !q1",
                ))
                .size(10.5)
                .color(p.muted),
            );

            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 22.0;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(i18n.pick("识别结果：", "Detected:"))
                                .size(11.5)
                                .color(p.muted),
                        );
                        if !parsed.clean_title.is_empty() {
                            soft_badge(ui, None, &parsed.clean_title, p.text);
                        }
                        if let Some(d) = effective_date {
                            soft_badge(
                                ui,
                                Some(Icon::Calendar),
                                &d.format("%Y-%m-%d").to_string(),
                                p.accent,
                            );
                        }
                        if let Some(t) = effective_time {
                            soft_badge(
                                ui,
                                Some(Icon::Clock),
                                &t.format("%H:%M").to_string(),
                                p.warning,
                            );
                        }
                        if !app.quick_add.create_as_event {
                            if effective_recurrence != TaskRecurrence::None {
                                soft_badge(
                                    ui,
                                    Some(Icon::Repeat),
                                    effective_recurrence.label(i18n.is_zh()),
                                    p.accent,
                                );
                            }
                            soft_badge(
                                ui,
                                None,
                                effective_quadrant.code(),
                                crate::ui::quadrant_widget::quadrant_color(effective_quadrant, p),
                            );
                        }
                    });
                });

            ui.add_space(8.0);
            ui.spacing_mut().interact_size.y = 26.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(i18n.pick("日期：", "Date:")).size(12.0).color(p.muted));
                if ui.small_button(i18n.today()).clicked() {
                    app.quick_add.manual_date = Some(today);
                }
                if ui.small_button(i18n.tomorrow()).clicked() {
                    app.quick_add.manual_date = Some(today + Duration::days(1));
                }
                if ui.small_button("+3d").clicked() {
                    app.quick_add.manual_date = Some(today + Duration::days(3));
                }
                if ui.small_button(i18n.pick("清除", "Clear")).clicked() {
                    app.quick_add.manual_date = None;
                }
                if !app.quick_add.create_as_event {
                    ui.add_space(6.0);
                    ui.label(RichText::new(i18n.pick("象限：", "Quad:")).size(12.0).color(p.muted));
                    let mut cur_q = effective_quadrant;
                    if crate::ui::components::pill_selector(
                        ui,
                        &[
                            (crate::model::TaskQuadrant::Q1UrgentImportant, "Q1"),
                            (crate::model::TaskQuadrant::Q2NotUrgentImportant, "Q2"),
                            (crate::model::TaskQuadrant::Q3UrgentNotImportant, "Q3"),
                            (crate::model::TaskQuadrant::Q4Neither, "Q4"),
                        ],
                        &mut cur_q,
                        p,
                    ) {
                        app.quick_add.manual_quadrant = Some(cur_q);
                    }
                }
            });

            if !app.quick_add.create_as_event {
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(i18n.pick("重复：", "Repeat:"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let mut cur_rec = effective_recurrence;
                    let is_zh = i18n.is_zh();
                    let rec_items: Vec<(TaskRecurrence, &'static str)> = TaskRecurrence::ALL
                        .iter()
                        .copied()
                        .map(|r| (r, r.label(is_zh)))
                        .collect();
                    if crate::ui::components::pill_selector(ui, &rec_items, &mut cur_rec, p) {
                        app.quick_add.manual_recurrence = cur_rec;
                    }
                });
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if app.quick_add.create_as_event {
                    ui.label(
                        RichText::new(i18n.pick("目标日历：", "Calendar:"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let sel_id = app.quick_add.selected_calendar_id.clone().unwrap_or_default();
                    let sel_name = app
                        .cache
                        .calendars
                        .iter()
                        .find(|c| c.id == sel_id)
                        .map(|c| c.summary.clone())
                        .unwrap_or_else(|| "Primary".to_string());
                    egui::ComboBox::from_id_salt("qa_calendar_combo")
                        .selected_text(sel_name)
                        .show_ui(ui, |ui| {
                            for cal in &app.cache.calendars {
                                ui.selectable_value(
                                    &mut app.quick_add.selected_calendar_id,
                                    Some(cal.id.clone()),
                                    &cal.summary,
                                );
                            }
                        });
                } else {
                    ui.label(
                        RichText::new(i18n.pick("目标清单：", "List:"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let sel_id = app.quick_add.selected_list_id.clone().unwrap_or_default();
                    let sel_info = app
                        .cache
                        .task_lists
                        .iter()
                        .enumerate()
                        .find(|(_, l)| l.id == sel_id)
                        .map(|(idx, l)| (l.title.clone(), list_dot_color(idx, p)))
                        .unwrap_or_else(|| ("My Tasks".to_string(), p.accent));
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 4.0, sel_info.1);
                    egui::ComboBox::from_id_salt("qa_list_combo")
                        .selected_text(sel_info.0)
                        .show_ui(ui, |ui| {
                            for list in &app.cache.task_lists {
                                ui.selectable_value(
                                    &mut app.quick_add.selected_list_id,
                                    Some(list.id.clone()),
                                    &list.title,
                                );
                            }
                        });
                }
            });

            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut app.quick_add.notes)
                            .frame(false)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text(i18n.pick("可选备注（多行）...", "Optional notes (multiline)...")),
                    );
                });
                    (
                        parsed,
                        effective_date,
                        effective_time,
                        effective_priority,
                        effective_quadrant,
                        effective_recurrence,
                    )
                })
                .inner;

            ui.add_space(10.0);
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)) {
                submitted = true;
            }

            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick(
                        "空格+# 选清单 · Ctrl+Enter 立即创建",
                        "Space+# pick list · Ctrl+Enter to create",
                    ))
                    .size(11.0)
                    .color(p.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, Some(Icon::Check), i18n.pick("创建", "Create"), p)
                        .clicked()
                    {
                        submitted = true;
                    }
                });
            });

            if submitted && !app.quick_add.input.trim().is_empty() {
                let notes = if app.quick_add.notes.trim().is_empty() {
                    None
                } else {
                    Some(app.quick_add.notes.trim().to_string())
                };
                let enqueue = crate::platform::has_saved_tokens();
                if app.quick_add.create_as_event {
                    let cal_id = app
                        .quick_add
                        .selected_calendar_id
                        .clone()
                        .or_else(|| app.cache.calendars.first().map(|c| c.id.clone()))
                        .unwrap_or_else(|| "primary".to_string());
                    let date = effective_date.unwrap_or(today);
                    let all_day = effective_time.is_none();
                    app.cache.add_calendar_event(
                        cal_id,
                        parsed.clean_title,
                        notes,
                        date,
                        effective_time,
                        None,
                        all_day,
                        enqueue,
                    );
                } else {
                    let list_id = app
                        .quick_add
                        .selected_list_id
                        .clone()
                        .unwrap_or_else(|| app.cache.ensure_default_list());
                    let created = app.cache.add_task_in_quadrant(
                        list_id,
                        parsed.clean_title,
                        notes,
                        effective_date,
                        effective_time,
                        effective_priority,
                        effective_quadrant,
                        None,
                        enqueue,
                    );
                    if effective_recurrence != TaskRecurrence::None {
                        app.cache.set_task_recurrence(
                            &created.id,
                            effective_recurrence,
                            enqueue,
                        );
                    }
                }
                app.save_cache();
                app.trigger_sync();
                app.quick_add.input.clear();
                app.quick_add.notes.clear();
                app.quick_add.manual_date = None;
                app.quick_add.manual_time = None;
                app.quick_add.manual_priority = None;
                app.quick_add.manual_quadrant = None;
                app.quick_add.manual_recurrence = TaskRecurrence::None;
                app.quick_add.hash_picker_idx = 0;
                should_close = true;
            }
        });

    if should_close {
        open = false;
    }
    app.quick_add.open = open;
}
