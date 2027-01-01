use crate::config::{DesktopCalendarViewMode, ThemePreset, CALENDAR_WIDGET_MIN_SIZE};
use crate::model::TaskRecurrence;
use crate::platform::{QUADRANT_WIDGET_WINDOW_TITLE, WIDGET_WINDOW_TITLE};
use crate::theme::Palette;
use crate::ui::components::{
    circular_checkbox, compact_chip_button, date_picker_popup_button, discrete_font_size,
    drive_widget_drag, handle_borderless_window_resize, icon_button,
    paint_widget_snap_edge_highlights, pill_chip, render_widget_resize_move_hud, soft_badge,
    time_picker_popup_button,
};
use crate::ui::icon::app_icon_data;
use crate::ui::icons::Icon;
use crate::ui::main_window::{month_grid_days, priority_color, shift_month};
use crate::ui::DeskDoApp;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike, Utc};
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
    std::array::from_fn(|i| start + Duration::days(i as i64))
}

/// Computes adaptive `(weekday_header_h, cell_h)` for the 6-row Desktop Calendar Month grid
/// so calendar spacing smoothly expands on larger windows and compresses on compact windows
/// while always preserving comfortable scrollable agenda space below.
pub fn compute_month_grid_metrics(body_h: f32, avail_w: f32, scale: f32) -> (f32, f32) {
    let cell_w = (avail_w / 7.0).max(28.0);
    let min_agenda_h = if body_h < 230.0 {
        (body_h * 0.28).clamp(52.0, 88.0)
    } else {
        (body_h * 0.36).clamp(96.0, 240.0)
    };
    let divider_and_pad = 14.0;
    let max_cal_h = (body_h - min_agenda_h - divider_and_pad).max(128.0);
    let ideal_cal_h = (body_h * 0.48).max(134.0);
    let target_cal_h = ideal_cal_h.min(max_cal_h);
    let weekday_h = (15.0 + (target_cal_h - 150.0) * 0.04).clamp(14.0, 22.0);
    let max_cell_h = (56.0 * scale).max(44.0).min(cell_w * 1.18);
    let cell_h = ((target_cal_h - weekday_h) / 6.0).clamp(19.0, max_cell_h.max(22.0));
    (weekday_h, cell_h)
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
        .with_min_inner_size(CALENDAR_WIDGET_MIN_SIZE);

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

        let mut live_size = app.config.widget.size;
        // Save position/size ONLY for next launch (NEVER mutate widget_boot_pos/size!)
        if let Some(outer) = wctx.input(|i| i.viewport().outer_rect) {
            let new_pos = [outer.min.x, outer.min.y];
            let valid_pos = new_pos[0].is_finite()
                && new_pos[1].is_finite()
                && new_pos[0] > -10_000.0
                && new_pos[1] > -10_000.0
                && new_pos[0] < 16_000.0
                && new_pos[1] < 16_000.0;
            if valid_pos
                && ((new_pos[0] - app.config.widget.pos[0]).abs() > 6.0
                    || (new_pos[1] - app.config.widget.pos[1]).abs() > 6.0)
            {
                app.config.widget.pos = new_pos;
                app.widget_config_dirty_since = Some(std::time::Instant::now());
            }
        }
        if let Some(inner) = wctx.input(|i| i.viewport().inner_rect) {
            let new_size = [inner.width(), inner.height()];
            live_size = new_size;
            let sz_i = [new_size[0].round() as i32, new_size[1].round() as i32];
            if sz_i != app.widget_last_size {
                let delta = (sz_i[0] - app.widget_last_size[0]).abs()
                    + (sz_i[1] - app.widget_last_size[1]).abs();
                app.widget_last_size = sz_i;
                let _ = crate::platform::apply_window_round_region(WIDGET_WINDOW_TITLE, 20.0);
                if delta >= 3 && app.frame_count > 6 {
                    app.widget_hud_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(2400));
                }
            }
            if new_size[0] >= CALENDAR_WIDGET_MIN_SIZE[0] - 1.0
                && new_size[1] >= CALENDAR_WIDGET_MIN_SIZE[1] - 1.0
                && ((new_size[0] - app.config.widget.size[0]).abs() > 6.0
                    || (new_size[1] - app.config.widget.size[1]).abs() > 6.0)
            {
                app.config.widget.size = [
                    new_size[0].max(CALENDAR_WIDGET_MIN_SIZE[0]),
                    new_size[1].max(CALENDAR_WIDGET_MIN_SIZE[1]),
                ];
                app.widget_config_dirty_since = Some(std::time::Instant::now());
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
                        ui.close();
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
                                ui.close();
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
                        ui.close();
                    }
                    let bar_lbl = if app.config.widget.hide_top_bar {
                        i18n.pick("显示顶栏", "Show Top Bar")
                    } else {
                        i18n.pick("隐藏顶栏（极简模式）", "Hide Top Bar")
                    };
                    if ui.button(bar_lbl).clicked() {
                        app.config.widget.hide_top_bar = !app.config.widget.hide_top_bar;
                        app.save_config();
                        ui.close();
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
                        ui.close();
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
                                ui.close();
                            }
                        }
                    });
                    if ui.button(i18n.sync_now()).clicked() {
                        app.trigger_full_sync();
                        ui.close();
                    }
                });

                let frame_pad: i8 = if live_size[0] < 350.0 { 10 } else { 13 };
                egui::Frame::NONE
                    .fill(panel_fill)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(outer_radius)
                    .inner_margin(Margin::same(frame_pad))
                    .show(ui, |ui| {
                        // 1. Pin Bottom Quick-Add Bar FIRST so it claims its exact measured height
                        // (collapsed or expanded) and can NEVER be clipped or occluded when resizing!
                        egui::TopBottomPanel::bottom("deskdo_widget_bottom_quick_add")
                            .show_separator_line(false)
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin {
                                        left: 0,
                                        right: 0,
                                        top: 6,
                                        bottom: 0,
                                    }),
                            )
                            .show_inside(ui, |ui| {
                                render_widget_bottom_quick_add(
                                    app, ui, today, card_fill, hover_fill, p,
                                );
                            });

                        // 2. Central Panel fills 100% of remaining space above the pinned bar!
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                            .show_inside(ui, |ui| {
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
                                    22.0,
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
                                if compact_chip_button(
                                    ui,
                                    None,
                                    i18n.pick("今", "T"),
                                    22.0,
                                    discrete_font_size(10.5 * scale),
                                    p.accent_soft,
                                    Palette::with_alpha(p.accent, 0.24),
                                    p.accent,
                                    Stroke::NONE,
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
                                    22.0,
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
                        let body_avail_h = ui.available_height();
                        match view_mode {
                            DesktopCalendarViewMode::Month => {
                        let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
                        let avail_w = ui.available_width();
                        let cell_w = (avail_w / 7.0).max(28.0);
                        let (weekday_h, cell_h) =
                            compute_month_grid_metrics(body_avail_h, avail_w, scale);
                        let pad_x = (cell_w * 0.06).clamp(1.5, 5.0);
                        let pad_y = (cell_h * 0.07).clamp(1.0, 4.0);
                        let num_font_size =
                            discrete_font_size((cell_h * 0.34).clamp(10.0, 14.5) * scale.sqrt());
                        let wd_font_size =
                            discrete_font_size((weekday_h * 0.60).clamp(10.0, 12.5) * scale.sqrt());
                        let dot_r = (cell_h * 0.055).clamp(1.4, 2.3);
                        let dot_spacing = (dot_r * 2.8).clamp(4.0, 6.8);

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
                                        Vec2::new(cell_w, weekday_h),
                                        Sense::hover(),
                                    );
                                    ui.painter().text(
                                        r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        *wd,
                                        egui::FontId::proportional(wd_font_size),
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
                                        if resp.double_clicked() {
                                            app.widget_selected_date = day;
                                            app.widget_quick_is_event = true;
                                            app.widget_focus_quick_input = true;
                                            wctx.request_repaint();
                                            ctx.request_repaint();
                                        } else if resp.clicked() {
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
                                        let inner = rect.shrink2(Vec2::new(pad_x, pad_y));
                                        let cell_radius = (inner.height() * 0.24).clamp(6.0, 10.0) as u8;

                                        // Clean non-overlapping highlight geometry:
                                        // - Today + Selected: solid accent rounded pill (never double-nested circle + box!)
                                        // - Selected only: soft accent rounded pill with crisp hairline border
                                        // - Today only: cleanly inset accent circle strictly inside `inner`
                                        if is_today && is_selected {
                                            ui.painter().rect_filled(
                                                inner,
                                                CornerRadius::same(cell_radius),
                                                p.accent,
                                            );
                                        } else if is_selected {
                                            ui.painter().rect(
                                                inner,
                                                CornerRadius::same(cell_radius),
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
                                                CornerRadius::same(cell_radius),
                                                hover_fill,
                                            );
                                        }

                                        let is_weekend_day = matches!(
                                            day.weekday(),
                                            chrono::Weekday::Sat | chrono::Weekday::Sun
                                        );
                                        let show_lunar_inline =
                                            app.config.show_lunar_calendar && inner.height() >= 30.0;
                                        let num_y_ratio = if show_lunar_inline { 0.30 } else { 0.40 };
                                        let num_center = Pos2::new(
                                            inner.center().x,
                                            inner.top() + inner.height() * num_y_ratio,
                                        );
                                        if is_today && !is_selected {
                                            let circle_r = (inner.height() * if show_lunar_inline { 0.25 } else { 0.31 })
                                                .clamp(6.5, (11.5 * scale).min(inner.width() * 0.36));
                                            ui.painter().circle_filled(
                                                num_center,
                                                circle_r,
                                                p.accent,
                                            );
                                        }
                                        let num_col = if is_today {
                                            Color32::WHITE
                                        } else if in_month {
                                            if is_weekend_day {
                                                Palette::with_alpha(p.accent, 0.88)
                                            } else {
                                                p.text
                                            }
                                        } else {
                                            Palette::with_alpha(p.muted, 0.40)
                                        };
                                        ui.painter().text(
                                            num_center,
                                            egui::Align2::CENTER_CENTER,
                                            day.day().to_string(),
                                            egui::FontId::proportional(num_font_size),
                                            num_col,
                                        );

                                        if show_lunar_inline {
                                            if let Some((lunar_txt, is_fest)) =
                                                crate::lunar::lunar_cell_label(day)
                                            {
                                                let l_col = if is_today && is_selected {
                                                    Palette::with_alpha(Color32::WHITE, 0.88)
                                                } else if !in_month {
                                                    Palette::with_alpha(p.muted, 0.34)
                                                } else if is_fest {
                                                    p.accent
                                                } else {
                                                    Palette::with_alpha(p.muted, 0.78)
                                                };
                                                let l_font = (8.5 * scale).clamp(8.0, 10.5);
                                                ui.painter().text(
                                                    Pos2::new(
                                                        inner.center().x,
                                                        inner.top() + inner.height() * 0.65,
                                                    ),
                                                    egui::Align2::CENTER_CENTER,
                                                    lunar_txt,
                                                    egui::FontId::proportional(l_font),
                                                    l_col,
                                                );
                                            }
                                        }
                                        if app.config.show_holiday_badges && inner.width() >= 28.0 {
                                            if let Some(hk) = crate::lunar::legal_holiday_badge(day) {
                                                let hc = if is_today && is_selected {
                                                    Palette::with_alpha(Color32::WHITE, 0.92)
                                                } else {
                                                    match hk {
                                                        crate::lunar::HolidayKind::Rest => p.emerald(),
                                                        crate::lunar::HolidayKind::Work => p.amber(),
                                                    }
                                                };
                                                ui.painter().text(
                                                    Pos2::new(inner.right() - 2.0, inner.top() + 6.0),
                                                    egui::Align2::RIGHT_CENTER,
                                                    hk.short_label(i18n.is_zh()),
                                                    egui::FontId::proportional(7.5),
                                                    hc,
                                                );
                                            }
                                        }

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
                                            .map(|e| app.effective_calendar_color(&e.calendar_id, &e.color_hex))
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
                                            let total_w =
                                                (dot_colors.len() as f32 - 1.0) * dot_spacing;
                                            let start_x = inner.center().x - total_w * 0.5;
                                            let dot_y = inner.bottom() - (dot_r + 2.0);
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
                                                    Pos2::new(
                                                        start_x + di as f32 * dot_spacing,
                                                        dot_y,
                                                    ),
                                                    dot_r,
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
                                // Responsive 7-day horizontal week strip (scales smoothly with widget height!)
                                let wk = week_days_containing(
                                    app.widget_selected_date,
                                    app.config.week_starts_monday,
                                );
                                let avail_w = ui.available_width();
                                let cell_w = (avail_w / 7.0).max(28.0);
                                let show_wk_lunar = app.config.show_lunar_calendar;
                                let wk_cell_h = (body_avail_h * 0.17)
                                    .clamp(if show_wk_lunar { 50.0 } else { 44.0 }, 72.0 * scale);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                                    for day in wk {
                                        let is_today = day == today;
                                        let is_sel = day == app.widget_selected_date;
                                        let is_wk = matches!(
                                            day.weekday(),
                                            chrono::Weekday::Sat | chrono::Weekday::Sun
                                        );
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(cell_w, wk_cell_h),
                                            Sense::click(),
                                        );
                                        if resp.double_clicked() {
                                            app.widget_selected_date = day;
                                            app.widget_quick_is_event = true;
                                            app.widget_focus_quick_input = true;
                                            wctx.request_repaint();
                                            ctx.request_repaint();
                                        } else if resp.clicked() {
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
                                            Pos2::new(
                                                inner.center().x,
                                                inner.top()
                                                    + inner.height()
                                                        * if show_wk_lunar { 0.19 } else { 0.24 },
                                            ),
                                            egui::Align2::CENTER_CENTER,
                                            short_ch,
                                            egui::FontId::proportional(10.5),
                                            if solid_today {
                                                Palette::with_alpha(Color32::WHITE, 0.85)
                                            } else if is_today || is_sel || is_wk {
                                                p.accent
                                            } else {
                                                p.muted
                                            },
                                        );
                                        ui.painter().text(
                                            Pos2::new(
                                                inner.center().x,
                                                inner.top()
                                                    + inner.height()
                                                        * if show_wk_lunar { 0.45 } else { 0.56 },
                                            ),
                                            egui::Align2::CENTER_CENTER,
                                            day.day().to_string(),
                                            egui::FontId::proportional(12.5),
                                            if solid_today {
                                                Color32::WHITE
                                            } else if is_today || is_sel {
                                                p.accent
                                            } else if is_wk {
                                                Palette::with_alpha(p.accent, 0.90)
                                            } else {
                                                p.text
                                            },
                                        );
                                        if show_wk_lunar {
                                            if let Some((lunar_txt, is_fest)) =
                                                crate::lunar::lunar_cell_label(day)
                                            {
                                                ui.painter().text(
                                                    Pos2::new(
                                                        inner.center().x,
                                                        inner.top() + inner.height() * 0.72,
                                                    ),
                                                    egui::Align2::CENTER_CENTER,
                                                    lunar_txt,
                                                    egui::FontId::proportional(8.5),
                                                    if solid_today {
                                                        Palette::with_alpha(Color32::WHITE, 0.88)
                                                    } else if is_fest {
                                                        p.accent
                                                    } else {
                                                        p.muted
                                                    },
                                                );
                                            }
                                        }
                                        if app.config.show_holiday_badges {
                                            if let Some(hk) = crate::lunar::legal_holiday_badge(day) {
                                                let hc = if solid_today {
                                                    Color32::WHITE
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
                                                Pos2::new(inner.center().x, inner.bottom() - 4.0),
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

                        ui.add_space(5.0);
                        let (line, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 1.0),
                            Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(line, CornerRadius::ZERO, p.hairline);
                        ui.add_space(5.0);

                        // ScrollArea automatically fills 100% of remaining space above the TopBottomPanel quick-add bar!
                        let sel = app.widget_selected_date;
                        let is_zh = i18n.is_zh();
                        egui::ScrollArea::vertical()
                            .id_salt("deskdo_widget_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let hdr_date = if sel.year() != today.year() {
                                        sel.format("%Y/%m/%d").to_string()
                                    } else {
                                        sel.format("%m/%d").to_string()
                                    };
                                    let mut hdr_txt = format!(
                                        "{hdr_date} · {}",
                                        i18n.pick("日程安排", "Schedule")
                                    );
                                    if app.config.show_lunar_calendar {
                                        if let Some((lt, _)) = crate::lunar::lunar_cell_label(sel) {
                                            hdr_txt = format!("{hdr_date} {lt}");
                                        }
                                    }
                                    ui.label(
                                        RichText::new(hdr_txt)
                                            .size(discrete_font_size(11.5 * scale))
                                            .strong()
                                            .color(p.muted),
                                    );
                                    if app.config.show_holiday_badges {
                                        if let Some(hk) = crate::lunar::legal_holiday_badge(sel) {
                                            let hc = match hk {
                                                crate::lunar::HolidayKind::Rest => p.emerald(),
                                                crate::lunar::HolidayKind::Work => p.amber(),
                                            };
                                            soft_badge(ui, None, hk.short_label(is_zh), hc);
                                        }
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let mut jump_d = Some(sel);
                                            if date_picker_popup_button(
                                                ui,
                                                "widget_header_date_jump",
                                                &mut jump_d,
                                                false,
                                                is_zh,
                                                p,
                                            ) {
                                                if let Some(d) = jump_d {
                                                    app.widget_selected_date = d;
                                                    app.widget_calendar_month =
                                                        NaiveDate::from_ymd_opt(
                                                            d.year(),
                                                            d.month(),
                                                            1,
                                                        )
                                                        .unwrap_or(d);
                                                    wctx.request_repaint();
                                                    ctx.request_repaint();
                                                }
                                            }
                                        },
                                    );
                                });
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
                                        let col =
                                            app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                        let meeting_url = ev.meeting_url();
                                        let mut open_ev = false;
                                        let ev_frame = egui::Frame::NONE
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
                                                        let lbl = ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&ev.summary)
                                                                    .size(discrete_font_size(
                                                                        12.0 * scale,
                                                                    ))
                                                                    .strong()
                                                                    .color(p.text),
                                                            )
                                                            .wrap()
                                                            .sense(Sense::click()),
                                                        );
                                                        if lbl.clicked() {
                                                            open_ev = true;
                                                        }
                                                        ui.horizontal(|ui| {
                                                            let mut ev_meta = ev.time_label();
                                                            if let Some(span) =
                                                                ev.day_span_label(sel, i18n.is_zh())
                                                            {
                                                                if !ev_meta.is_empty() {
                                                                    ev_meta.push_str(" · ");
                                                                }
                                                                ev_meta.push_str(&span);
                                                            }
                                                            ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(ev_meta)
                                                                        .size(discrete_font_size(
                                                                            11.5 * scale,
                                                                        ))
                                                                        .color(p.muted),
                                                                )
                                                                .wrap(),
                                                            );
                                                            if let Some(url) = meeting_url {
                                                                ui.with_layout(
                                                                    egui::Layout::right_to_left(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        if icon_button(
                                                                            ui,
                                                                            Icon::Video,
                                                                            16.0,
                                                                            col,
                                                                            hover_fill,
                                                                            i18n.pick(
                                                                                "一键加入会议",
                                                                                "Join meeting",
                                                                            ),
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
                                                });
                                            });
                                        if open_ev
                                            || ev_frame
                                                .response
                                                .interact(Sense::click())
                                                .on_hover_text(i18n.pick(
                                                    "点击在主窗口查看/编辑日程",
                                                    "Click to view/edit in main window",
                                                ))
                                                .clicked()
                                        {
                                            app.open_event_in_main(ctx, &ev);
                                        }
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
                                        let verb = match undo.kind {
                                            crate::model::UndoKind::StatusChange { .. } => {
                                                i18n.pick("已完成", "Done")
                                            }
                                            crate::model::UndoKind::TaskDeleted => {
                                                i18n.pick("已删除", "Deleted")
                                            }
                                            crate::model::UndoKind::EventDeleted { .. } => {
                                                i18n.pick("已删除日程", "Deleted Event")
                                            }
                                        };
                                        egui::Frame::NONE
                                            .fill(p.accent_soft)
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(Margin::symmetric(9, 4))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!("{verb} ({secs}s)"))
                                                            .size(discrete_font_size(11.0 * scale))
                                                            .color(p.text),
                                                    );
                                                    if pill_chip(
                                                        ui,
                                                        i18n.pick("撤销", "Undo"),
                                                        true,
                                                        p,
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
                                                && t.parent_id.is_none()
                                                && (t.due_date == Some(sel)
                                                    || (sel == today && t.is_overdue(today)))
                                        })
                                        .into_iter()
                                        .cloned()
                                        .collect();
                                    let mut done_for_day: Vec<_> = app
                                        .cache
                                        .tasks
                                        .iter()
                                        .filter(|t| {
                                            t.parent_id.is_none()
                                                && crate::ui::quadrant_widget::is_task_completed_today(
                                                    t, sel,
                                                )
                                        })
                                        .cloned()
                                        .collect();
                                    done_for_day.sort_by(|a, b| {
                                        b.completed_at
                                            .cmp(&a.completed_at)
                                            .then_with(|| a.title.cmp(&b.title))
                                    });

                                    if widget_tasks.is_empty() && done_for_day.is_empty() {
                                        ui.label(
                                            RichText::new(i18n.pick("暂无待办", "All clear"))
                                                .size(discrete_font_size(12.0 * scale))
                                                .color(p.muted),
                                        );
                                    } else {
                                        ui.spacing_mut().item_spacing.y = 5.0;
                                        if widget_tasks.is_empty() {
                                            ui.label(
                                                RichText::new(i18n.pick("待办已清空", "All caught up"))
                                                    .size(discrete_font_size(12.0 * scale))
                                                    .color(Palette::with_alpha(p.muted, 0.65)),
                                            );
                                        }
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
                                                        app.toggle_task_complete(&t.id, 5);
                                                    }
                                                    ui.vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 2.0;
                                                        let mut rt = RichText::new(&t.title)
                                                            .size(discrete_font_size(12.5 * scale))
                                                            .color(p.text);
                                                        if t.is_overdue(today) {
                                                            rt = rt.color(p.danger);
                                                        }
                                                        let lbl = ui
                                                            .add(
                                                                egui::Label::new(rt)
                                                                    .wrap()
                                                                    .sense(Sense::click()),
                                                            )
                                                            .on_hover_text(i18n.pick(
                                                                "点击在主窗口打开详情，右键更多操作",
                                                                "Click to open in main window; right-click for more",
                                                            ));
                                                        if lbl.clicked() {
                                                            app.open_task_in_main(ctx, &t.id);
                                                        }
                                                        if t.reminder_time.is_some()
                                                            || t.recurrence != TaskRecurrence::None
                                                        {
                                                            ui.horizontal_wrapped(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                                if let Some(rt) = t.reminder_time {
                                                                    soft_badge(
                                                                        ui,
                                                                        Some(Icon::Clock),
                                                                        &rt.format("%H:%M")
                                                                            .to_string(),
                                                                        p.accent,
                                                                    );
                                                                }
                                                                if t.recurrence
                                                                    != TaskRecurrence::None
                                                                {
                                                                    soft_badge(
                                                                        ui,
                                                                        Some(Icon::Repeat),
                                                                        t.recurrence.label(is_zh),
                                                                        p.accent,
                                                                    );
                                                                }
                                                            });
                                                        }
                                                        lbl
                                                    })
                                                    .inner
                                                })
                                                .inner;
                                            row_resp.context_menu(|ui| {
                                                if ui
                                                    .button(i18n.pick("在主窗编辑", "Edit in Main"))
                                                    .clicked()
                                                {
                                                    app.open_task_in_main(ctx, &t.id);
                                                    ui.close();
                                                }
                                                if ui
                                                    .button(
                                                        RichText::new(i18n.pick("删除", "Delete"))
                                                            .color(p.danger),
                                                    )
                                                    .clicked()
                                                {
                                                    app.delete_task_with_undo(&t.id, 8);
                                                    ui.close();
                                                }
                                            });
                                        }

                                        if !done_for_day.is_empty() {
                                            ui.add_space(5.0);
                                            let (div_r, _) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 1.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().line_segment(
                                                [div_r.left_center(), div_r.right_center()],
                                                Stroke::new(
                                                    1.0_f32,
                                                    Palette::with_alpha(p.border, 0.72),
                                                ),
                                            );
                                            ui.add_space(2.0);
                                            ui.label(
                                                RichText::new(if is_zh {
                                                    format!(
                                                        "{} · {}",
                                                        if sel == today { "今日已完成" } else { "当日已完成" },
                                                        done_for_day.len()
                                                    )
                                                } else {
                                                    format!(
                                                        "{} · {}",
                                                        if sel == today { "Done today" } else { "Completed" },
                                                        done_for_day.len()
                                                    )
                                                })
                                                .size(discrete_font_size(11.0 * scale))
                                                .color(Palette::with_alpha(p.muted, 0.85)),
                                            );
                                            for t in done_for_day {
                                                ui.horizontal_top(|ui| {
                                                    if circular_checkbox(
                                                        ui,
                                                        true,
                                                        p.accent,
                                                        p.accent,
                                                        16.0 * scale,
                                                    ) {
                                                        app.toggle_task_complete(&t.id, 5);
                                                    }
                                                    let lbl = ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(&t.title)
                                                                    .size(discrete_font_size(
                                                                        12.0 * scale,
                                                                    ))
                                                                    .strikethrough()
                                                                    .color(Palette::with_alpha(
                                                                        p.muted, 0.78,
                                                                    )),
                                                            )
                                                            .wrap()
                                                            .sense(Sense::click()),
                                                        )
                                                        .on_hover_text(i18n.pick(
                                                            "点击左侧勾选框可还原；点击标题在主窗查看",
                                                            "Click checkbox to restore; click title to open in main window",
                                                        ));
                                                    if lbl.clicked() {
                                                        app.open_task_in_main(ctx, &t.id);
                                                    }
                                                });
                                            }
                                        }
                                    }
                                }
                            });
                            });
                    });

                let peer_title = if app.config.quadrant_widget.enabled {
                    Some(QUADRANT_WIDGET_WINDOW_TITLE)
                } else {
                    None
                };
                let snap_fb = drive_widget_drag(
                    wctx,
                    WIDGET_WINDOW_TITLE,
                    peer_title,
                    app.widget_snap_enabled,
                    app.config.widget.locked,
                    drag_trigger,
                    &mut app.widget_drag_anchor,
                );
                app.widget_snap_feedback = snap_fb;
                paint_widget_snap_edge_highlights(wctx, snap_fb, p);

                if render_widget_resize_move_hud(
                    wctx,
                    "calendar_widget",
                    live_size,
                    CALENDAR_WIDGET_MIN_SIZE,
                    app.widget_drag_anchor.is_some(),
                    snap_fb,
                    app.config.quadrant_widget.enabled,
                    &mut app.widget_snap_enabled,
                    &mut app.widget_hud_until,
                    i18n.is_zh(),
                    p,
                ) {
                    let _ = crate::platform::match_widget_height_to_peer(
                        WIDGET_WINDOW_TITLE,
                        QUADRANT_WIDGET_WINDOW_TITLE,
                        CALENDAR_WIDGET_MIN_SIZE[1],
                    );
                }

                handle_borderless_window_resize(wctx, ui, app.config.widget.locked, p);
            });
    });
}

