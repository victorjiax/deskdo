use crate::config::{DesktopCalendarViewMode, ThemePreset};
use crate::model::TaskPriority;
use crate::nlp::parse_quick_add;
use crate::platform::WIDGET_WINDOW_TITLE;
use crate::theme::{parse_hex_color, Palette};
use crate::ui::components::{
    circular_checkbox, discrete_font_size, drive_widget_drag, handle_borderless_window_resize,
    icon_button,
};
use crate::ui::icon::app_icon_data;
use crate::ui::icons::Icon;
use crate::ui::main_window::{month_grid_days, priority_color, shift_month};
use crate::ui::{DeskDoApp, TaskEditDraft};
use chrono::{Datelike, Duration, Local, NaiveDate, Utc};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, RichText, Sense, Stroke, StrokeKind, Vec2,
    ViewportBuilder, ViewportId,
};

fn week_days_containing(anchor: NaiveDate, monday_first: bool) -> [NaiveDate; 7] {
    let offset = if monday_first {
        anchor.weekday().num_days_from_monday() as i64
    } else {
        anchor.weekday().num_days_from_sunday() as i64
    };
    let start = anchor - Duration::days(offset);
    let mut arr = [start; 7];
    for i in 0..7 {
        arr[i] = start + Duration::days(i as i64);
    }
    arr
}

