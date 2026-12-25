use crate::model::TaskPriority;
use crate::nlp::parse_quick_add;
use crate::theme::Palette;
use crate::ui::components::{accent_button, segmented_tabs, soft_badge};
use crate::ui::icons::Icon;
use crate::ui::DeskDoApp;
use chrono::{Duration, Local};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

/// Refined Go2Do Quick Add modal with vector segmented mode toggle and live NLP preview.
pub fn render_quick_add_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let today = Local::now().date_naive();
    let mut open = app.quick_add.open;
    let mut should_close = false;
    let mut submitted = false;

    egui::Window::new(i18n.pick("快速添加 · Quick Add", "Quick Add"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 90.0])
        .fixed_size([540.0, 305.0])
        .frame(
            egui::Frame::NONE
                .fill(p.card_bg)
                .stroke(Stroke::new(1.2_f32, Palette::with_alpha(p.accent, 0.75)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(20)),
        )
        .show(ctx, |ui| {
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

            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    let input_resp = ui.add(
                        egui::TextEdit::singleline(&mut app.quick_add.input)
                            .frame(false)
                            .desired_width(f32::INFINITY)
                            .font(egui::FontId::proportional(16.0))
                            .hint_text(i18n.pick(
                                "例：明天下午三点开会 #工作 !高  或  Send proposal tomorrow at 9 am",
                                "e.g. Send proposal tomorrow at 9 am #Work !high",
                            )),
                    );
                    if app.quick_add.focus_requested {
                        input_resp.request_focus();
                        app.quick_add.focus_requested = false;
                    }
                    if input_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submitted = true;
                    }
                });

            let parsed = parse_quick_add(&app.quick_add.input, today);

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

            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(i18n.pick("智能识别：", "Detected:"))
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
            ui.horizontal(|ui| {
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
                    ui.add_space(8.0);
                    ui.label(RichText::new(i18n.pick("象限：", "Quad:")).size(12.0).color(p.muted));
                    for q in crate::model::TaskQuadrant::ALL.iter().copied() {
                        if ui
                            .selectable_label(effective_quadrant == q, q.code())
                            .clicked()
                        {
                            app.quick_add.manual_quadrant = Some(q);
                        }
                    }
                }
            });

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
                    let sel_name = app
                        .cache
                        .task_lists
                        .iter()
                        .find(|l| l.id == sel_id)
                        .map(|l| l.title.clone())
                        .unwrap_or_else(|| "My Tasks".to_string());
                    egui::ComboBox::from_id_salt("qa_list_combo")
                        .selected_text(sel_name)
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
            ui.add(
                egui::TextEdit::singleline(&mut app.quick_add.notes)
                    .desired_width(f32::INFINITY)
                    .hint_text(i18n.pick("可选备注...", "Optional notes...")),
            );

            ui.add_space(12.0);
            if ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter)) {
                submitted = true;
            }

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick(
                        "支持 #清单、!q1~q4 与 !高/!中/!低 · Ctrl+Enter 保存",
                        "Supports #list, !q1~q4 & !high/!med/!low · Ctrl+Enter to save",
                    ))
                    .size(11.0)
                    .color(p.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(ui, Some(Icon::Check), i18n.pick("保存", "Save"), p).clicked()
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
                    app.cache.add_task_in_quadrant(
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
                }
                app.save_cache();
                app.trigger_sync();
                app.quick_add.input.clear();
                app.quick_add.notes.clear();
                app.quick_add.manual_date = None;
                app.quick_add.manual_time = None;
                app.quick_add.manual_priority = None;
                app.quick_add.manual_quadrant = None;
                should_close = true;
            }
        });

    if should_close {
        open = false;
    }
    app.quick_add.open = open;
}
