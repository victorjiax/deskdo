//! DeskDo Taskbar Calendar Flyout — anchors right above the Windows taskbar clock,
//! combining Mini Month Calendar, Selected Day Tasks & Events, Embedded Pomodoro Focus, and Weather.

use crate::model::TaskRecurrence;
use crate::platform::{self, FLYOUT_WINDOW_TITLE};
use crate::theme::Palette;
use crate::ui::components::{
    circular_checkbox, compact_chip_button, icon_button, soft_badge, time_picker_popup_button,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::main_window::{month_grid_days, priority_color, shift_month};
use crate::ui::{DeskDoApp, TaskEditDraft};
use chrono::{Datelike, Local, NaiveDate, Weekday};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, RichText, Sense, Stroke, StrokeKind, Vec2,
};
use std::time::{Duration as StdDuration, Instant};

pub const FLYOUT_WIDTH: f32 = 380.0;
pub const FLYOUT_HEIGHT: f32 = 590.0;

pub fn render_taskbar_flyout_viewport(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let (wx, wy, ww, wh) =
        platform::primary_work_area_logical().unwrap_or((0.0, 0.0, 1280.0, 760.0));
    let h = FLYOUT_HEIGHT.min((wh - 28.0).max(420.0));
    let w = FLYOUT_WIDTH.min((ww - 24.0).max(320.0));
    let x = if app.flyout_anchor_left {
        wx + 12.0
    } else {
        (wx + ww - w - 12.0).max(wx + 8.0)
    };
    let y = (wy + wh - h - 12.0).max(wy + 8.0);

    let vp_id = egui::ViewportId::from_hash_of("deskdo_taskbar_calendar_flyout");
    let builder = egui::ViewportBuilder::default()
        .with_title(FLYOUT_WINDOW_TITLE)
        .with_decorations(false)
        .with_transparent(!cfg!(windows))
        .with_always_on_top()
        .with_resizable(false)
        .with_taskbar(false)
        .with_position(Pos2::new(x, y))
        .with_inner_size(Vec2::new(w, h));

    let mut close_flyout = false;
    let mut closed_by_blur = false;
    let mut open_main_requested = false;

    ctx.show_viewport_immediate(vp_id, builder, |fctx, _class| {
        let theme_key = (app.config.theme, app.config.accent, p.is_dark);
        if app.applied_flyout_theme != Some(theme_key) {
            p.apply_to_ctx(fctx);
            app.applied_flyout_theme = Some(theme_key);
        }

        if !app.flyout_style_applied {
            if platform::apply_flyout_window_style(FLYOUT_WINDOW_TITLE, p.is_dark, 20.0)
                || !cfg!(windows)
            {
                app.flyout_style_applied = true;
            }
            fctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        // Dismiss on Escape or clicking outside after 450ms open grace window
        if fctx.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested()) {
            close_flyout = true;
        }
        let grace_passed = app
            .flyout_opened_at
            .is_some_and(|t| t.elapsed() > StdDuration::from_millis(450));
        if grace_passed && fctx.input(|i| i.viewport().focused == Some(false)) {
            close_flyout = true;
            closed_by_blur = true;
        }

        // Refresh clock every 15 seconds while open
        fctx.request_repaint_after(StdDuration::from_secs(15));

        let i18n = app.i18n();
        let now = Local::now();
        let today = now.date_naive();

        let outer_frame = egui::Frame::NONE
            .fill(p.sidebar_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(20))
            .inner_margin(Margin::same(14));

        egui::CentralPanel::default()
            .frame(outer_frame)
            .show(fctx, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;

                // ── 1. Compact Unified Header: Clock+Date (left) + Weather Pill + Open/Close (right) ──
                // Merging Weather onto row 1 saves ~48px so Today's Agenda & Tasks never get cramped!
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(now.format("%H:%M").to_string())
                                .size(22.0)
                                .strong()
                                .color(p.text),
                        );
                        let wd = weekday_label(today.weekday(), i18n.is_zh());
                        let mut date_line = if i18n.is_zh() {
                            format!("{}月{}日 · {}", today.month(), today.day(), wd)
                        } else {
                            format!("{}, {}", wd, today.format("%b %d"))
                        };
                        if app.config.show_lunar_calendar {
                            if let Some(l_hdr) = crate::lunar::lunar_header_label(today) {
                                date_line.push_str(" · ");
                                date_line.push_str(&l_hdr);
                            }
                        }
                        ui.label(RichText::new(date_line).size(12.0).color(p.muted));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if icon_button(
                            ui,
                            Icon::Close,
                            24.0,
                            p.muted,
                            p.card_hover,
                            i18n.pick("关闭 (Esc)", "Close (Esc)"),
                        )
                        .clicked()
                        {
                            close_flyout = true;
                        }
                        if icon_button(
                            ui,
                            Icon::ExternalLink,
                            24.0,
                            p.text_secondary,
                            p.card_hover,
                            i18n.pick("打开 DeskDo 主窗口", "Open DeskDo"),
                        )
                        .clicked()
                        {
                            open_main_requested = true;
                            close_flyout = true;
                        }
                        if app.config.weather.enabled && app.config.weather.show_in_flyout {
                            render_flyout_weather_card(app, ui, p);
                        }
                    });
                });

                // ── 2. Mini Month Calendar ──
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let month_title = if i18n.is_zh() {
                                format!(
                                    "{}年{}月",
                                    app.flyout_calendar_month.year(),
                                    app.flyout_calendar_month.month()
                                )
                            } else {
                                app.flyout_calendar_month.format("%B %Y").to_string()
                            };
                            ui.label(RichText::new(month_title).size(13.0).strong().color(p.text));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                if icon_button(
                                    ui,
                                    Icon::ChevronRight,
                                    22.0,
                                    p.text_secondary,
                                    p.card_hover,
                                    "",
                                )
                                .clicked()
                                {
                                    app.flyout_calendar_month =
                                        shift_month(app.flyout_calendar_month, 1);
                                }
                                if compact_chip_button(
                                    ui,
                                    None,
                                    i18n.today(),
                                    22.0,
                                    11.0,
                                    p.accent_soft,
                                    Palette::with_alpha(p.accent, 0.24),
                                    p.accent,
                                    Stroke::NONE,
                                )
                                .clicked()
                                {
                                    app.flyout_selected_date = today;
                                    app.flyout_calendar_month =
                                        NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
                                            .unwrap_or(today);
                                }
                                if icon_button(
                                    ui,
                                    Icon::ChevronLeft,
                                    22.0,
                                    p.text_secondary,
                                    p.card_hover,
                                    "",
                                )
                                .clicked()
                                {
                                    app.flyout_calendar_month =
                                        shift_month(app.flyout_calendar_month, -1);
                                }
                            });
                        });

                        ui.add_space(4.0);
                        let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
                        let grid_w = ui.available_width();
                        let cell_w = (grid_w / 7.0).floor();
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for (wi, wd) in weekdays.iter().enumerate() {
                                let is_wk = if app.config.week_starts_monday {
                                    wi >= 5
                                } else {
                                    wi == 0 || wi == 6
                                };
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::new(cell_w, 16.0), Sense::hover());
                                ui.painter().text(
                                    r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    *wd,
                                    egui::FontId::proportional(11.0),
                                    if is_wk {
                                        Palette::with_alpha(p.accent, 0.85)
                                    } else {
                                        p.muted
                                    },
                                );
                            }
                        });

                        let show_lunar = app.config.show_lunar_calendar;
                        let row_h = if show_lunar { 33.0 } else { 28.0 };
                        let days =
                            month_grid_days(app.flyout_calendar_month, app.config.week_starts_monday);
                        let cur_month = app.flyout_calendar_month.month();
                        for row in 0..6 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                for col in 0..7 {
                                    let d = days[row * 7 + col];
                                    let is_cur = d.month() == cur_month;
                                    let is_today = d == today;
                                    let is_sel = d == app.flyout_selected_date;
                                    let is_wk = matches!(
                                        d.weekday(),
                                        chrono::Weekday::Sat | chrono::Weekday::Sun
                                    );
                                    let has_ev = app.cache.all_events().any(|e| {
                                        e.occurs_on(d)
                                            && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                                    });
                                    let has_task = app
                                        .cache
                                        .tasks
                                        .iter()
                                        .any(|t| t.is_active() && t.due_date == Some(d));

                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(cell_w, row_h),
                                        Sense::click(),
                                    );
                                    let inner = rect.shrink(1.5);
                                    if is_today {
                                        ui.painter().rect_filled(
                                            inner,
                                            CornerRadius::same(8),
                                            p.accent,
                                        );
                                    } else if is_sel {
                                        ui.painter().rect(
                                            inner,
                                            CornerRadius::same(8),
                                            p.accent_soft,
                                            Stroke::new(1.2_f32, p.accent),
                                            StrokeKind::Inside,
                                        );
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(
                                            inner,
                                            CornerRadius::same(8),
                                            p.card_hover,
                                        );
                                    }

                                    let fg = if is_today {
                                        Color32::WHITE
                                    } else if is_cur {
                                        if is_wk {
                                            Palette::with_alpha(p.accent, 0.90)
                                        } else {
                                            p.text
                                        }
                                    } else {
                                        Palette::with_alpha(p.muted, 0.50)
                                    };
                                    if app.config.show_holiday_badges {
                                        if let Some(hk) = crate::lunar::legal_holiday_badge(d) {
                                            let hc = if is_today {
                                                Palette::with_alpha(Color32::WHITE, 0.90)
                                            } else {
                                                match hk {
                                                    crate::lunar::HolidayKind::Rest => p.emerald(),
                                                    crate::lunar::HolidayKind::Work => p.amber(),
                                                }
                                            };
                                            ui.painter().text(
                                                Pos2::new(inner.right() - 2.0, inner.top() + 5.5),
                                                egui::Align2::RIGHT_CENTER,
                                                hk.short_label(i18n.is_zh()),
                                                egui::FontId::proportional(7.5),
                                                hc,
                                            );
                                        }
                                    }
                                    ui.painter().text(
                                        Pos2::new(
                                            inner.center().x,
                                            inner.top() + inner.height() * if show_lunar { 0.30 } else { 0.40 },
                                        ),
                                        egui::Align2::CENTER_CENTER,
                                        d.day().to_string(),
                                        egui::FontId::proportional(11.0),
                                        fg,
                                    );

                                    if show_lunar {
                                        if let Some((ltxt, is_fest)) =
                                            crate::lunar::lunar_cell_label(d)
                                        {
                                            let lcol = if is_today {
                                                Palette::with_alpha(Color32::WHITE, 0.85)
                                            } else if !is_cur {
                                                Palette::with_alpha(p.muted, 0.36)
                                            } else if is_fest {
                                                p.accent
                                            } else {
                                                Palette::with_alpha(p.muted, 0.78)
                                            };
                                            ui.painter().text(
                                                Pos2::new(
                                                    inner.center().x,
                                                    inner.top() + inner.height() * 0.68,
                                                ),
                                                egui::Align2::CENTER_CENTER,
                                                ltxt,
                                                egui::FontId::proportional(8.2),
                                                lcol,
                                            );
                                        }
                                    }

                                    if has_ev || has_task {
                                        let dy = inner.bottom() - 2.6;
                                        if has_ev && has_task {
                                            ui.painter().circle_filled(
                                                Pos2::new(inner.center().x - 2.6, dy),
                                                1.5,
                                                if is_today { Color32::WHITE } else { p.accent },
                                            );
                                            ui.painter().circle_filled(
                                                Pos2::new(inner.center().x + 2.6, dy),
                                                1.5,
                                                if is_today {
                                                    Palette::with_alpha(Color32::WHITE, 0.78)
                                                } else {
                                                    p.warning
                                                },
                                            );
                                        } else {
                                            ui.painter().circle_filled(
                                                Pos2::new(inner.center().x, dy),
                                                1.5,
                                                if is_today {
                                                    Color32::WHITE
                                                } else if has_ev {
                                                    p.accent
                                                } else {
                                                    p.warning
                                                },
                                            );
                                        }
                                    }

                                    if resp.double_clicked() {
                                        app.flyout_selected_date = d;
                                        app.flyout_quick_is_event = true;
                                        app.flyout_focus_quick_input = true;
                                    } else if resp.clicked() {
                                        app.flyout_selected_date = d;
                                        if d.month() != cur_month {
                                            app.flyout_calendar_month =
                                                NaiveDate::from_ymd_opt(d.year(), d.month(), 1)
                                                    .unwrap_or(d);
                                        }
                                    }
                                }
                            });
                        }
                    });

                // ── 3. Embedded Compact Pomodoro Focus Bar ──
                render_flyout_pomodoro_bar(app, ui, p);

                // ── 4. Selected Day Events & Tasks + Quick Add ──
                let sel = app.flyout_selected_date;
                ui.horizontal(|ui| {
                    let hdr = if sel == today {
                        i18n.pick("今日日程与任务", "Today's Schedule & Tasks").to_string()
                    } else {
                        format!(
                            "{} {}",
                            sel.format("%m/%d"),
                            i18n.pick("日程与任务", "Schedule & Tasks")
                        )
                    };
                    ui.label(RichText::new(hdr).size(12.0).strong().color(p.text_secondary));
                });

                // Quick add input right inside flyout (supports both Task & Event + Time Picker!)
                let is_zh = i18n.is_zh();
                egui::Frame::NONE
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let mode_lbl = if app.flyout_quick_is_event {
                                i18n.pick("日程", "Evt")
                            } else {
                                i18n.pick("待办", "Task")
                            };
                            let mode_col = if app.flyout_quick_is_event {
                                p.success
                            } else {
                                p.accent
                            };
                            if compact_chip_button(
                                ui,
                                None,
                                mode_lbl,
                                22.0,
                                10.5,
                                Palette::with_alpha(mode_col, 0.16),
                                Palette::with_alpha(mode_col, 0.26),
                                mode_col,
                                Stroke::new(1.0_f32, Palette::with_alpha(mode_col, 0.40)),
                            )
                            .on_hover_text(i18n.pick(
                                "点击切换「待办」或「日程」",
                                "Switch between Task and Event",
                            ))
                            .clicked()
                            {
                                app.flyout_quick_is_event = !app.flyout_quick_is_event;
                            }
                            let clear_lbl = if app.flyout_quick_is_event {
                                i18n.pick("全天日程", "All day")
                            } else {
                                i18n.pick("不设时间", "No time")
                            };
                            time_picker_popup_button(
                                ui,
                                "flyout_quick_time",
                                &mut app.flyout_quick_time,
                                clear_lbl,
                                is_zh,
                                p,
                            );
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut app.flyout_quick_input)
                                    .frame(false)
                                    .font(egui::FontId::proportional(12.0))
                                    .desired_width((ui.available_width() - 26.0).max(60.0))
                                    .hint_text(crate::ui::components::soft_hint(
                                        if app.flyout_quick_is_event {
                                            i18n.pick("回车添加日程...", "Add event...")
                                        } else {
                                            i18n.pick("回车添加待办...", "Add task...")
                                        },
                                        12.0,
                                        p,
                                    )),
                            );
                            if app.flyout_focus_quick_input {
                                app.flyout_focus_quick_input = false;
                                r.request_focus();
                            }
                            let enter = (r.lost_focus() || r.has_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let click = icon_button(
                                ui,
                                Icon::Plus,
                                20.0,
                                p.accent,
                                p.accent_soft,
                                "",
                            )
                            .clicked();
                            if (enter || click) && !app.flyout_quick_input.trim().is_empty() {
                                let raw = app.flyout_quick_input.trim().to_string();
                                app.flyout_quick_input.clear();
                                if app.flyout_quick_is_event {
                                    let parsed = crate::nlp::parse_quick_add(&raw, today);
                                    let ev_date = if parsed.date_explicit {
                                        parsed.due_date.unwrap_or(sel)
                                    } else {
                                        sel
                                    };
                                    let start_t =
                                        app.flyout_quick_time.or(parsed.time);
                                    let all_day = start_t.is_none();
                                    let end_t = if app.flyout_quick_time.is_none() {
                                        parsed.end_time
                                    } else {
                                        None
                                    }
                                    .or_else(|| {
                                        start_t.map(|st| {
                                            crate::model::CalendarEvent::clamp_single_day_end_time(
                                                st, 60,
                                            )
                                        })
                                    });
                                    let end_d = parsed.end_date.map(|d| d.max(ev_date));
                                    let cal_id = app.default_writable_calendar_id();
                                    let title = if parsed.clean_title.trim().is_empty() {
                                        raw
                                    } else {
                                        parsed.clean_title
                                    };
                                    let enqueue = platform::has_saved_tokens()
                                        && !app.config.calendar_read_only;
                                    app.cache.add_calendar_event_range(
                                        cal_id.clone(),
                                        title,
                                        None,
                                        ev_date,
                                        end_d,
                                        start_t,
                                        end_t,
                                        all_day,
                                        enqueue,
                                    );
                                    app.flyout_quick_time = None;
                                    app.save_cache();
                                    app.sync_after_calendar_write(&cal_id);
                                } else if app
                                    .cache
                                    .add_task_from_quick_text_with_overrides(
                                        &raw,
                                        today,
                                        None,
                                        Some(sel),
                                        None,
                                        None,
                                        app.flyout_quick_time,
                                        None,
                                        None,
                                        platform::has_saved_tokens(),
                                    )
                                    .is_some()
                                {
                                    app.flyout_quick_time = None;
                                    app.save_cache();
                                    app.trigger_all_syncs();
                                }
                            }
                        });
                    });

                egui::ScrollArea::vertical()
                    .id_salt("flyout_agenda_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.0;

                        let day_events: Vec<_> = app
                            .cache
                            .all_events()
                            .filter(|e| {
                                e.occurs_on(sel)
                                    && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                            })
                            .cloned()
                            .collect();

                        let now_time = Local::now().time();
                        for ev in &day_events {
                            let col =
                                app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                            let meeting = crate::model::ics::extract_meeting_url(ev);
                            let cd = ev.countdown_badge(today, now_time, i18n.is_zh());
                            egui::Frame::NONE
                                .fill(p.card_bg)
                                .stroke(Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (bar, _) = ui.allocate_exact_size(
                                            Vec2::new(3.0, 22.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(bar, CornerRadius::same(2), col);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let ev_lbl = ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(&ev.summary)
                                                            .size(12.0)
                                                            .strong()
                                                            .color(p.text),
                                                    )
                                                    .truncate()
                                                    .sense(Sense::click()),
                                                )
                                                .on_hover_text(i18n.pick(
                                                    "点击在主窗口打开日程详情 · 右键顺延或删除",
                                                    "Click to open in main window · Right-click for actions",
                                                ));
                                            if ev_lbl.clicked() {
                                                app.active_tab = crate::ui::MainTab::Calendar;
                                                app.main_selected_date = ev.start_date;
                                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                                    ev.start_date.year(),
                                                    ev.start_date.month(),
                                                    1,
                                                )
                                                .unwrap_or(ev.start_date);
                                                app.open_event_detail(ev);
                                                open_main_requested = true;
                                                close_flyout = true;
                                            }
                                            let ev_editable = !(ev.id.starts_with("ics:")
                                                || ev.calendar_id.starts_with("ics:")
                                                || (ev.calendar_id.starts_with("caldav:")
                                                    && crate::model::ics::is_rrule_expanded_event_id(
                                                        &ev.id,
                                                    )));
                                            ev_lbl.context_menu(|ui| {
                                                if ui
                                                    .button(i18n.pick("在主窗口查看详情", "Open Details"))
                                                    .clicked()
                                                {
                                                    app.active_tab = crate::ui::MainTab::Calendar;
                                                    app.main_selected_date = ev.start_date;
                                                    app.open_event_detail(ev);
                                                    open_main_requested = true;
                                                    close_flyout = true;
                                                    ui.close();
                                                }
                                                if ev_editable {
                                                    if ui
                                                        .button(i18n.pick("顺延到明天", "Move to Tomorrow"))
                                                        .clicked()
                                                    {
                                                        app.reschedule_event_to_date(
                                                            &ev.id,
                                                            today + chrono::Duration::days(1),
                                                        );
                                                        ui.close();
                                                    }
                                                    if ui
                                                        .button(
                                                            RichText::new(
                                                                i18n.pick("删除日程（可撤销）", "Delete Event"),
                                                            )
                                                            .color(p.danger),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.delete_event_with_undo(&ev.id, 8);
                                                        ui.close();
                                                    }
                                                }
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                let mut meta = ev.time_label();
                                                if let Some(span) =
                                                    ev.day_span_label(sel, i18n.is_zh())
                                                {
                                                    if !meta.is_empty() {
                                                        meta.push_str(" · ");
                                                    }
                                                    meta.push_str(&span);
                                                }
                                                ui.label(
                                                    RichText::new(meta)
                                                        .size(12.0)
                                                        .color(p.muted),
                                                );
                                                if let Some((cd_txt, is_now)) = &cd {
                                                    let badge_c = if *is_now { p.danger } else { p.accent };
                                                    egui::Frame::NONE
                                                        .fill(Palette::with_alpha(badge_c, 0.14))
                                                        .corner_radius(CornerRadius::same(5))
                                                        .inner_margin(Margin::symmetric(5, 1))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(cd_txt)
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(badge_c),
                                                            );
                                                        });
                                                }
                                            });
                                        });
                                        if let Some(url) = meeting {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if icon_button(
                                                        ui,
                                                        Icon::ExternalLink,
                                                        20.0,
                                                        p.accent,
                                                        p.accent_soft,
                                                        i18n.pick("打开会议链接", "Join meeting"),
                                                    )
                                                    .clicked()
                                                    {
                                                        let _ = open::that(&url);
                                                    }
                                                },
                                            );
                                        }
                                    });
                                });
                        }

                        let mut day_tasks: Vec<_> = app
                            .cache
                            .tasks
                            .iter()
                            .filter(|t| {
                                !t.deleted
                                    && t.parent_id.is_none()
                                    && (app.config.show_completed_tasks || !t.is_completed())
                                    && (t.due_date == Some(sel)
                                        || (sel == today && t.is_overdue(today)))
                            })
                            .cloned()
                            .collect();
                        day_tasks.sort_by(|a, b| {
                            a.is_completed()
                                .cmp(&b.is_completed())
                                .then_with(|| a.reminder_time.cmp(&b.reminder_time))
                        });

                        for t in &day_tasks {
                            egui::Frame::NONE
                                .fill(p.card_bg)
                                .stroke(Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let ring = priority_color(t.priority, p);
                                        if circular_checkbox(
                                            ui,
                                            t.is_completed(),
                                            ring,
                                            p.accent,
                                            17.0,
                                        ) {
                                            app.toggle_task_complete(&t.id, 5);
                                        }
                                        let mut rt = RichText::new(&t.title).size(12.0);
                                        if t.is_completed() {
                                            rt = rt.strikethrough().color(p.muted);
                                        } else {
                                            rt = rt.color(p.text);
                                        }
                                        let t_lbl = ui
                                            .add(
                                                egui::Label::new(rt)
                                                    .truncate()
                                                    .sense(Sense::click()),
                                            )
                                            .on_hover_text(i18n.pick(
                                                "点击在主窗口编辑 · 右键顺延到明天或删除",
                                                "Click to edit in main window · Right-click to postpone/delete",
                                            ));
                                        if t_lbl.clicked() {
                                            app.edit_draft = Some(TaskEditDraft::from_task(t));
                                            open_main_requested = true;
                                            close_flyout = true;
                                        }
                                        t_lbl.context_menu(|ui| {
                                            if ui
                                                .button(i18n.pick("顺延到明天", "Postpone to Tomorrow"))
                                                .clicked()
                                            {
                                                let tmrw = today + chrono::Duration::days(1);
                                                if app.cache.set_task_due_date(
                                                    &t.id,
                                                    Some(tmrw),
                                                    platform::has_saved_tokens(),
                                                ) {
                                                    app.save_cache();
                                                    app.trigger_all_syncs();
                                                }
                                                ui.close();
                                            }
                                            if ui
                                                .button(
                                                    RichText::new(
                                                        i18n.pick("删除任务（可撤销）", "Delete Task"),
                                                    )
                                                    .color(p.danger),
                                                )
                                                .clicked()
                                            {
                                                app.delete_task_with_undo(&t.id, 8);
                                                ui.close();
                                            }
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                if icon_button(
                                                    ui,
                                                    Icon::Play,
                                                    20.0,
                                                    p.accent,
                                                    p.accent_soft,
                                                    i18n.pick("专注此任务", "Focus this task"),
                                                )
                                                .clicked()
                                                {
                                                    app.pomodoro.focus_on_task_with_id(
                                                        Some(t.id.clone()),
                                                        t.title.clone(),
                                                    );
                                                    app.sync_tray_tooltip();
                                                }
                                                if let Some(rt) = t.reminder_time {
                                                    soft_badge(
                                                        ui,
                                                        None,
                                                        &rt.format("%H:%M").to_string(),
                                                        p.accent,
                                                    );
                                                }
                                                if t.recurrence != TaskRecurrence::None {
                                                    soft_badge(
                                                        ui,
                                                        Some(Icon::Repeat),
                                                        t.recurrence.label(is_zh),
                                                        p.accent,
                                                    );
                                                }
                                            },
                                        );
                                    });
                                });
                        }

                        if day_events.is_empty() && day_tasks.is_empty() {
                            ui.add_space(10.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(i18n.pick(
                                        "这一天很清闲，没有安排日程或待办",
                                        "Clear day — no events or tasks",
                                    ))
                                    .size(11.5)
                                    .color(p.muted),
                                );
                            });
                        }
                    });
            });
    });

    if close_flyout {
        app.flyout_open = false;
        app.flyout_style_applied = false;
        app.flyout_opened_at = None;
        app.flyout_closed_at = if closed_by_blur {
            Some(Instant::now())
        } else {
            None
        };
    }
    if open_main_requested {
        app.show_and_focus_main(ctx);
    }
}