fn render_widget_bottom_quick_add(
    app: &mut DeskDoApp,
    ui: &mut egui::Ui,
    today: NaiveDate,
    card_fill: Color32,
    hover_fill: Color32,
    p: Palette,
) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();
    let tomorrow = today + Duration::days(1);
    let picker_expanded = app.widget_quick_picker_open
        || app.widget_quick_time.is_some()
        || (!app.widget_quick_is_event && app.widget_quick_recurrence != TaskRecurrence::None);

    egui::Frame::NONE
        .fill(card_fill)
        .stroke(Stroke::new(
            1.0_f32,
            if picker_expanded {
                Palette::with_alpha(p.accent, 0.45)
            } else {
                p.border
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            if picker_expanded {
                // Row 1: Date (Today / Tomorrow / Date Picker)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let is_t = app.widget_selected_date == today;
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.today(),
                        22.0,
                        10.5,
                        if is_t { p.accent_soft } else { p.sidebar_bg },
                        p.card_hover,
                        if is_t { p.accent } else { p.text_secondary },
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                    {
                        app.widget_selected_date = today;
                        app.widget_calendar_month =
                            NaiveDate::from_ymd_opt(today.year(), today.month(), 1)
                                .unwrap_or(today);
                    }
                    let is_tm = app.widget_selected_date == tomorrow;
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.tomorrow(),
                        22.0,
                        10.5,
                        if is_tm { p.accent_soft } else { p.sidebar_bg },
                        p.card_hover,
                        if is_tm { p.accent } else { p.text_secondary },
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                    {
                        app.widget_selected_date = tomorrow;
                        app.widget_calendar_month =
                            NaiveDate::from_ymd_opt(tomorrow.year(), tomorrow.month(), 1)
                                .unwrap_or(tomorrow);
                    }
                    let mut wd = Some(app.widget_selected_date);
                    if date_picker_popup_button(ui, "widget_quick_date", &mut wd, false, is_zh, p) {
                        if let Some(d) = wd {
                            app.widget_selected_date = d;
                            app.widget_calendar_month =
                                NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d);
                        }
                    }
                });
                ui.add_space(3.0);
                // Row 2: Time (Now / Time Picker / Clear)
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().item_spacing.y = 3.0;
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.pick("当前时间", "Now"),
                        22.0,
                        10.5,
                        p.sidebar_bg,
                        p.card_hover,
                        p.text_secondary,
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                    {
                        let now = Local::now().time();
                        app.widget_quick_time =
                            NaiveTime::from_hms_opt(now.hour(), now.minute(), 0);
                    }
                    let clear_lbl = if app.widget_quick_is_event {
                        i18n.pick("全天日程", "All day")
                    } else {
                        i18n.pick("不设时间", "No time")
                    };
                    time_picker_popup_button(
                        ui,
                        "widget_quick_time",
                        &mut app.widget_quick_time,
                        clear_lbl,
                        is_zh,
                        p,
                    );
                    if app.widget_quick_time.is_some()
                        && compact_chip_button(
                            ui,
                            None,
                            clear_lbl,
                            22.0,
                            10.5,
                            Color32::TRANSPARENT,
                            p.card_hover,
                            p.muted,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                    {
                        app.widget_quick_time = None;
                    }
                });
                // Row 3 (Task mode): Repeat
                if !app.widget_quick_is_event {
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for rec in TaskRecurrence::ALL.iter().copied() {
                            let active = app.widget_quick_recurrence == rec;
                            if compact_chip_button(
                                ui,
                                None,
                                rec.label(is_zh),
                                20.0,
                                10.0,
                                if active { p.accent_soft } else { p.sidebar_bg },
                                p.card_hover,
                                if active { p.accent } else { p.text_secondary },
                                Stroke::new(1.0_f32, p.hairline),
                            )
                            .clicked()
                            {
                                app.widget_quick_recurrence = rec;
                            }
                        }
                    });
                }
                ui.add_space(4.0);
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // Compact [待办 | 日程] mode switch pill
                let mode_lbl = if app.widget_quick_is_event {
                    i18n.pick("日程", "Evt")
                } else {
                    i18n.pick("待办", "Task")
                };
                let mode_col = if app.widget_quick_is_event {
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
                    "点击切换「待办」或「日历日程」",
                    "Switch between Task and Calendar Event",
                ))
                .clicked()
                {
                    app.widget_quick_is_event = !app.widget_quick_is_event;
                }

                if app.widget_quick_is_event && app.is_caldav_enabled() {
                    let cur_target = app.default_writable_calendar_id();
                    let is_dav = cur_target.starts_with("caldav:");
                    let dav_col = app.effective_calendar_color(
                        crate::dav::CALDAV_CALENDAR_ID,
                        &app.config.dav.color_hex,
                    );
                    let chip_col = if is_dav { dav_col } else { p.accent };
                    if compact_chip_button(
                        ui,
                        None,
                        if is_dav { "DAV" } else { "G" },
                        22.0,
                        10.0,
                        Palette::with_alpha(chip_col, 0.16),
                        Palette::with_alpha(chip_col, 0.28),
                        chip_col,
                        Stroke::new(1.0_f32, Palette::with_alpha(chip_col, 0.42)),
                    )
                    .on_hover_text(i18n.pick(
                        "点击切换日程写入目标（Google 日历 ↔ CalDAV 双向日历）",
                        "Toggle default event calendar (Google ↔ CalDAV)",
                    ))
                    .clicked()
                    {
                        if is_dav {
                            let g_cal = app
                                .cache
                                .calendars
                                .iter()
                                .find(|c| c.primary)
                                .or_else(|| app.cache.calendars.first())
                                .map(|c| c.id.clone())
                                .unwrap_or_else(|| "primary".to_string());
                            app.config.default_calendar_id = g_cal;
                        } else {
                            app.config.default_calendar_id =
                                crate::dav::CALDAV_CALENDAR_ID.to_string();
                        }
                        app.save_config();
                    }
                }

                let hint = if app.widget_quick_is_event {
                    i18n.pick("添加日程，如 14:30+开会...", "Add event (e.g. 14:30+Sync)...")
                } else {
                    i18n.pick("添加待办，如 14:30+开会...", "Add task (e.g. 14:30+Review)...")
                };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut app.widget_quick_task_input)
                        .frame(false)
                        .font(egui::FontId::proportional(12.0))
                        .desired_width((ui.available_width() - 52.0).max(60.0))
                        .hint_text(
                            RichText::new(hint)
                                .size(12.0)
                                .color(Palette::with_alpha(p.muted, 0.48)),
                        ),
                );
                if app.widget_focus_quick_input {
                    app.widget_focus_quick_input = false;
                    resp.request_focus();
                }
                let enter = (resp.lost_focus() || resp.has_focus())
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));

                if icon_button(
                    ui,
                    Icon::Clock,
                    22.0,
                    if picker_expanded { p.accent } else { p.muted },
                    if picker_expanded { p.accent_soft } else { hover_fill },
                    i18n.pick("日期/时间/重复", "Date / Time / Repeat"),
                )
                .clicked()
                {
                    app.widget_quick_picker_open = !app.widget_quick_picker_open;
                }

                let add = icon_button(
                    ui,
                    Icon::Plus,
                    22.0,
                    Color32::WHITE,
                    p.accent,
                    i18n.pick("添加", "Add"),
                )
                .clicked();

                if (add || enter) && !app.widget_quick_task_input.trim().is_empty() {
                    let raw = app.widget_quick_task_input.trim().to_string();
                    app.widget_quick_task_input.clear();
                    let target_sel = app.widget_selected_date;
                    if app.widget_quick_is_event {
                        let parsed = crate::nlp::parse_quick_add(&raw, today);
                        let ev_date = if parsed.date_explicit {
                            parsed.due_date.unwrap_or(target_sel)
                        } else {
                            target_sel
                        };
                        let start_t = app.widget_quick_time.or(parsed.time);
                        let all_day = start_t.is_none();
                        let end_t = if app.widget_quick_time.is_none() {
                            parsed.end_time
                        } else {
                            None
                        }
                        .or_else(|| {
                            start_t.map(|st| {
                                crate::model::CalendarEvent::clamp_single_day_end_time(st, 60)
                            })
                        });
                        let end_d = parsed.end_date.map(|d| d.max(ev_date));
                        let cal_id = app.default_writable_calendar_id();
                        let title = if parsed.clean_title.trim().is_empty() {
                            raw
                        } else {
                            parsed.clean_title
                        };
                        let enqueue =
                            crate::platform::has_saved_tokens() && !app.config.calendar_read_only;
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
                        app.widget_selected_date = ev_date;
                        app.widget_calendar_month =
                            NaiveDate::from_ymd_opt(ev_date.year(), ev_date.month(), 1)
                                .unwrap_or(ev_date);
                        app.widget_quick_time = None;
                        app.save_cache();
                        app.sync_after_calendar_write(&cal_id);
                    } else {
                        let manual_rec = if app.widget_quick_recurrence != TaskRecurrence::None {
                            Some(app.widget_quick_recurrence)
                        } else {
                            None
                        };
                        if let Some(created) = app.cache.add_task_from_quick_text_with_overrides(
                            &raw,
                            today,
                            None,
                            Some(target_sel),
                            None,
                            None,
                            app.widget_quick_time,
                            manual_rec,
                            None,
                            crate::platform::has_saved_tokens(),
                        ) {
                            if let Some(d) = created.due_date {
                                app.widget_selected_date = d;
                                app.widget_calendar_month =
                                    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d);
                            }
                            app.widget_quick_time = None;
                            app.widget_quick_recurrence = TaskRecurrence::None;
                            app.save_cache();
                            app.trigger_all_syncs();
                        }
                    }
                    resp.request_focus();
                }
            });
        });
}
