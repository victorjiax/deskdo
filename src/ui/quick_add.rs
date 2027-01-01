use crate::model::{TaskPriority, TaskRecurrence};
use crate::nlp::parse_quick_add;
use crate::theme::Palette;
use crate::ui::components::{
    accent_button, list_dot_color, modal_header, modal_scrim, segmented_tabs, soft_badge,
};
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

    if modal_scrim(ctx, "deskdo_quick_add_backdrop", p) {
        should_close = true;
    }

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(360.0, 560.0);
    let top_y = (screen.y * 0.08).clamp(16.0, 64.0);
    let max_h = (screen.y - top_y - 36.0).max(280.0);

    let win_resp = egui::Window::new("deskdo_quick_add_modal")
        .title_bar(false)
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
            if modal_header(
                ui,
                if app.quick_add.create_as_event {
                    Icon::Calendar
                } else {
                    Icon::Plus
                },
                i18n.pick("快速添加", "Quick Add"),
                i18n.pick("关闭 (Esc)", "Close (Esc)"),
                p,
            ) {
                should_close = true;
            }
            ui.add_space(8.0);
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
                            .font(egui::FontId::proportional(13.5))
                            .hint_text(crate::ui::components::soft_hint(
                                i18n.pick(
                                    "输入任务... 空格后输入 # 选清单，如：明天14:30+开会 #工作 !高",
                                    "Type task... space + # picks list, e.g. 14:30+Review tomorrow #Work",
                                ),
                                13.0,
                                p,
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

            // Live `空格 + #` list-picker dropdown popover (scrollable for many lists)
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
                                    .size(12.0)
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
                    "支持自然语言：14:00-16:00开会 · 下午2点到4点 · 1月3日到1月5日出差 · 每天/工作日/每周 · #清单 · !高",
                    "Natural language: 14:00-16:00 meeting · 2pm-4pm · 1/3-1/5 trip · daily · #list · !high",
                ))
                .size(12.0)
                .color(p.muted),
            );

            let effective_end_date = app
                .quick_add
                .manual_end_date
                .or(parsed.end_date)
                .and_then(|ed| effective_date.map(|sd| ed.max(sd)).filter(|&d| d > effective_date.unwrap_or(today)));
            let effective_end_time = if app.quick_add.manual_time.is_none() {
                parsed.end_time
            } else {
                None
            };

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
                                .size(12.0)
                                .color(p.muted),
                        );
                        if !parsed.clean_title.is_empty() {
                            soft_badge(ui, None, &parsed.clean_title, p.text);
                        }
                        if let Some(d) = effective_date {
                            let d_lbl = if let Some(ed) = effective_end_date {
                                format!("{} ~ {}", d.format("%Y-%m-%d"), ed.format("%m-%d"))
                            } else {
                                d.format("%Y-%m-%d").to_string()
                            };
                            soft_badge(ui, Some(Icon::Calendar), &d_lbl, p.accent);
                        }
                        if let Some(t) = effective_time {
                            let t_lbl = if let Some(et) = effective_end_time {
                                format!("{}–{}", t.format("%H:%M"), et.format("%H:%M"))
                            } else {
                                t.format("%H:%M").to_string()
                            };
                            soft_badge(ui, Some(Icon::Clock), &t_lbl, p.warning);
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
            // Row 1: Date (今天 / 明天 / 日期选择 / 无日期)
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new(i18n.pick("日期：", "Date:")).size(12.0).color(p.muted));
                let is_today = app.quick_add.manual_date == Some(today);
                let is_tmr = app.quick_add.manual_date == Some(today + Duration::days(1));
                if crate::ui::components::compact_chip_button(
                    ui,
                    None,
                    i18n.today(),
                    24.0,
                    11.5,
                    if is_today { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_today { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_today { p.accent } else { p.hairline }),
                )
                .clicked()
                {
                    app.quick_add.manual_date = Some(today);
                    if app.quick_add.manual_end_date.is_some_and(|ed| ed < today) {
                        app.quick_add.manual_end_date = None;
                    }
                }
                if crate::ui::components::compact_chip_button(
                    ui,
                    None,
                    i18n.tomorrow(),
                    24.0,
                    11.5,
                    if is_tmr { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_tmr { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_tmr { p.accent } else { p.hairline }),
                )
                .clicked()
                {
                    let tmr = today + Duration::days(1);
                    app.quick_add.manual_date = Some(tmr);
                    if app.quick_add.manual_end_date.is_some_and(|ed| ed < tmr) {
                        app.quick_add.manual_end_date = None;
                    }
                }
                crate::ui::components::date_picker_popup_button(
                    ui,
                    "quick_add_date",
                    &mut app.quick_add.manual_date,
                    !app.quick_add.create_as_event,
                    i18n.is_zh(),
                    p,
                );
                if app.quick_add.create_as_event {
                    let start_d = effective_date.unwrap_or(today);
                    ui.label(
                        RichText::new(i18n.pick("至", "to"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let mut end_d = effective_end_date.or(Some(start_d));
                    if crate::ui::components::date_picker_popup_button(
                        ui,
                        "quick_add_end_date",
                        &mut end_d,
                        false,
                        i18n.is_zh(),
                        p,
                    ) {
                        // Store Some(start_d) explicitly when user picks start_d so it overrides NLP end_date.
                        app.quick_add.manual_end_date = end_d.map(|d| d.max(start_d));
                    }
                    if let Some(ed) = effective_end_date.filter(|&d| d > start_d) {
                        let days = (ed - start_d).num_days() + 1;
                        let lbl = if i18n.is_zh() {
                            format!("共{days}天")
                        } else {
                            format!("{days}d")
                        };
                        ui.label(RichText::new(lbl).size(12.0).color(p.accent));
                        if crate::ui::components::compact_chip_button(
                            ui,
                            None,
                            i18n.pick("单日", "1d"),
                            24.0,
                            12.0,
                            p.card_bg,
                            p.card_hover,
                            p.muted,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            app.quick_add.manual_end_date = Some(start_d);
                        }
                    }
                } else if app.quick_add.manual_date.is_some()
                    && crate::ui::components::compact_chip_button(
                        ui,
                        None,
                        i18n.pick("无日期", "Clear"),
                        24.0,
                        12.0,
                        p.card_bg,
                        p.card_hover,
                        p.muted,
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                {
                    app.quick_add.manual_date = None;
                }
            });

            // Row 2: Time (当前时间 / 时间选择 / 不设时间)
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                use chrono::Timelike;
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new(i18n.pick("时间：", "Time:")).size(12.0).color(p.muted));
                let now_t = Local::now().time();
                let now_hm =
                    chrono::NaiveTime::from_hms_opt(now_t.hour(), now_t.minute(), 0).unwrap_or(now_t);
                let now_lbl = if i18n.is_zh() {
                    format!("当前时间 ({})", now_hm.format("%H:%M"))
                } else {
                    format!("Now ({})", now_hm.format("%H:%M"))
                };
                if crate::ui::components::compact_chip_button(
                    ui,
                    None,
                    &now_lbl,
                    24.0,
                    11.5,
                    p.card_bg,
                    p.card_hover,
                    p.text_secondary,
                    Stroke::new(1.0_f32, p.hairline),
                )
                .clicked()
                {
                    app.quick_add.manual_time = Some(now_hm);
                }
                let clear_time_lbl = if app.quick_add.create_as_event {
                    i18n.pick("全天日程", "All-day")
                } else {
                    i18n.pick("不设时间", "No Time")
                };
                crate::ui::components::time_picker_popup_button(
                    ui,
                    "quick_add_time",
                    &mut app.quick_add.manual_time,
                    clear_time_lbl,
                    i18n.is_zh(),
                    p,
                );
                if app.quick_add.manual_time.is_some()
                    && crate::ui::components::compact_chip_button(
                        ui,
                        None,
                        clear_time_lbl,
                        24.0,
                        11.5,
                        p.card_bg,
                        p.card_hover,
                        p.muted,
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                {
                    app.quick_add.manual_time = None;
                }
            });

            if !app.quick_add.create_as_event {
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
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
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick("优先级：", "Priority:"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let mut cur_prio = effective_priority;
                    if crate::ui::components::pill_selector(
                        ui,
                        &[
                            (TaskPriority::High, i18n.pick("高", "High")),
                            (TaskPriority::Medium, i18n.pick("中", "Med")),
                            (TaskPriority::Low, i18n.pick("低", "Low")),
                        ],
                        &mut cur_prio,
                        p,
                    ) {
                        app.quick_add.manual_priority = Some(cur_prio);
                    }
                });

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
                    let mut cal_opts: Vec<(String, String, Option<egui::Color32>)> = app
                        .cache
                        .calendars
                        .iter()
                        .map(|c| {
                            (
                                c.id.clone(),
                                c.summary.clone(),
                                Some(app.effective_calendar_color(&c.id, &c.color_hex)),
                            )
                        })
                        .collect();
                    if app.is_caldav_enabled() {
                        cal_opts.push((
                            crate::dav::CALDAV_CALENDAR_ID.to_string(),
                            i18n.pick("CalDAV 双向日历", "CalDAV Calendar").to_string(),
                            Some(app.effective_calendar_color(
                                crate::dav::CALDAV_CALENDAR_ID,
                                &app.config.dav.color_hex,
                            )),
                        ));
                    }
                    let (sel_name, sel_dot) = cal_opts
                        .iter()
                        .find(|(id, _, _)| id == &sel_id)
                        .map(|(_, name, dot)| (name.clone(), *dot))
                        .unwrap_or_else(|| ("Primary".to_string(), Some(p.accent)));
                    if let Some(next_id) = crate::ui::components::modern_dropdown(
                        ui,
                        "qa_calendar_combo",
                        &sel_id,
                        &sel_name,
                        sel_dot,
                        &cal_opts,
                        164.0,
                        p,
                    ) {
                        app.quick_add.selected_calendar_id = Some(next_id.clone());
                        if app.config.default_calendar_id != next_id {
                            app.config.default_calendar_id = next_id;
                            app.save_config();
                        }
                    }
                    // When Google is currently unreachable and CalDAV is active, offer 1-click domestic direct fallback
                    let google_down = matches!(
                        app.sync_status,
                        crate::model::SyncStatus::Offline(_) | crate::model::SyncStatus::Error(_)
                    );
                    if google_down
                        && app.is_caldav_enabled()
                        && !sel_id.starts_with("caldav:")
                        && crate::ui::components::compact_chip_button(
                            ui,
                            None,
                            i18n.pick("改存 CalDAV（国内直连）", "Use CalDAV"),
                            22.0,
                            11.0,
                            Palette::with_alpha(p.warning, 0.14),
                            Palette::with_alpha(p.warning, 0.24),
                            p.warning,
                            Stroke::new(1.0_f32, Palette::with_alpha(p.warning, 0.45)),
                        )
                        .on_hover_text(i18n.pick(
                            "Google 当前离线或同步异常，点击将此日程直接保存到国内直连的 CalDAV 日历（不与 Google 重复）",
                            "Google is currently offline — save directly to your bidirectional CalDAV calendar instead",
                        ))
                        .clicked()
                    {
                        let caldav_id = crate::dav::CALDAV_CALENDAR_ID.to_string();
                        app.quick_add.selected_calendar_id = Some(caldav_id.clone());
                        if app.config.default_calendar_id != caldav_id {
                            app.config.default_calendar_id = caldav_id;
                            app.save_config();
                        }
                    }
                } else {
                    ui.label(
                        RichText::new(i18n.pick("目标清单：", "List:"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    let sel_id = app.quick_add.selected_list_id.clone().unwrap_or_default();
                    let list_opts: Vec<(String, String, Option<egui::Color32>)> = app
                        .cache
                        .task_lists
                        .iter()
                        .enumerate()
                        .map(|(idx, l)| (l.id.clone(), l.title.clone(), Some(list_dot_color(idx, p))))
                        .collect();
                    let (sel_name, sel_dot) = list_opts
                        .iter()
                        .find(|(id, _, _)| id == &sel_id)
                        .map(|(_, name, dot)| (name.clone(), *dot))
                        .unwrap_or_else(|| ("My Tasks".to_string(), Some(p.accent)));
                    if let Some(next_id) = crate::ui::components::modern_dropdown(
                        ui,
                        "qa_list_combo",
                        &sel_id,
                        &sel_name,
                        sel_dot,
                        &list_opts,
                        150.0,
                        p,
                    ) {
                        app.quick_add.selected_list_id = Some(next_id);
                    }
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
                            .font(egui::FontId::proportional(12.5))
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text(crate::ui::components::soft_hint(
                                i18n.pick("可选备注（多行）...", "Optional notes (multiline)..."),
                                12.0,
                                p,
                            )),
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
                    .size(12.0)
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
                let mut written_cal_id: Option<String> = None;
                if app.quick_add.create_as_event {
                    let cal_id = app
                        .quick_add
                        .selected_calendar_id
                        .clone()
                        .unwrap_or_else(|| app.default_writable_calendar_id());
                    written_cal_id = Some(cal_id.clone());
                    let date = effective_date.unwrap_or(today);
                    let end_date = app
                        .quick_add
                        .manual_end_date
                        .or(parsed.end_date)
                        .map(|d| d.max(date));
                    let end_time = if app.quick_add.manual_time.is_none() {
                        parsed.end_time
                    } else {
                        None
                    }
                    .or_else(|| {
                        effective_time
                            .map(|st| crate::model::CalendarEvent::clamp_single_day_end_time(st, 60))
                    });
                    let all_day = effective_time.is_none();
                    app.cache.add_calendar_event_range(
                        cal_id,
                        parsed.clean_title,
                        notes,
                        date,
                        end_date,
                        effective_time,
                        end_time,
                        all_day,
                        enqueue && !app.config.calendar_read_only,
                    );
                } else {
                    let list_id = app
                        .quick_add
                        .selected_list_id
                        .clone()
                        .unwrap_or_else(|| app.cache.ensure_default_list());
                    app.cache.add_task_with_options(
                        list_id,
                        parsed.clean_title,
                        notes,
                        effective_date,
                        effective_time,
                        effective_priority,
                        effective_quadrant,
                        effective_recurrence,
                        None,
                        enqueue,
                    );
                }
                app.save_cache();
                if let Some(cal_id) = written_cal_id {
                    app.sync_after_calendar_write(&cal_id);
                } else {
                    app.trigger_all_syncs();
                }
                app.quick_add.input.clear();
                app.quick_add.notes.clear();
                app.quick_add.manual_date = None;
                app.quick_add.manual_end_date = None;
                app.quick_add.manual_time = None;
                app.quick_add.manual_priority = None;
                app.quick_add.manual_quadrant = None;
                app.quick_add.manual_recurrence = TaskRecurrence::None;
                app.quick_add.hash_picker_idx = 0;
                should_close = true;
            }
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if should_close {
        open = false;
    }
    app.quick_add.open = open;
}