fn render_flyout_weather_card(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let use_f = app.config.weather.use_fahrenheit;
    let snap = app.cache.weather.clone();
    let (icon, icon_col, text, hover_tip) = if let Some(w) = snap {
        let temp = w.format_temp(use_f);
        let cond = w.condition_label(i18n.is_zh());
        let label = format!("{} {temp}", w.city_name);
        let tip = if i18n.is_zh() {
            format!(
                "{} {} · {}（点击刷新实时天气）",
                w.city_name, temp, cond
            )
        } else {
            format!(
                "{} {} · {} (Click to refresh live weather)",
                w.city_name, temp, cond
            )
        };
        (w.icon(), p.warning, label, tip)
    } else {
        (
            Icon::CloudSun,
            p.muted,
            i18n.pick("天气", "Weather").to_string(),
            i18n.pick("点击刷新实时天气", "Click to refresh live weather")
                .to_string(),
        )
    };

    // Custom-painted 24px pill: strictly left-to-right even inside a right_to_left parent,
    // and vertically aligned pixel-for-pixel with the 24px action buttons beside it.
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(text, font, p.text);
    let max_text_w = 132.0_f32;
    let text_w = galley.size().x.min(max_text_w);
    let pill_w = (8.0 + 13.0 + 5.0 + text_w + 8.0).clamp(62.0, 166.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(pill_w, 24.0), Sense::click());
    let bg = if resp.hovered() {
        p.card_hover
    } else {
        p.card_bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        bg,
        Stroke::new(1.0_f32, p.hairline),
        StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(
        Pos2::new(rect.left() + 8.0 + 6.5, rect.center().y),
        Vec2::splat(13.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, icon_col);
    let text_clip = egui::Rect::from_min_max(
        Pos2::new(icon_rect.right() + 5.0, rect.top()),
        Pos2::new(rect.right() - 7.0, rect.bottom()),
    );
    let text_pos = Pos2::new(
        text_clip.left(),
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter()
        .with_clip_rect(text_clip)
        .galley(text_pos, galley, p.text);

    if resp.on_hover_text(hover_tip).clicked() {
        app.trigger_weather_refresh();
    }
}

fn render_flyout_pomodoro_bar(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let pomo_col = if app.pomodoro.running {
        if app.pomodoro.is_break {
            p.success
        } else {
            p.danger
        }
    } else {
        p.accent
    };
    egui::Frame::NONE
        .fill(if app.pomodoro.running {
            Palette::with_alpha(pomo_col, 0.14)
        } else {
            p.card_bg
        })
        .stroke(Stroke::new(
            1.0_f32,
            if app.pomodoro.running {
                Palette::with_alpha(pomo_col, 0.45)
            } else {
                p.hairline
            },
        ))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint_icon(ui.painter(), ir, Icon::Focus, pomo_col);
                ui.label(
                    RichText::new(app.pomodoro.formatted())
                        .size(15.0)
                        .strong()
                        .color(if app.pomodoro.running { pomo_col } else { p.text }),
                );
                let title = app
                    .pomodoro
                    .task_title
                    .as_deref()
                    .unwrap_or_else(|| i18n.pick("番茄专注", "Pomodoro Focus"));
                ui.add(
                    egui::Label::new(RichText::new(title).size(11.5).color(p.text_secondary))
                        .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if icon_button(
                        ui,
                        Icon::Sync,
                        22.0,
                        p.muted,
                        p.card_hover,
                        i18n.pick("重置", "Reset"),
                    )
                    .clicked()
                    {
                        app.pomodoro.reset();
                    }
                    if icon_button(
                        ui,
                        if app.pomodoro.running {
                            Icon::Pause
                        } else {
                            Icon::Play
                        },
                        22.0,
                        pomo_col,
                        Palette::with_alpha(pomo_col, 0.18),
                        if app.pomodoro.running {
                            i18n.pick("暂停", "Pause")
                        } else {
                            i18n.pick("开始专注", "Start Focus")
                        },
                    )
                    .clicked()
                    {
                        app.pomodoro.toggle();
                        app.sync_tray_tooltip();
                    }
                });
            });
        });
}