/// Flicker-free DeskCal-style Calendar + Tasks desktop widget (supports Month / Week / Day switching).
/// Uses immutable `widget_boot_pos`/`widget_boot_size` in `ViewportBuilder` so `egui-winit`
/// never sends spurious per-frame resize/reposition commands that cause Windows DWM flicker!
pub fn render_desktop_widget_viewport(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let widget_id = ViewportId::from_hash_of("deskdo_desktop_widget");
    let use_wgl_transparent = !cfg!(windows);
    let builder = ViewportBuilder::default()
        .with_title(WIDGET_WINDOW_TITLE)
        .with_icon(app_icon_data())
        .with_decorations(false)
        .with_transparent(use_wgl_transparent)
        .with_taskbar(false)
        .with_resizable(!app.config.widget.locked)
        .with_position(app.widget_boot_pos)
        .with_inner_size(app.widget_boot_size)
        .with_min_inner_size([280.0, 320.0]);

    ctx.show_viewport_immediate(widget_id, builder, |wctx, _class| {
        let theme_key = (app.config.theme, app.config.accent, p.is_dark);
        if app.applied_widget_theme != Some(theme_key) {
            p.apply_to_ctx(wctx);
            app.applied_widget_theme = Some(theme_key);
        }

        let i18n = app.i18n();
        let today = Local::now().date_naive();
        let opacity = app
            .config
            .widget
            .opacity
            .clamp(crate::config::WIDGET_OPACITY_MIN, 1.0);
        let scale = app.config.widget.font_scale.clamp(0.85, 1.35);

        // Save position/size ONLY for next launch (NEVER mutate widget_boot_pos/size!)
        if let Some(outer) = wctx.input(|i| i.viewport().outer_rect) {
            let new_pos = [outer.min.x, outer.min.y];
            if (new_pos[0] - app.config.widget.pos[0]).abs() > 6.0
                || (new_pos[1] - app.config.widget.pos[1]).abs() > 6.0
            {
                app.config.widget.pos = new_pos;
                app.save_config();
            }
        }
        if let Some(inner) = wctx.input(|i| i.viewport().inner_rect) {
            let new_size = [inner.width(), inner.height()];
            let sz_i = [new_size[0].round() as i32, new_size[1].round() as i32];
            if sz_i != app.widget_last_size {
                app.widget_last_size = sz_i;
                let _ = crate::platform::apply_window_round_region(WIDGET_WINDOW_TITLE, 20.0);
            }
            if (new_size[0] - app.config.widget.size[0]).abs() > 6.0
                || (new_size[1] - app.config.widget.size[1]).abs() > 6.0
            {
                app.config.widget.size = new_size;
                app.save_config();
            }
        }

        // On Windows, native DWM LWA_ALPHA + CreateRoundRectRgn(20px) provides true rounded glass corners!
        let panel_fill = if cfg!(windows) {
            p.sidebar_bg
        } else {
            Palette::with_alpha(p.sidebar_bg, opacity)
        };
        let card_fill = if cfg!(windows) {
            p.card_bg
        } else {
            Palette::with_alpha(p.card_bg, (opacity * 0.92).min(0.98))
        };
        let hover_fill = Palette::with_alpha(p.card_hover, 0.78);
        let outer_margin = if cfg!(windows) {
            Margin::ZERO
        } else {
            Margin::same(4)
        };
        let outer_radius = CornerRadius::same(20);
        let pointer_in_widget = wctx.input(|i| i.pointer.has_pointer());
        let show_top_bar = !app.config.widget.hide_top_bar
            && (!app.config.widget.hover_reveal_top_bar || pointer_in_widget);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(if cfg!(windows) {
                        panel_fill
                    } else {
                        Color32::TRANSPARENT
                    })
                    .inner_margin(outer_margin),
            )
            .show(wctx, |ui| {
                // Register background right-click menu & drag BEFORE children so egui hit-testing
                // always lets calendar cells, checkboxes, buttons, and TextEdit win on top,
                // while dragging ANY non-interactive area moves the widget smoothly!
                let bg_sense = if app.config.widget.locked {
                    Sense::click()
                } else {
                    Sense::click_and_drag()
                };
                let bg_resp = ui.interact(
                    ui.max_rect(),
                    ui.id().with("dwidget_bg_ctx_menu"),
                    bg_sense,
                );
                let mut drag_trigger = !app.config.widget.locked
                    && bg_resp.dragged_by(egui::PointerButton::Primary);
                bg_resp.context_menu(|ui| {
                    if ui
                        .button(i18n.pick("打开 DeskDo 主窗口", "Open DeskDo Main Window"))
                        .clicked()
                    {
                        app.show_and_focus_main(ctx);
                        ui.close_menu();
                    }
                    ui.menu_button(i18n.pick("视图模式（月 / 周 / 天）", "View Mode"), |ui| {
                        for (mode, lbl) in [
                            (DesktopCalendarViewMode::Month, i18n.pick("月视图", "Month")),
                            (DesktopCalendarViewMode::Week, i18n.pick("周视图", "Week")),
                            (DesktopCalendarViewMode::Day, i18n.pick("天视图", "Day")),
                        ] {
                            if ui
                                .selectable_label(app.config.widget.view_mode == mode, lbl)
                                .clicked()
                            {
                                app.config.widget.view_mode = mode;
                                app.save_config();
                                ui.close_menu();
                            }
                        }
                    });
                    let lock_lbl = if app.config.widget.locked {
                        i18n.pick("解锁位置与大小", "Unlock Position & Size")
                    } else {
                        i18n.pick("锁定位置与大小", "Lock Position & Size")
                    };
                    if ui.button(lock_lbl).clicked() {
                        app.config.widget.locked = !app.config.widget.locked;
                        app.widget_style_applied = false;
                        app.save_config();
                        ui.close_menu();
                    }
                    let bar_lbl = if app.config.widget.hide_top_bar {
                        i18n.pick("显示顶栏", "Show Top Bar")
                    } else {
                        i18n.pick("隐藏顶栏（极简模式）", "Hide Top Bar")
                    };
                    if ui.button(bar_lbl).clicked() {
                        app.config.widget.hide_top_bar = !app.config.widget.hide_top_bar;
                        app.save_config();
                        ui.close_menu();
                    }
                    let hover_lbl = if app.config.widget.hover_reveal_top_bar {
                        i18n.pick("关闭悬停显隐顶栏", "Disable Hover-Reveal Top Bar")
                    } else {
                        i18n.pick("开启悬停显隐顶栏", "Enable Hover-Reveal Top Bar")
                    };
                    if ui.button(hover_lbl).clicked() {
                        app.config.widget.hover_reveal_top_bar =
                            !app.config.widget.hover_reveal_top_bar;
                        app.save_config();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button(i18n.pick("切换主题", "Switch Theme"), |ui| {
                        for preset in ThemePreset::ALL.iter().copied() {
                            if ui
                                .selectable_label(app.config.theme == preset, i18n.theme_label(preset))
                                .clicked()
                            {
                                app.config.theme = preset;
                                app.save_config();
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button(i18n.sync_now()).clicked() {
                        app.trigger_all_syncs();
                        ui.close_menu();
                    }
                });

                egui::Frame::NONE
                    .fill(panel_fill)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(outer_radius)
                    .inner_margin(Margin::same(13))
                    .show(ui, |ui| {
                        let view_mode = app.config.widget.view_mode;

                        // ── Top Bar: Dynamic Title + Prev/Today/Next + Embedded 月|周|天 Pill + Controls ──
                        if show_top_bar {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let month = app.widget_calendar_month;
                                let sel_day = app.widget_selected_date;
                                let title = match view_mode {
                                    DesktopCalendarViewMode::Month => {
                                        if i18n.is_zh() {
                                            format!("{}年{:02}月", month.year(), month.month())
                                        } else {
                                            month.format("%b %Y").to_string()
                                        }
                                    }
                                    DesktopCalendarViewMode::Week => {
                                        let wk = week_days_containing(
                                            sel_day,
                                            app.config.week_starts_monday,
                                        );
                                        format!(
                                            "{}–{}",
                                            wk[0].format("%m/%d"),
                                            wk[6].format("%m/%d")
                                        )
                                    }
                                    DesktopCalendarViewMode::Day => {
                                        let wd = i18n.weekday_cn_or_en(sel_day.weekday());
                                        if i18n.is_zh() {
                                            format!("{}月{}日 {wd}", sel_day.month(), sel_day.day())
                                        } else {
                                            format!("{} {wd}", sel_day.format("%b %d"))
                                        }
                                    }
                                };
                                let title_sense = if app.config.widget.locked {
                                    Sense::hover()
                                } else {
                                    Sense::drag()
                                };
                                let title_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(title)
                                            .size(discrete_font_size(14.5 * scale))
                                            .strong()
                                            .color(p.text),
                                    )
                                    .sense(title_sense),
                                );
                                if !app.config.widget.locked {
                                    if title_resp.hovered() {
                                        wctx.set_cursor_icon(egui::CursorIcon::Grab);
                                    }
                                    if title_resp.dragged_by(egui::PointerButton::Primary) {
                                        drag_trigger = true;
                                    }
                                }
                                if icon_button(
                                    ui,
                                    Icon::ChevronLeft,
                                    20.0,
                                    p.muted,
                                    hover_fill,
                                    i18n.pick("上一周期", "Previous"),
                                )
                                .clicked()
                                {
                                    match view_mode {
                                        DesktopCalendarViewMode::Month => {
                                            app.widget_calendar_month = shift_month(month, -1);
                                        }
                                        DesktopCalendarViewMode::Week => {
                                            app.widget_selected_date = sel_day - Duration::days(7);
                                            app.widget_calendar_month = NaiveDate::from_ymd_opt(
                                                app.widget_selected_date.year(),
                                                app.widget_selected_date.month(),
                                                1,
                                            )
                                            .unwrap_or(app.widget_selected_date);
                                        }
                                        DesktopCalendarViewMode::Day => {
                                            app.widget_selected_date = sel_day - Duration::days(1);
                                            app.widget_calendar_month = NaiveDate::from_ymd_opt(
                                                app.widget_selected_date.year(),
                                                app.widget_selected_date.month(),
                                                1,
                                            )
                                            .unwrap_or(app.widget_selected_date);
                                        }
                                    }
                                    wctx.request_repaint();
                                    ctx.request_repaint();
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(i18n.pick("今", "T"))
                                                .size(discrete_font_size(10.5 * scale))
                                                .color(p.accent),
                                        )
                                        .fill(p.accent_soft)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                                {
                                    app.widget_calendar_month = NaiveDate::from_ymd_opt(
                                        today.year(),
                                        today.month(),
                                        1,
                                    )
                                    .unwrap_or(today);
                                    app.widget_selected_date = today;
                                    wctx.request_repaint();
                                    ctx.request_repaint();
                                }
                                if icon_button(
                                    ui,
                                    Icon::ChevronRight,
                                    20.0,
                                    p.muted,
                                    hover_fill,
                                    i18n.pick("下一周期", "Next"),
                                )
                                .clicked()
                                {
                                    match view_mode {
                                        DesktopCalendarViewMode::Month => {
                                            app.widget_calendar_month = shift_month(month, 1);
                                        }
                                        DesktopCalendarViewMode::Week => {
                                            app.widget_selected_date = sel_day + Duration::days(7);
                                            app.widget_calendar_month = NaiveDate::from_ymd_opt(
                                                app.widget_selected_date.year(),
                                                app.widget_selected_date.month(),
                                                1,
                                            )
                                            .unwrap_or(app.widget_selected_date);
                                        }
                                        DesktopCalendarViewMode::Day => {
                                            app.widget_selected_date = sel_day + Duration::days(1);
                                            app.widget_calendar_month = NaiveDate::from_ymd_opt(
                                                app.widget_selected_date.year(),
                                                app.widget_selected_date.month(),
                                                1,
                                            )
                                            .unwrap_or(app.widget_selected_date);
                                        }
                                    }
                                    wctx.request_repaint();
                                    ctx.request_repaint();
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 2.0;
                                        if icon_button(
                                            ui,
                                            Icon::Settings,
                                            21.0,
                                            p.muted,
                                            hover_fill,
                                            i18n.settings(),
                                        )
                                        .clicked()
                                        {
                                            app.show_settings = true;
                                            app.show_and_focus_main(ctx);
                                        }
                                        let lock_ic = if app.config.widget.locked {
                                            Icon::Lock
                                        } else {
                                            Icon::Unlock
                                        };
                                        let lock_col = if app.config.widget.locked {
                                            p.accent
                                        } else {
                                            p.muted
                                        };
                                        if icon_button(
                                            ui,
                                            lock_ic,
                                            21.0,
                                            lock_col,
                                            hover_fill,
                                            i18n.pick(
                                                "锁定/解锁位置与大小",
                                                "Lock/Unlock position & size",
                                            ),
                                        )
                                        .clicked()
                                        {
                                            app.config.widget.locked = !app.config.widget.locked;
                                            app.widget_style_applied = false;
                                            app.save_config();
                                        }

                                        // Embedded Month / Week / Day Segmented Pill (`月 | 周 | 天`)
                                        egui::Frame::NONE
                                            .fill(p.input_bg)
                                            .stroke(Stroke::new(1.0_f32, p.hairline))
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(2, 2))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 1.0;
                                                    for (m, lbl) in [
                                                        (DesktopCalendarViewMode::Day, i18n.pick("天", "D")),
                                                        (DesktopCalendarViewMode::Week, i18n.pick("周", "W")),
                                                        (DesktopCalendarViewMode::Month, i18n.pick("月", "M")),
                                                    ] {
                                                        let active = app.config.widget.view_mode == m;
                                                        let b = egui::Button::new(
                                                            RichText::new(lbl)
                                                                .size(10.5)
                                                                .strong()
                                                                .color(if active {
                                                                    Color32::WHITE
                                                                } else {
                                                                    p.muted
                                                                }),
                                                        )
                                                        .fill(if active {
                                                            p.accent
                                                        } else {
                                                            Color32::TRANSPARENT
                                                        })
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(6))
                                                        .min_size(Vec2::new(20.0, 18.0));
                                                        if ui.add(b).clicked() {
                                                            app.config.widget.view_mode = m;
                                                            app.save_config();
                                                            wctx.request_repaint();
                                                        }
                                                    }
                                                });
                                            });
                                    },
                                );
                            });

                            if app.config.weather.enabled
                                && app.config.weather.show_in_desktop_widget
                            {
                                if let Some(w) = &app.cache.weather {
                                    ui.add_space(3.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        let (ir, _) = ui.allocate_exact_size(
                                            Vec2::splat(13.0),
                                            Sense::hover(),
                                        );
                                        crate::ui::icons::paint_icon(
                                            ui.painter(),
                                            ir,
                                            w.icon(),
                                            p.warning,
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {} · {}",
                                                w.city_name,
                                                w.format_temp(app.config.weather.use_fahrenheit),
                                                w.condition_label(i18n.is_zh()),
                                            ))
                                            .size(discrete_font_size(11.0 * scale))
                                            .color(p.muted),
                                        );
                                    });
                                }
                            }
                            ui.add_space(5.0);
                        }

                        // ── View Mode Body: Month Grid / Week Strip / Day Mode ──
                        match view_mode {
                            DesktopCalendarViewMode::Month => {
                        let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
                        let avail_w = ui.available_width();
                        let cell_w = avail_w / 7.0;
                        let cell_h = 32.0 * scale;

                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (i, wd) in weekdays.iter().enumerate() {
                                    let is_weekend = if app.config.week_starts_monday {
                                        i >= 5
                                    } else {
                                        i == 0 || i == 6
                                    };
                                    let (r, _) = ui.allocate_exact_size(
                                        Vec2::new(cell_w, 17.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().text(
                                        r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        *wd,
                                        egui::FontId::proportional(discrete_font_size(10.5 * scale)),
                                        if is_weekend { p.accent } else { p.muted },
                                    );
                                }
                            });

                            let days = month_grid_days(
                                app.widget_calendar_month,
                                app.config.week_starts_monday,
                            );
                            for week in days.chunks(7) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    for &day in week {
                                        let in_month =
                                            day.month() == app.widget_calendar_month.month();
                                        let is_today = day == today;

                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(cell_w, cell_h),
                                            Sense::click(),
                                        );
                                        if resp.clicked() {
                                            app.widget_selected_date = day;
                                            if day.month() != app.widget_calendar_month.month()
                                                || day.year() != app.widget_calendar_month.year()
                                            {
                                                app.widget_calendar_month =
                                                    NaiveDate::from_ymd_opt(
                                                        day.year(),
                                                        day.month(),
                                                        1,
                                                    )
                                                    .unwrap_or(day);
                                            }
                                            tracing::info!("Calendar widget selected date: {day}");
                                            wctx.request_repaint();
                                            ctx.request_repaint();
                                        }

                                        let is_selected = day == app.widget_selected_date;
                                        let inner = rect.shrink2(Vec2::new(2.5, 1.5));

                                        // Clean non-overlapping highlight geometry:
                                        // - Today + Selected: solid accent rounded pill (never double-nested circle + box!)
                                        // - Selected only: soft accent rounded pill with crisp hairline border
                                        // - Today only: cleanly inset accent circle strictly inside `inner`
                                        if is_today && is_selected {
                                            ui.painter().rect_filled(
                                                inner,
                                                CornerRadius::same(8),
                                                p.accent,
                                            );
                                        } else if is_selected {
                                            ui.painter().rect(
                                                inner,
                                                CornerRadius::same(8),
                                                p.accent_soft,
                                                Stroke::new(
                                                    1.0_f32,
                                                    Palette::with_alpha(p.accent, 0.72),
                                                ),
                                                StrokeKind::Inside,
                                            );
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(
                                                inner,
                                                CornerRadius::same(8),
                                                hover_fill,
                                            );
                                        }

                                        let num_center = Pos2::new(
                                            inner.center().x,
                                            inner.top() + inner.height() * 0.40,
                                        );
                                        if is_today && !is_selected {
                                            let circle_r = (inner.height() * 0.30)
                                                .clamp(7.0, 9.0 * scale);
                                            ui.painter().circle_filled(
                                                num_center,
                                                circle_r,
                                                p.accent,
                                            );
                                        }
                                        ui.painter().text(
                                            num_center,
                                            egui::Align2::CENTER_CENTER,
                                            day.day().to_string(),
                                            egui::FontId::proportional(discrete_font_size(
                                                11.2 * scale,
                                            )),
                                            if is_today {
                                                Color32::WHITE
                                            } else if in_month {
                                                p.text
                                            } else {
                                                Palette::with_alpha(p.muted, 0.40)
                                            },
                                        );

                                        let mut dot_colors: Vec<Color32> = app
                                            .cache
                                            .all_events()
                                            .filter(|e| {
                                                e.occurs_on(day)
                                                    && !app
                                                        .config
                                                        .hidden_calendar_ids
                                                        .contains(&e.calendar_id)
                                            })
                                            .map(|e| parse_hex_color(&e.color_hex))
                                            .take(4)
                                            .collect();

                                        let has_tasks = app
                                            .cache
                                            .tasks
                                            .iter()
                                            .any(|t| t.is_active() && t.due_date == Some(day));
                                        if has_tasks && dot_colors.len() < 4 {
                                            dot_colors.push(p.accent);
                                        }

                                        if !dot_colors.is_empty() {
                                            let spacing = 5.0;
                                            let total_w = (dot_colors.len() as f32 - 1.0) * spacing;
                                            let start_x = inner.center().x - total_w * 0.5;
                                            let dot_y = inner.bottom() - 4.5;
                                            let on_solid_accent = is_today && is_selected;
                                            for (di, col) in dot_colors.into_iter().enumerate() {
                                                let final_col = if on_solid_accent {
                                                    if di == 0 {
                                                        Color32::WHITE
                                                    } else {
                                                        Palette::with_alpha(Color32::WHITE, 0.72)
                                                    }
                                                } else {
                                                    col
                                                };
                                                ui.painter().circle_filled(
                                                    Pos2::new(start_x + di as f32 * spacing, dot_y),
                                                    1.75,
                                                    final_col,
                                                );
                                            }
                                        }
                                    }
                                });
                            }
                        });
                            }
                            DesktopCalendarViewMode::Week => {
                                // Compact 7-day horizontal week strip (click any day to inspect!)
                                let wk = week_days_containing(
                                    app.widget_selected_date,
                                    app.config.week_starts_monday,
                                );
                                let avail_w = ui.available_width();
                                let cell_w = avail_w / 7.0;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    for day in wk {
                                        let is_today = day == today;
                                        let is_sel = day == app.widget_selected_date;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(cell_w, 48.0 * scale),
                                            Sense::click(),
                                        );
                                        if resp.clicked() {
                                            app.widget_selected_date = day;
                                            wctx.request_repaint();
                                            ctx.request_repaint();
                                        }
                                        let inner = rect.shrink2(Vec2::new(2.0, 1.5));
                                        let solid_today = is_today && is_sel;
                                        if solid_today {
                                            ui.painter().rect_filled(
                                                inner,
                                                CornerRadius::same(10),
                                                p.accent,
                                            );
                                        } else if is_sel {
                                            ui.painter().rect(
                                                inner,
                                                CornerRadius::same(10),
                                                p.accent_soft,
                                                Stroke::new(1.2_f32, p.accent),
                                                StrokeKind::Inside,
                                            );
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(
                                                inner,
                                                CornerRadius::same(10),
                                                hover_fill,
                                            );
                                        }
                                        let wd_short = i18n.weekday_cn_or_en(day.weekday());
                                        let short_ch =
                                            wd_short.strip_prefix('周').unwrap_or(wd_short);
                                        ui.painter().text(
                                            Pos2::new(inner.center().x, inner.top() + 10.5),
                                            egui::Align2::CENTER_CENTER,
                                            short_ch,
                                            egui::FontId::proportional(10.0),
                                            if solid_today {
                                                Palette::with_alpha(Color32::WHITE, 0.85)
                                            } else if is_today || is_sel {
                                                p.accent
                                            } else {
                                                p.muted
                                            },
                                        );
                                        ui.painter().text(
                                            Pos2::new(inner.center().x, inner.top() + 25.0),
                                            egui::Align2::CENTER_CENTER,
                                            day.day().to_string(),
                                            egui::FontId::proportional(13.0),
                                            if solid_today {
                                                Color32::WHITE
                                            } else if is_today || is_sel {
                                                p.accent
                                            } else {
                                                p.text
                                            },
                                        );
                                        let cnt = app
                                            .cache
                                            .all_events()
                                            .filter(|e| {
                                                e.occurs_on(day)
                                                    && !app
                                                        .config
                                                        .hidden_calendar_ids
                                                        .contains(&e.calendar_id)
                                            })
                                            .count()
                                            + app
                                                .cache
                                                .tasks
                                                .iter()
                                                .filter(|t| t.is_active() && t.due_date == Some(day))
                                                .count();
                                        if cnt > 0 {
                                            ui.painter().circle_filled(
                                                Pos2::new(inner.center().x, inner.bottom() - 5.0),
                                                1.8,
                                                if solid_today { Color32::WHITE } else { p.accent },
                                            );
                                        }
                                    }
                                });
                            }
                            DesktopCalendarViewMode::Day => {
                                // Pure Day Mode: 100% height dedicated to the selected day's events & tasks!
                            }
                        }

                        ui.add_space(6.0);
                        let (line, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 1.0),
                            Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(line, CornerRadius::ZERO, p.hairline);
                        ui.add_space(6.0);

                        // Keep the quick-add input pinned flush at the bottom with zero blank gap!
                        let sel = app.widget_selected_date;
                        let sp_y = ui.spacing().item_spacing.y;
                        let bottom_input_h = if app.config.widget.show_tasks {
                            (38.0 * scale.max(1.0)) + sp_y * 2.0 + 4.0
                        } else {
                            0.0
                        };
                        let scroll_h = (ui.available_height() - bottom_input_h).max(80.0);

                        egui::ScrollArea::vertical()
                            .id_salt("deskdo_widget_scroll")
                            .auto_shrink([false, false])
                            .min_scrolled_height(scroll_h)
                            .max_height(scroll_h)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.set_min_height(scroll_h);
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}",
                                        sel.format("%m/%d"),
                                        i18n.pick("日程安排", "Schedule")
                                    ))
                                    .size(discrete_font_size(11.5 * scale))
                                    .strong()
                                    .color(p.muted),
                                );
                                ui.add_space(4.0);

                                let day_events: Vec<_> = app
                                    .cache
                                    .all_events()
                                    .filter(|e| {
                                        e.occurs_on(sel)
                                            && !app
                                                .config
                                                .hidden_calendar_ids
                                                .contains(&e.calendar_id)
                                    })
                                    .cloned()
                                    .collect();

                                if day_events.is_empty() {
                                    ui.label(
                                        RichText::new(i18n.pick("当天暂无日程", "No events"))
                                            .size(discrete_font_size(11.5 * scale))
                                            .color(p.muted),
                                    );
                                } else {
                                    for ev in day_events {
                                        let col = parse_hex_color(&ev.color_hex);
                                        egui::Frame::NONE
                                            .fill(card_fill)
                                            .stroke(Stroke::new(1.0_f32, p.hairline))
                                            .corner_radius(CornerRadius::same(9))
                                            .inner_margin(Margin::symmetric(9, 5))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal_top(|ui| {
                                                    let (bar, _) = ui.allocate_exact_size(
                                                        Vec2::new(3.0, 20.0),
                                                        Sense::hover(),
                                                    );
                                                    ui.painter().rect_filled(
                                                        bar,
                                                        CornerRadius::same(2),
                                                        col,
                                                    );
                                                    ui.vertical(|ui| {
                                                        ui.set_width(ui.available_width());
                                                        ui.spacing_mut().item_spacing.y = 1.0;
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&ev.summary)
                                                                    .size(discrete_font_size(
                                                                        12.0 * scale,
                                                                    ))
                                                                    .strong()
                                                                    .color(p.text),
                                                            )
                                                            .wrap(),
                                                        );
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(ev.time_label())
                                                                    .size(discrete_font_size(
                                                                        10.5 * scale,
                                                                    ))
                                                                    .color(p.muted),
                                                            )
                                                            .wrap(),
                                                        );
                                                    });
                                                });
                                            });
                                        ui.add_space(3.0);
                                    }
                                }

                                if app.config.widget.show_tasks {
                                    ui.add_space(7.0);
                                    ui.label(
                                        RichText::new(i18n.pick("待办事项", "Tasks"))
                                            .size(discrete_font_size(11.5 * scale))
                                            .strong()
                                            .color(p.muted),
                                    );
                                    ui.add_space(4.0);

                                    if let Some(undo) = app.pending_undo.clone() {
                                        let secs =
                                            (undo.expires_at - Utc::now()).num_seconds().max(0);
                                        egui::Frame::NONE
                                            .fill(p.accent_soft)
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(9, 4))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} ({}s)",
                                                            i18n.pick("已完成", "Done"),
                                                            secs
                                                        ))
                                                        .size(discrete_font_size(11.0 * scale))
                                                        .color(p.text),
                                                    );
                                                    if ui
                                                        .small_button(
                                                            RichText::new(i18n.pick("撤销", "Undo"))
                                                                .color(p.accent)
                                                                .strong(),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.apply_undo();
                                                    }
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }

                                    let widget_tasks: Vec<_> = app
                                        .cache
                                        .sorted_tasks(|t| {
                                            t.is_active()
                                                && (t.due_date == Some(sel)
                                                    || (sel == today && t.is_overdue(today)))
                                        })
                                        .into_iter()
                                        .cloned()
                                        .collect();

                                    if widget_tasks.is_empty() {
                                        ui.label(
                                            RichText::new(i18n.pick("暂无待办", "All clear"))
                                                .size(discrete_font_size(11.5 * scale))
                                                .color(p.muted),
                                        );
                                    } else {
                                        ui.spacing_mut().item_spacing.y = 5.0;
                                        for t in widget_tasks {
                                            let row_resp = ui
                                                .horizontal_top(|ui| {
                                                    let ring = priority_color(t.priority, p);
                                                    if circular_checkbox(
                                                        ui,
                                                        false,
                                                        ring,
                                                        p.accent,
                                                        17.0 * scale,
                                                    ) {
                                                        app.toggle_task_complete(&t.id, 3);
                                                    }
                                                    let mut rt = RichText::new(&t.title)
                                                        .size(discrete_font_size(12.0 * scale))
                                                        .color(p.text);
                                                    if t.is_overdue(today) {
                                                        rt = rt.color(p.danger);
                                                    }
                                                    ui.add(
                                                        egui::Label::new(rt)
                                                            .wrap()
                                                            .sense(Sense::click()),
                                                    )
                                                })
                                                .inner;
                                            row_resp.context_menu(|ui| {
                                                if ui
                                                    .button(i18n.pick("在主窗编辑", "Edit in Main"))
                                                    .clicked()
                                                {
                                                    app.edit_draft =
                                                        Some(TaskEditDraft::from_task(&t));
                                                    app.event_edit_draft = None;
                                                    app.subtask_input.clear();
                                                    app.show_and_focus_main(ctx);
                                                    ui.close_menu();
                                                }
                                                if ui
                                                    .button(
                                                        RichText::new(i18n.pick("删除", "Delete"))
                                                            .color(p.danger),
                                                    )
                                                    .clicked()
                                                {
                                                    app.cache.delete_task(
                                                        &t.id,
                                                        crate::platform::has_saved_tokens(),
                                                    );
                                                    if app
                                                        .edit_draft
                                                        .as_ref()
                                                        .is_some_and(|d| d.task_id == t.id)
                                                    {
                                                        app.edit_draft = None;
                                                    }
                                                    app.save_cache();
                                                    app.trigger_sync();
                                                    ui.close_menu();
                                                }
                                            });
                                        }
                                    }
                                }
                            });

                        // Pinned bottom quick-add bar (always visible without scrolling!)
                        if app.config.widget.show_tasks {
                            ui.add_space(6.0);
                            egui::Frame::NONE
                                .fill(card_fill)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let resp = ui.add(
                                            egui::TextEdit::singleline(
                                                &mut app.widget_quick_task_input,
                                            )
                                            .frame(false)
                                            .desired_width((ui.available_width() - 48.0).max(80.0))
                                            .hint_text(i18n.pick(
                                                "输入待办，回车添加...",
                                                "Add task, press Enter...",
                                            )),
                                        );
                                        let enter = (resp.lost_focus() || resp.has_focus())
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        let add = ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(i18n.pick("添加", "Add"))
                                                        .size(11.5)
                                                        .strong()
                                                        .color(Color32::WHITE),
                                                )
                                                .fill(p.accent)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(7)),
                                            )
                                            .clicked();
                                        if (add || enter)
                                            && !app.widget_quick_task_input.trim().is_empty()
                                        {
                                            let raw = app.widget_quick_task_input.trim().to_string();
                                            app.widget_quick_task_input.clear();
                                            let parsed = parse_quick_add(&raw, sel);
                                            let list_id = app.cache.ensure_default_list();
                                            app.cache.add_task(
                                                list_id,
                                                parsed.clean_title,
                                                None,
                                                parsed.due_date.or(Some(sel)),
                                                parsed.time,
                                                parsed.priority.unwrap_or(TaskPriority::Medium),
                                                None,
                                                crate::platform::has_saved_tokens(),
                                            );
                                            app.save_cache();
                                            app.trigger_sync();
                                            resp.request_focus();
                                        }
                                    });
                                });
                        }
                    });

                drive_widget_drag(
                    wctx,
                    WIDGET_WINDOW_TITLE,
                    app.config.widget.locked,
                    drag_trigger,
                    &mut app.widget_drag_anchor,
                );
                handle_borderless_window_resize(wctx, ui, app.config.widget.locked, p);
            });
    });
}