fn weekday_label(wd: Weekday, is_zh: bool) -> &'static str {
    match (wd, is_zh) {
        (Weekday::Mon, true) => "周一",
        (Weekday::Tue, true) => "周二",
        (Weekday::Wed, true) => "周三",
        (Weekday::Thu, true) => "周四",
        (Weekday::Fri, true) => "周五",
        (Weekday::Sat, true) => "周六",
        (Weekday::Sun, true) => "周日",
        (Weekday::Mon, false) => "Monday",
        (Weekday::Tue, false) => "Tuesday",
        (Weekday::Wed, false) => "Wednesday",
        (Weekday::Thu, false) => "Thursday",
        (Weekday::Fri, false) => "Friday",
        (Weekday::Sat, false) => "Saturday",
        (Weekday::Sun, false) => "Sunday",
    }
}

pub fn toggle_flyout(app: &mut DeskDoApp) {
    if app.flyout_open {
        app.flyout_open = false;
        app.flyout_style_applied = false;
        app.flyout_opened_at = None;
        app.flyout_closed_at = None;
    } else {
        if app
            .flyout_closed_at
            .is_some_and(|t| t.elapsed() < StdDuration::from_millis(350))
        {
            app.flyout_closed_at = None;
            return;
        }
        let today = Local::now().date_naive();
        app.flyout_open = true;
        app.flyout_style_applied = false;
        app.flyout_opened_at = Some(Instant::now());
        app.flyout_closed_at = None;
        app.flyout_selected_date = today;
        app.flyout_calendar_month =
            NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    }
}
