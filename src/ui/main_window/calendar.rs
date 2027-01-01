use super::*;

fn event_is_editable(ev: &CalendarEvent) -> bool {
    !(ev.id.starts_with("ics:")
        || ev.calendar_id.starts_with("ics:")
        || (ev.calendar_id.starts_with("caldav:")
            && crate::model::ics::is_rrule_expanded_event_id(&ev.id)))
}

fn render_event_context_menu(
    app: &mut DeskDoApp,
    ui: &mut egui::Ui,
    ev: &CalendarEvent,
    today: NaiveDate,
) {
    let i18n = app.i18n();
    let editable = event_is_editable(ev);
    if ui
        .button(i18n.pick("查看 / 编辑详情", "View / Edit Details"))
        .clicked()
    {
        app.open_event_detail(ev);
        ui.close();
    }
    if let Some(url) = ev.meeting_url() {
        if ui
            .button(i18n.pick("一键加入会议", "Join Meeting"))
            .clicked()
        {
            let _ = open::that(&url);
            ui.close();
        }
    }
    if ui
        .button(i18n.pick("开启番茄专注", "Start Pomodoro Focus"))
        .clicked()
    {
        app.focus_on_calendar_event(ev);
        ui.close();
    }
    if editable {
        ui.separator();
        let tomorrow = today + Duration::days(1);
        let target = if ev.start_date == tomorrow {
            tomorrow + Duration::days(1)
        } else {
            tomorrow
        };
        let move_lbl = if target == tomorrow {
            i18n.pick("顺延到明天", "Move to Tomorrow")
        } else {
            i18n.pick("顺延一天 (+1天)", "Shift +1 Day")
        };
        if ui.button(move_lbl).clicked() {
            app.reschedule_event_to_date(&ev.id, target);
            ui.close();
        }
        if ui
            .button(i18n.pick("复制日程", "Duplicate Event"))
            .clicked()
        {
            app.duplicate_event_and_sync(&ev.id);
            ui.close();
        }
        ui.separator();
        if ui
            .button(
                RichText::new(i18n.pick("删除日程（可撤销）", "Delete Event (Undoable)"))
                    .color(app.palette().danger),
            )
            .clicked()
        {
            app.delete_event_with_undo(&ev.id, 8);
            ui.close();
        }
    }
}

/// Seamless Month Grid + 7-Day Week View + Scrollable Wrapped Day Agenda.
pub(super) fn render_calendar_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let month = app.main_calendar_month;

    // Pure keyboard calendar flow when no text field or modal holds focus:
    // ← / → shift period · T jump to today · M / W / D switch view · N quick-add event on selected date
    let modal_open = app.quick_add.open
        || app.show_settings
        || app.show_sync_panel
        || app.command_palette_open
        || app.pomodoro_modal != crate::ui::PomodoroModalMode::Closed;
    if !modal_open && !ui.ctx().wants_keyboard_input() {
        let mut nav_delta: i32 = 0;
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)) {
            nav_delta = -1;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)) {
            nav_delta = 1;
        }
        if nav_delta != 0 {
            let target_date = match app.calendar_mode {
                CalendarLayoutMode::Week => {
                    app.main_selected_date += Duration::days(7 * i64::from(nav_delta));
                    app.main_calendar_month = NaiveDate::from_ymd_opt(
                        app.main_selected_date.year(),
                        app.main_selected_date.month(),
                        1,
                    )
                    .unwrap_or(month);
                    app.main_selected_date
                }
                CalendarLayoutMode::Day => {
                    app.main_selected_date += Duration::days(i64::from(nav_delta));
                    app.main_calendar_month = NaiveDate::from_ymd_opt(
                        app.main_selected_date.year(),
                        app.main_selected_date.month(),
                        1,
                    )
                    .unwrap_or(month);
                    app.main_selected_date
                }
                CalendarLayoutMode::Month => {
                    app.main_calendar_month = shift_month(month, nav_delta);
                    app.main_calendar_month
                }
            };
            app.trigger_sync_if_date_outside_window(target_date);
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::T)) {
            app.main_calendar_month =
                NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
            app.main_selected_date = today;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::M)) {
            app.calendar_mode = CalendarLayoutMode::Month;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::W)) {
            app.calendar_mode = CalendarLayoutMode::Week;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::D)) {
            app.calendar_mode = CalendarLayoutMode::Day;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::N)) {
            app.open_quick_add_prefilled(true, Some(app.main_selected_date), None);
        }
    }
    let month = app.main_calendar_month;

    ui.horizontal(|ui| {
        let header = match app.calendar_mode {
            CalendarLayoutMode::Week => {
                let ws = week_start_date(app.main_selected_date, app.config.week_starts_monday);
                let we = ws + Duration::days(6);
                format!("{} – {}", ws.format("%m/%d"), we.format("%m/%d"))
            }
            CalendarLayoutMode::Day => {
                let sel = app.main_selected_date;
                if i18n.is_zh() {
                    format!(
                        "{}年{:02}月{:02}日 · {}",
                        sel.year(),
                        sel.month(),
                        sel.day(),
                        i18n.weekday_cn_or_en(sel.weekday())
                    )
                } else {
                    sel.format("%a, %b %d, %Y").to_string()
                }
            }
            CalendarLayoutMode::Month => {
                if i18n.is_zh() {
                    format!("{}年 {:02}月", month.year(), month.month())
                } else {
                    month.format("%B %Y").to_string()
                }
            }
        };
        ui.label(RichText::new(header).font(semibold_font(20.0)).color(p.text));
        ui.add_space(10.0);

        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if icon_button(
                        ui,
                        Icon::ChevronLeft,
                        24.0,
                        p.text_secondary,
                        p.card_hover,
                        "",
                    )
                    .clicked()
                    {
                        let target_date = match app.calendar_mode {
                            CalendarLayoutMode::Week => {
                                app.main_selected_date -= Duration::days(7);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                                app.main_selected_date
                            }
                            CalendarLayoutMode::Day => {
                                app.main_selected_date -= Duration::days(1);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                                app.main_selected_date
                            }
                            CalendarLayoutMode::Month => {
                                app.main_calendar_month = shift_month(month, -1);
                                app.main_calendar_month
                            }
                        };
                        app.trigger_sync_if_date_outside_window(target_date);
                    }
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.today(),
                        24.0,
                        12.0,
                        Color32::TRANSPARENT,
                        p.card_hover,
                        p.text,
                        Stroke::NONE,
                    )
                    .clicked()
                    {
                        app.main_calendar_month =
                            NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
                        app.main_selected_date = today;
                    }
                    if icon_button(
                        ui,
                        Icon::ChevronRight,
                        24.0,
                        p.text_secondary,
                        p.card_hover,
                        "",
                    )
                    .clicked()
                    {
                        let target_date = match app.calendar_mode {
                            CalendarLayoutMode::Week => {
                                app.main_selected_date += Duration::days(7);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                                app.main_selected_date
                            }
                            CalendarLayoutMode::Day => {
                                app.main_selected_date += Duration::days(1);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                                app.main_selected_date
                            }
                            CalendarLayoutMode::Month => {
                                app.main_calendar_month = shift_month(month, 1);
                                app.main_calendar_month
                            }
                        };
                        app.trigger_sync_if_date_outside_window(target_date);
                    }
                });
            });

        let mut jump_date = Some(app.main_selected_date);
        if date_picker_popup_button(
            ui,
            "main_calendar_jump",
            &mut jump_date,
            false,
            i18n.is_zh(),
            p,
        ) {
            if let Some(d) = jump_date {
                app.main_selected_date = d;
                app.main_calendar_month =
                    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d);
                app.trigger_sync_if_date_outside_window(d);
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.allocate_ui_with_layout(
                Vec2::new(208.0, 32.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    segmented_tabs(
                        ui,
                        &[
                            (
                                CalendarLayoutMode::Month,
                                Icon::Calendar,
                                i18n.pick("月", "Month"),
                            ),
                            (
                                CalendarLayoutMode::Week,
                                Icon::Board,
                                i18n.pick("周", "Week"),
                            ),
                            (
                                CalendarLayoutMode::Day,
                                Icon::CalendarDay,
                                i18n.pick("日", "Day"),
                            ),
                        ],
                        &mut app.calendar_mode,
                        p,
                    );
                },
            );

            // Quick ISO Week Number toggle pill
            if app.calendar_mode == CalendarLayoutMode::Month
                && compact_chip_button(
                    ui,
                    None,
                    i18n.pick("周次", "W#"),
                    26.0,
                    11.0,
                    if app.config.show_iso_week_numbers {
                        p.accent_soft
                    } else {
                        p.card_bg
                    },
                    p.card_hover,
                    if app.config.show_iso_week_numbers {
                        p.accent
                    } else {
                        p.muted
                    },
                    Stroke::new(
                        1.0_f32,
                        if app.config.show_iso_week_numbers {
                            Palette::with_alpha(p.accent, 0.45)
                        } else {
                            p.hairline
                        },
                    ),
                )
                .on_hover_text(i18n.pick(
                    "显示/隐藏 ISO 周次列 (W01–W53)",
                    "Show/hide ISO week numbers (W01–W53)",
                ))
                .clicked()
            {
                app.config.show_iso_week_numbers = !app.config.show_iso_week_numbers;
                app.save_config();
            }

            // Compact Calendar Search Box
            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(
                    1.0_f32,
                    if app.calendar_search_query.is_empty() {
                        p.hairline
                    } else {
                        p.accent
                    },
                ))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(7, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (ir, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                        paint_icon(ui.painter(), ir, Icon::Search, p.muted);
                        ui.add(
                            egui::TextEdit::singleline(&mut app.calendar_search_query)
                                .frame(false)
                                .font(egui::FontId::proportional(11.5))
                                .desired_width(116.0)
                                .hint_text(soft_hint(
                                    i18n.pick("筛选日程/待办...", "Filter calendar..."),
                                    11.5,
                                    p,
                                )),
                        );
                        if !app.calendar_search_query.is_empty()
                            && icon_button(
                                ui,
                                Icon::Close,
                                15.0,
                                p.muted,
                                p.card_hover,
                                "",
                            )
                            .clicked()
                        {
                            app.calendar_search_query.clear();
                        }
                    });
                });
        });
    });

    ui.add_space(6.0);
    // Multi-Calendar Source Filter Pills with live 1-click color customization per source
    if !app.cache.calendars.is_empty()
        || !app.config.ics_subscriptions.is_empty()
        || app.is_caldav_enabled()
    {
        let is_zh = i18n.is_zh();
        let gcal_sources: Vec<(String, String, String, bool)> = app
            .cache
            .calendars
            .iter()
            .filter(|c| !app.config.hidden_calendar_ids.contains(&c.id))
            .map(|c| {
                (
                    c.id.clone(),
                    c.summary.clone(),
                    app.effective_calendar_hex(&c.id, &c.color_hex).to_string(),
                    app.config.calendar_color_overrides.contains_key(&c.id),
                )
            })
            .collect();
        let ics_sources: Vec<(String, String, String, bool)> = app
            .config
            .ics_subscriptions
            .iter()
            .filter(|s| s.enabled && !s.name.trim().is_empty())
            .map(|s| {
                let key = format!("ics:{}", s.id);
                (
                    key.clone(),
                    s.name.clone(),
                    app.effective_calendar_hex(&key, &s.color_hex).to_string(),
                    app.config.calendar_color_overrides.contains_key(&key),
                )
            })
            .collect();
        let mut caldav_sources: Vec<(String, String, String, bool)> = Vec::new();
        if app.is_caldav_enabled() {
            let key = crate::dav::CALDAV_CALENDAR_ID.to_string();
            caldav_sources.push((
                key.clone(),
                i18n.pick("CalDAV 日历", "CalDAV").to_string(),
                app.effective_calendar_hex(&key, &app.config.dav.color_hex)
                    .to_string(),
                app.config.calendar_color_overrides.contains_key(&key),
            ));
        }
        let mut color_updates: Vec<(String, Option<String>)> = Vec::new();

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
            let all_active = app.calendar_source_filter.is_none();
            if compact_chip_button(
                ui,
                None,
                i18n.pick("全部日历", "All Calendars"),
                24.0,
                11.0,
                if all_active { p.accent_soft } else { p.card_bg },
                p.card_hover,
                if all_active { p.accent } else { p.text_secondary },
                Stroke::new(
                    1.0_f32,
                    if all_active { p.accent } else { p.hairline },
                ),
            )
            .clicked()
            {
                app.calendar_source_filter = None;
            }

            for (cal_id, label, hex, has_ov) in gcal_sources
                .into_iter()
                .chain(caldav_sources)
                .chain(ics_sources)
            {
                let col = crate::theme::parse_hex_color(&hex);
                let active = app.calendar_source_filter.as_deref() == Some(cal_id.as_str());
                egui::Frame::NONE
                    .fill(if active {
                        Palette::with_alpha(col, 0.16)
                    } else {
                        p.card_bg
                    })
                    .stroke(Stroke::new(1.0_f32, if active { col } else { p.hairline }))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if let Some(new_hex) = calendar_color_picker_dot(
                                ui,
                                &format!("calbar_{cal_id}"),
                                &hex,
                                has_ov,
                                is_zh,
                                p,
                            ) {
                                color_updates.push((cal_id.clone(), new_hex));
                            }
                            let short_lbl: String = label.chars().take(16).collect();
                            if ui
                                .add(
                                    egui::Label::new(
                                        RichText::new(short_lbl)
                                            .size(12.0)
                                            .color(if active { col } else { p.text_secondary }),
                                    )
                                    .sense(Sense::click()),
                                )
                                .on_hover_text(i18n.pick(
                                    "点击筛选该日历，点击色点修改颜色",
                                    "Click name to filter, click dot to recolor",
                                ))
                                .clicked()
                            {
                                app.calendar_source_filter = if active {
                                    None
                                } else {
                                    Some(cal_id)
                                };
                            }
                        });
                    });
            }
        });
        for (cal_id, new_hex) in color_updates {
            app.set_calendar_color_override(&cal_id, new_hex);
        }
        ui.add_space(8.0);
    } else {
        ui.add_space(4.0);
    }

    if app.calendar_mode == CalendarLayoutMode::Week {
        render_week_calendar_view(app, ui, p, today);
        return;
    }
    if app.calendar_mode == CalendarLayoutMode::Day {
        render_day_timeline_view(app, ui, p, today);
        return;
    }

    let mut dropped_schedule: Option<(String, NaiveDate)> = None;
    let mut dropped_event: Option<(String, NaiveDate)> = None;
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_released = !ui.input(|i| i.pointer.primary_down());

    let avail = ui.available_size();
    let gap = 12.0;
    let agenda_w = (avail.x * 0.43)
        .clamp(300.0, 440.0)
        .min((avail.x - gap) * 0.48);
    let grid_w = (avail.x - agenda_w - gap - 2.0).max(310.0);
    let grid_h = (avail.y - 4.0).max(320.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ── Left: High-Density 7×6 Month Grid inside One Sleek Rounded Card ──
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_size(Vec2::new(grid_w, grid_h));
                    ui.set_max_size(Vec2::new(grid_w, grid_h));
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
                    let header_h = 26.0;
                    let show_wk = app.config.show_iso_week_numbers;
                    let wk_col_w = if show_wk { 28.0_f32 } else { 0.0_f32 };
                    let cell_w = (grid_w - wk_col_w) / 7.0;
                    let cell_h = ((grid_h - header_h) / 6.0).max(52.0);

                    // Weekday header row
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(Vec2::new(grid_w, header_h), Sense::hover());
                    ui.painter().rect_filled(
                        hdr_rect,
                        CornerRadius {
                            nw: 16,
                            ne: 16,
                            sw: 0,
                            se: 0,
                        },
                        p.sidebar_bg,
                    );
                    if show_wk {
                        ui.painter().text(
                            Pos2::new(hdr_rect.left() + wk_col_w * 0.5, hdr_rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            i18n.pick("周", "W"),
                            egui::FontId::proportional(10.0),
                            p.muted,
                        );
                    }
                    for (i, wd) in weekdays.iter().enumerate() {
                        let is_weekend = if app.config.week_starts_monday {
                            i >= 5
                        } else {
                            i == 0 || i == 6
                        };
                        let cx = hdr_rect.left() + wk_col_w + (i as f32 + 0.5) * cell_w;
                        ui.painter().text(
                            Pos2::new(cx, hdr_rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            *wd,
                            egui::FontId::proportional(11.0),
                            if is_weekend { p.accent } else { p.muted },
                        );
                    }
                    ui.painter().line_segment(
                        [hdr_rect.left_bottom(), hdr_rect.right_bottom()],
                        Stroke::new(1.0_f32, p.hairline),
                    );

                    // 6×7 high-density day cells showing BOTH events and due tasks!
                    let days = month_grid_days(month, app.config.week_starts_monday);
                    for (row_idx, week) in days.chunks(7).enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            if show_wk {
                                let (wk_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(wk_col_w, cell_h),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    wk_rect,
                                    CornerRadius::ZERO,
                                    Palette::with_alpha(p.sidebar_bg, 0.55),
                                );
                                if row_idx > 0 {
                                    ui.painter().line_segment(
                                        [wk_rect.left_top(), wk_rect.right_top()],
                                        Stroke::new(1.0_f32, p.hairline),
                                    );
                                }
                                ui.painter().line_segment(
                                    [wk_rect.right_top(), wk_rect.right_bottom()],
                                    Stroke::new(1.0_f32, p.hairline),
                                );
                                if let Some(anchor) = week.get(3).or_else(|| week.first()) {
                                    ui.painter().text(
                                        Pos2::new(wk_rect.center().x, wk_rect.top() + 14.0),
                                        egui::Align2::CENTER_CENTER,
                                        format!("W{:02}", anchor.iso_week().week()),
                                        egui::FontId::proportional(9.5),
                                        p.muted,
                                    );
                                }
                            }
                            for (col_idx, &day) in week.iter().enumerate() {
                                let in_month = day.month() == month.month();
                                let is_today = day == today;
                                let is_selected = day == app.main_selected_date;

                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(cell_w, cell_h),
                                    Sense::click(),
                                );
                                let drag_hover = (app.calendar_drag_task_id.is_some()
                                    || app.calendar_drag_event_id.is_some())
                                    && pointer_pos.is_some_and(|pos| rect.contains(pos));
                                if drag_hover && pointer_released {
                                    if let Some(tid) = app.calendar_drag_task_id.clone() {
                                        dropped_schedule = Some((tid, day));
                                    } else if let Some(eid) = app.calendar_drag_event_id.clone() {
                                        dropped_event = Some((eid, day));
                                    }
                                }
                                if resp.double_clicked() {
                                    app.main_selected_date = day;
                                    app.open_quick_add_prefilled(true, Some(day), None);
                                } else if resp.clicked() {
                                    app.main_selected_date = day;
                                    // Return right panel to the newly selected day's full agenda
                                    app.edit_draft = None;
                                    app.event_edit_draft = None;
                                    app.readonly_event_detail = None;
                                }

                                let fill = if drag_hover {
                                    Palette::with_alpha(p.accent, 0.22)
                                } else if is_selected {
                                    p.accent_soft
                                } else if resp.hovered() {
                                    p.card_hover
                                } else if in_month {
                                    p.card_bg
                                } else {
                                    Palette::with_alpha(p.sidebar_bg, 0.65)
                                };
                                ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);

                                if col_idx > 0 {
                                    ui.painter().line_segment(
                                        [rect.left_top(), rect.left_bottom()],
                                        Stroke::new(1.0_f32, p.hairline),
                                    );
                                }
                                if row_idx > 0 {
                                    ui.painter().line_segment(
                                        [rect.left_top(), rect.right_top()],
                                        Stroke::new(1.0_f32, p.hairline),
                                    );
                                }
                                if drag_hover || is_selected {
                                    ui.painter().rect_stroke(
                                        rect.shrink(0.5),
                                        CornerRadius::same(4),
                                        Stroke::new(if drag_hover { 1.8_f32 } else { 1.4_f32 }, p.accent),
                                        StrokeKind::Inside,
                                    );
                                }

                                let is_weekend_day = matches!(
                                    day.weekday(),
                                    chrono::Weekday::Sat | chrono::Weekday::Sun
                                );
                                let num_center = Pos2::new(rect.left() + 13.0, rect.top() + 11.0);
                                if is_today {
                                    ui.painter().circle_filled(num_center, 8.5, p.accent);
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
                                    Palette::with_alpha(p.muted, 0.48)
                                };
                                ui.painter().text(
                                    num_center,
                                    egui::Align2::CENTER_CENTER,
                                    day.day().to_string(),
                                    egui::FontId::proportional(11.0),
                                    num_col,
                                );

                                // Non-overlapping lunar sublabel beside day number
                                if app.config.show_lunar_calendar && rect.width() >= 66.0 {
                                    if let Some((lunar_txt, is_fest)) =
                                        crate::lunar::lunar_cell_label(day)
                                    {
                                        let l_col = if !in_month {
                                            Palette::with_alpha(p.muted, 0.36)
                                        } else if is_fest {
                                            p.accent
                                        } else {
                                            Palette::with_alpha(p.muted, 0.72)
                                        };
                                        ui.painter().text(
                                            Pos2::new(rect.left() + 24.0, rect.top() + 11.0),
                                            egui::Align2::LEFT_CENTER,
                                            lunar_txt,
                                            egui::FontId::proportional(9.0),
                                            l_col,
                                        );
                                    }
                                }

                                // Top-right: statutory Rest (休) / Workday (班) micro-badge or subtle count
                                let holiday_kind = if app.config.show_holiday_badges {
                                    crate::lunar::legal_holiday_badge(day)
                                } else {
                                    None
                                };
                                if let Some(hk) = holiday_kind {
                                    let (bg_c, fg_c) = match hk {
                                        crate::lunar::HolidayKind::Rest => (
                                            Palette::with_alpha(p.emerald(), if in_month { 0.20 } else { 0.10 }),
                                            if in_month { p.emerald() } else { Palette::with_alpha(p.emerald(), 0.50) },
                                        ),
                                        crate::lunar::HolidayKind::Work => (
                                            Palette::with_alpha(p.amber(), if in_month { 0.22 } else { 0.10 }),
                                            if in_month { p.amber() } else { Palette::with_alpha(p.amber(), 0.50) },
                                        ),
                                    };
                                    let badge_r = Rect::from_min_max(
                                        Pos2::new(rect.right() - 18.0, rect.top() + 4.0),
                                        Pos2::new(rect.right() - 4.0, rect.top() + 18.0),
                                    );
                                    ui.painter().rect_filled(badge_r, CornerRadius::same(4), bg_c);
                                    ui.painter().text(
                                        badge_r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        hk.short_label(i18n.is_zh()),
                                        egui::FontId::proportional(8.5),
                                        fg_c,
                                    );
                                }

                                let cal_q = app.calendar_search_query.trim().to_lowercase();
                                let day_events: Vec<_> = app
                                    .cache
                                    .all_events()
                                    .filter(|e| {
                                        e.occurs_on(day)
                                            && !app
                                                .config
                                                .hidden_calendar_ids
                                                .contains(&e.calendar_id)
                                            && event_matches_source_filter(
                                                e,
                                                app.calendar_source_filter.as_deref(),
                                            )
                                            && (cal_q.is_empty()
                                                || e.summary.to_lowercase().contains(&cal_q))
                                    })
                                    .collect();
                                let day_tasks: Vec<_> = app
                                    .cache
                                    .tasks
                                    .iter()
                                    .filter(|t| {
                                        t.is_active()
                                            && t.due_date == Some(day)
                                            && (cal_q.is_empty()
                                                || t.title.to_lowercase().contains(&cal_q))
                                    })
                                    .collect();
                                let total_items = day_events.len() + day_tasks.len();

                                if total_items > 0 && holiday_kind.is_none() {
                                    ui.painter().text(
                                        Pos2::new(rect.right() - 5.0, rect.top() + 11.0),
                                        egui::Align2::RIGHT_CENTER,
                                        total_items.to_string(),
                                        egui::FontId::proportional(9.5),
                                        if is_selected { p.accent } else { p.muted },
                                    );
                                }

                                // Unified dense preview items: Events (bar) first, then Due Tasks (vector hollow circle)
                                let mut cell_strips: Vec<(Color32, String, bool)> =
                                    Vec::with_capacity(total_items);
                                for ev in &day_events {
                                    let col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                    let label = if let Some(st) = ev.start_time {
                                        format!("{} {}", st.format("%H:%M"), ev.summary)
                                    } else {
                                        ev.summary.clone()
                                    };
                                    cell_strips.push((col, label, false));
                                }
                                for t in &day_tasks {
                                    let col = priority_color(t.priority, p);
                                    cell_strips.push((col, t.title.clone(), true));
                                }

                                let chip_h = 13.5_f32;
                                let chip_gap = 1.5_f32;
                                let content_top = rect.top() + 21.5;
                                let avail_chips_h = (rect.bottom() - 3.0 - content_top).max(0.0);
                                let max_slots = ((avail_chips_h + chip_gap)
                                    / (chip_h + chip_gap))
                                    .floor() as usize;

                                let show_overflow =
                                    cell_strips.len() > max_slots && max_slots > 0;
                                let visible_count = if show_overflow {
                                    max_slots.saturating_sub(1)
                                } else {
                                    cell_strips.len().min(max_slots)
                                };

                                let mut y = content_top;
                                for (col, label, is_task) in cell_strips.iter().take(visible_count)
                                {
                                    let bar = Rect::from_min_size(
                                        Pos2::new(rect.left() + 3.0, y),
                                        Vec2::new((rect.width() - 6.0).max(14.0), chip_h),
                                    );
                                    ui.painter().rect_filled(
                                        bar,
                                        CornerRadius::same(3),
                                        Palette::with_alpha(*col, 0.14),
                                    );
                                    let text_left_pad = if *is_task {
                                        ui.painter().circle_stroke(
                                            Pos2::new(bar.left() + 5.5, bar.center().y),
                                            2.7,
                                            Stroke::new(1.1_f32, *col),
                                        );
                                        11.0
                                    } else {
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(
                                                bar.left_top(),
                                                Vec2::new(2.0, chip_h),
                                            ),
                                            CornerRadius::same(1),
                                            *col,
                                        );
                                        4.5
                                    };
                                    let text_clip = Rect::from_min_max(
                                        Pos2::new(bar.left() + text_left_pad, bar.top()),
                                        Pos2::new(bar.right() - 2.0, bar.bottom()),
                                    );
                                    let clipped_painter = ui.painter().with_clip_rect(text_clip);
                                    clipped_painter.text(
                                        Pos2::new(text_clip.left(), bar.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        label,
                                        egui::FontId::proportional(9.5),
                                        p.text,
                                    );
                                    y += chip_h + chip_gap;
                                }

                                if show_overflow {
                                    let more = cell_strips.len() - visible_count;
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 5.0, y + 5.5),
                                        egui::Align2::LEFT_CENTER,
                                        format!("+{more} {}", i18n.pick("项", "more")),
                                        egui::FontId::proportional(9.0),
                                        p.muted,
                                    );
                                }

                                if total_items > 0 {
                                    let mut tip = String::new();
                                    for ev in &day_events {
                                        if !tip.is_empty() {
                                            tip.push('\n');
                                        }
                                        tip.push_str(&format!(
                                            "• {} ({})",
                                            ev.summary,
                                            ev.time_label()
                                        ));
                                    }
                                    for t in &day_tasks {
                                        if !tip.is_empty() {
                                            tip.push('\n');
                                        }
                                        tip.push_str(&format!("- {}", t.title));
                                    }
                                    resp.on_hover_text(tip);
                                }
                            }
                        });
                    }
                });
            });

        // ── Right (43%): Generous Day Agenda OR In-Place Detail Drawer (NEVER crushes into 3 columns!) ──
        egui::Frame::NONE
            .fill(p.sidebar_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    let inner_w = (agenda_w - 28.0).max(220.0);
                    ui.set_min_size(Vec2::new(inner_w, grid_h - 28.0));
                    ui.set_max_size(Vec2::new(inner_w, grid_h - 28.0));

                    let has_inplace_detail = app.edit_draft.is_some()
                        || app.event_edit_draft.is_some()
                        || app.readonly_event_detail.is_some();

                    if has_inplace_detail {
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(i18n.pick(
                                            "← 返回当日日程与待办",
                                            "← Back to Day Agenda",
                                        ))
                                        .size(12.0)
                                        .color(p.accent),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                app.edit_draft = None;
                                app.event_edit_draft = None;
                                app.readonly_event_detail = None;
                            }
                        });
                        ui.add_space(6.0);
                        paint_hairline(ui, p.hairline);
                        ui.add_space(8.0);
                        if app.edit_draft.is_some() {
                            render_task_detail_drawer(app, ui, p);
                        } else if app.event_edit_draft.is_some() {
                            render_event_detail_drawer(app, ui, p);
                        } else if app.readonly_event_detail.is_some() {
                            render_readonly_event_detail_drawer(app, ui, p);
                        }
                        return;
                    }

                    let sel = app.main_selected_date;
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            let wd_str = i18n.weekday_cn_or_en(sel.weekday());
                            ui.label(
                                RichText::new(format!("{} · {wd_str}", sel.format("%m月%d日")))
                                    .size(15.0)
                                    .strong()
                                    .color(p.text),
                            );
                            let sub = if app.config.show_lunar_calendar {
                                crate::lunar::lunar_header_label(sel).unwrap_or_else(|| {
                                    if sel == today {
                                        i18n.pick("今天 · 完整日程与待办", "Today · Full Agenda & Tasks").to_string()
                                    } else {
                                        i18n.pick("点击任意项原地查看详情", "Click any item for details").to_string()
                                    }
                                })
                            } else if sel == today {
                                i18n.pick("今天 · 完整日程与待办", "Today · Full Agenda & Tasks").to_string()
                            } else if sel == today + Duration::days(1) {
                                i18n.pick("明天 · 完整日程与待办", "Tomorrow · Full Agenda").to_string()
                            } else {
                                i18n.pick("点击任意项原地查看详情", "Click any item for details").to_string()
                            };
                            ui.label(RichText::new(sub).size(12.0).color(p.muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if surface_button(
                                ui,
                                Some(Icon::Plus),
                                i18n.pick("日程", "Event"),
                                true,
                                p,
                            )
                            .clicked()
                            {
                                app.open_quick_add_prefilled(true, Some(sel), None);
                            }
                        });
                    });

                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .id_salt("calendar_agenda_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(inner_w);

                            ui.label(
                                RichText::new(i18n.pick("日历日程（Google + .ics）", "Calendar Events"))
                                    .size(12.5)
                                    .strong()
                                    .color(p.muted),
                            );
                        ui.add_space(6.0);

                        let day_events: Vec<_> = app
                            .cache
                            .all_events()
                            .filter(|e| {
                                e.occurs_on(sel)
                                    && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                                    && event_matches_source_filter(
                                        e,
                                        app.calendar_source_filter.as_deref(),
                                    )
                            })
                            .cloned()
                            .collect();

                        if day_events.is_empty() {
                            ui.label(
                                RichText::new(i18n.pick("当天暂无日程", "No events scheduled"))
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        } else {
                            for ev in day_events {
                                let col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                let is_ics = ev.id.starts_with("ics:") || ev.calendar_id.starts_with("ics:");
                                let meeting_url = ev.meeting_url();
                                let ev_selected = app
                                    .event_edit_draft
                                    .as_ref()
                                    .is_some_and(|d| d.event_id == ev.id)
                                    || app
                                        .readonly_event_detail
                                        .as_ref()
                                        .is_some_and(|d| d.id == ev.id);
                                let mut ev_clicked = false;
                                let ev_frame = egui::Frame::NONE
                                    .fill(if ev_selected { p.card_hover } else { p.card_bg })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if ev_selected { p.accent } else { p.hairline },
                                    ))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_top(|ui| {
                                            let (bar, _) = ui.allocate_exact_size(
                                                Vec2::new(3.5, 28.0),
                                                Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                bar,
                                                CornerRadius::same(2),
                                                col,
                                            );
                                            ui.vertical(|ui| {
                                                ui.set_width(ui.available_width());
                                                ui.spacing_mut().item_spacing.y = 3.0;
                                                ui.horizontal(|ui| {
                                                    let editable = event_is_editable(&ev);
                                                    let ev_resp = ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new(&ev.summary)
                                                                    .strong()
                                                                    .size(12.5)
                                                                    .color(p.text),
                                                            )
                                                            .wrap()
                                                            .sense(if editable {
                                                                Sense::click_and_drag()
                                                            } else {
                                                                Sense::click()
                                                            }),
                                                        )
                                                        .on_hover_text(if is_ics {
                                                            i18n.pick(
                                                                "点击查看 Outlook / ICS 日程详情与会议链接",
                                                                "Click to view Outlook / ICS details & meeting link",
                                                            )
                                                        } else if editable {
                                                            i18n.pick(
                                                                "点击编辑 · 拖拽到左侧日期改期 · 右键快捷操作",
                                                                "Click to edit · Drag to a date to reschedule · Right-click for actions",
                                                            )
                                                        } else {
                                                            i18n.pick(
                                                                "CalDAV 重复日程（只读保护）",
                                                                "CalDAV recurring series (read-only)",
                                                            )
                                                        });
                                                    if editable
                                                        && ev_resp
                                                            .drag_started_by(egui::PointerButton::Primary)
                                                    {
                                                        app.calendar_drag_event_id = Some(ev.id.clone());
                                                    } else if ev_resp.clicked() {
                                                        ev_clicked = true;
                                                    }
                                                    ev_resp.context_menu(|ui| {
                                                        render_event_context_menu(app, ui, &ev, today);
                                                    });
                                                    if let Some(url) = meeting_url {
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                if icon_button(
                                                                    ui,
                                                                    Icon::Video,
                                                                    20.0,
                                                                    col,
                                                                    Palette::with_alpha(col, 0.14),
                                                                    i18n.pick(
                                                                        "一键加入视频会议",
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
                                                let mut meta = ev.time_label();
                                                if let Some(span) = ev.day_span_label(app.main_selected_date, i18n.is_zh()) {
                                                    if !meta.is_empty() {
                                                        meta.push_str(" · ");
                                                    }
                                                    meta.push_str(&span);
                                                }
                                                if is_ics {
                                                    meta.push_str(" · Outlook/ICS");
                                                }
                                                if let Some(loc) = &ev.location {
                                                    if !loc.is_empty() {
                                                        meta.push_str(&format!(" · {loc}"));
                                                    }
                                                }
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(meta)
                                                            .size(12.0)
                                                            .color(p.muted),
                                                    )
                                                    .wrap(),
                                                );
                                                if let Some(desc) = &ev.description {
                                                    if !desc.trim().is_empty() {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(desc.trim())
                                                                    .size(12.0)
                                                                    .color(p.text_secondary),
                                                            )
                                                            .wrap(),
                                                        );
                                                    }
                                                }
                                            });
                                        });
                                    });
                                let card_resp = ev_frame.response.interact(Sense::click());
                                card_resp.context_menu(|ui| {
                                    render_event_context_menu(app, ui, &ev, today);
                                });
                                if ev_clicked || card_resp.clicked() {
                                    app.open_event_detail(&ev);
                                }
                                ui.add_space(5.0);
                            }
                        }

                        ui.add_space(10.0);
                        paint_hairline(ui, p.hairline);
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.pick("当日 Google Tasks 待办", "Tasks Due"))
                                    .size(12.5)
                                    .strong()
                                    .color(p.muted),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        Icon::Plus,
                                        20.0,
                                        p.accent,
                                        p.accent_soft,
                                        i18n.pick("为当天添加待办", "Add task for this day"),
                                    )
                                    .clicked()
                                    {
                                        app.open_quick_add_prefilled(false, Some(sel), None);
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);

                        let day_tasks: Vec<_> = app
                            .cache
                            .tasks
                            .iter()
                            .filter(|t| t.is_due_on(sel))
                            .cloned()
                            .collect();
                        if day_tasks.is_empty() {
                            ui.label(
                                RichText::new(i18n.pick("当天无到期任务", "No tasks due"))
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        } else {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            for t in day_tasks {
                                ui.horizontal_top(|ui| {
                                    let ring = priority_color(t.priority, p);
                                    if circular_checkbox(
                                        ui,
                                        t.is_completed(),
                                        ring,
                                        p.accent,
                                        18.0,
                                    ) {
                                        app.toggle_task_complete(&t.id, 5);
                                    }
                                    let mut rt = RichText::new(&t.title).size(12.5);
                                    if t.is_completed() {
                                        rt = rt.strikethrough().color(p.muted);
                                    } else {
                                        rt = rt.color(p.text);
                                    }
                                    if ui
                                        .add(egui::Label::new(rt).wrap().sense(Sense::click()))
                                        .clicked()
                                    {
                                        app.edit_draft = Some(TaskEditDraft::from_task(&t));
                                        app.event_edit_draft = None;
                                        app.subtask_input.clear();
                                    }
                                });
                            }
                        }

                        // ── Unscheduled Tasks section with 1-click schedule to selected day ──
                        let unscheduled: Vec<_> = app
                            .cache
                            .sorted_tasks(|t| t.is_active() && t.due_date.is_none())
                            .into_iter()
                            .cloned()
                            .collect();
                        ui.add_space(10.0);
                        paint_hairline(ui, p.hairline);
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} ({})",
                                    i18n.pick("未安排日期", "Unscheduled"),
                                    unscheduled.len()
                                ))
                                .size(12.5)
                                .strong()
                                .color(p.muted),
                            );
                        });
                        ui.add_space(6.0);
                        if unscheduled.is_empty() {
                            ui.label(
                                RichText::new(i18n.pick("所有任务均已安排日期", "All tasks scheduled"))
                                    .size(12.5)
                                    .color(p.muted),
                            );
                        } else {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            let schedule_lbl = format!("→ {}", sel.format("%m/%d"));
                            for t in unscheduled.iter().take(15) {
                                let is_dragging_this =
                                    app.calendar_drag_task_id.as_deref() == Some(t.id.as_str());
                                egui::Frame::NONE
                                    .fill(if is_dragging_this { p.accent_soft } else { p.card_bg })
                                    .stroke(Stroke::new(
                                        if is_dragging_this { 1.2_f32 } else { 1.0_f32 },
                                        if is_dragging_this { p.accent } else { p.hairline },
                                    ))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (grip_r, grip_resp) = ui.allocate_exact_size(
                                                Vec2::splat(15.0),
                                                Sense::drag(),
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                grip_r.shrink(1.0),
                                                Icon::Grip,
                                                if grip_resp.hovered() || is_dragging_this {
                                                    p.accent
                                                } else {
                                                    p.muted
                                                },
                                            );
                                            if grip_resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                            }
                                            if grip_resp.drag_started_by(egui::PointerButton::Primary) {
                                                app.calendar_drag_task_id = Some(t.id.clone());
                                            }
                                            grip_resp.on_hover_text(i18n.pick(
                                                "拖拽到左侧日历格即可排期",
                                                "Drag onto a calendar day to schedule",
                                            ));

                                            let ring = priority_color(t.priority, p);
                                            if circular_checkbox(ui, false, ring, p.accent, 15.0) {
                                                app.toggle_task_complete(&t.id, 5);
                                            }
                                            ui.allocate_ui_with_layout(
                                                Vec2::new((ui.available_width() - 62.0).max(56.0), 0.0),
                                                egui::Layout::top_down(egui::Align::LEFT),
                                                |ui| {
                                                    let lbl_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&t.title)
                                                                .size(12.0)
                                                                .color(p.text),
                                                        )
                                                        .wrap()
                                                        .sense(Sense::click_and_drag()),
                                                    );
                                                    if lbl_resp.drag_started_by(egui::PointerButton::Primary) {
                                                        app.calendar_drag_task_id = Some(t.id.clone());
                                                    } else if lbl_resp.clicked() {
                                                        app.edit_draft =
                                                            Some(TaskEditDraft::from_task(t));
                                                        app.event_edit_draft = None;
                                                        app.subtask_input.clear();
                                                    }
                                                },
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let btn = egui::Button::new(
                                                        RichText::new(&schedule_lbl)
                                                            .size(11.5)
                                                            .color(p.accent),
                                                    )
                                                    .fill(p.accent_soft)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(6));
                                                    if ui
                                                        .add(btn)
                                                        .on_hover_text(i18n.pick(
                                                            "一键排期到右侧选中日期",
                                                            "Schedule to selected date",
                                                        ))
                                                        .clicked()
                                                    {
                                                        app.cache.set_task_due_date(
                                                            &t.id,
                                                            Some(sel),
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
                                                    }
                                                },
                                            );
                                        });
                                    });
                            }
                        }
                    });
                });
            });
    });

    // Floating drag preview ghost & drop resolution for calendar drag-to-schedule
    if let Some((tid, target_day)) = dropped_schedule {
        if app.cache.set_task_due_date(&tid, Some(target_day), platform::has_saved_tokens()) {
            app.main_selected_date = target_day;
            app.save_cache();
            app.trigger_sync();
            let msg = if i18n.is_zh() {
                format!("已将任务排期至 {}", target_day.format("%m月%d日"))
            } else {
                format!("Scheduled task to {}", target_day.format("%b %d"))
            };
            app.set_banner(msg);
        }
        app.calendar_drag_task_id = None;
    } else if pointer_released && app.calendar_drag_task_id.is_some() {
        app.calendar_drag_task_id = None;
    } else if let (Some(drag_id), Some(pos)) = (app.calendar_drag_task_id.as_deref(), pointer_pos) {
        if let Some(t) = app.cache.tasks.iter().find(|x| x.id == drag_id) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let ghost_pos = Pos2::new(pos.x + 12.0, pos.y - 12.0);
            let title: String = t.title.chars().take(18).collect();
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("cal_drag_ghost"),
            ));
            let text_galley = painter.layout_no_wrap(
                title,
                egui::FontId::proportional(11.5),
                Color32::WHITE,
            );
            let box_rect = Rect::from_min_size(
                ghost_pos,
                Vec2::new(text_galley.size().x + 20.0, 24.0),
            );
            painter.rect_filled(box_rect, CornerRadius::same(8), p.accent);
            painter.galley(
                Pos2::new(box_rect.left() + 10.0, box_rect.center().y - text_galley.size().y * 0.5),
                text_galley,
                Color32::WHITE,
            );
        }
    }

    if let Some((eid, target_day)) = dropped_event {
        app.reschedule_event_to_date(&eid, target_day);
        app.main_selected_date = target_day;
        app.calendar_drag_event_id = None;
    } else if pointer_released && app.calendar_drag_event_id.is_some() {
        app.calendar_drag_event_id = None;
    } else if let (Some(drag_id), Some(pos)) = (app.calendar_drag_event_id.as_deref(), pointer_pos) {
        if let Some(ev) = app.cache.events.iter().find(|x| x.id == drag_id) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let ghost_pos = Pos2::new(pos.x + 12.0, pos.y - 12.0);
            let title: String = ev.summary.chars().take(18).collect();
            let ev_col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("cal_ev_drag_ghost"),
            ));
            let text_galley = painter.layout_no_wrap(
                title,
                egui::FontId::proportional(11.5),
                Color32::WHITE,
            );
            let box_rect = Rect::from_min_size(
                ghost_pos,
                Vec2::new(text_galley.size().x + 20.0, 24.0),
            );
            painter.rect_filled(box_rect, CornerRadius::same(8), ev_col);
            painter.galley(
                Pos2::new(box_rect.left() + 10.0, box_rect.center().y - text_galley.size().y * 0.5),
                text_galley,
                Color32::WHITE,
            );
        }
    }
}

fn week_start_date(date: NaiveDate, monday_first: bool) -> NaiveDate {
    let lead = if monday_first {
        date.weekday().num_days_from_monday() as i64
    } else {
        date.weekday().num_days_from_sunday() as i64
    };
    date - Duration::days(lead)
}

fn render_week_calendar_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let start = week_start_date(app.main_selected_date, app.config.week_starts_monday);
    let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
    let col_h = (ui.available_height() - 6.0).max(200.0);
    let cal_q = app.calendar_search_query.trim().to_lowercase();
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_released = !ui.input(|i| i.pointer.primary_down());
    let mut dropped_week_task: Option<(String, NaiveDate)> = None;
    let mut dropped_week_event: Option<(String, NaiveDate)> = None;

    ui.columns(7, |cols| {
        for i in 0..7 {
            let day = start + Duration::days(i as i64);
            let is_today = day == today;
            let is_sel = day == app.main_selected_date;
            let is_wk = matches!(day.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun);
            let col_rect = cols[i].max_rect();
            let drag_hover = (app.calendar_drag_task_id.is_some()
                || app.calendar_drag_event_id.is_some())
                && pointer_pos.is_some_and(|pos| col_rect.contains(pos));
            if drag_hover && pointer_released {
                if let Some(tid) = app.calendar_drag_task_id.clone() {
                    dropped_week_task = Some((tid, day));
                } else if let Some(eid) = app.calendar_drag_event_id.clone() {
                    dropped_week_event = Some((eid, day));
                }
            }

            egui::Frame::NONE
                .fill(if drag_hover {
                    Palette::with_alpha(p.accent, 0.20)
                } else if is_sel {
                    p.accent_soft
                } else {
                    p.card_bg
                })
                .stroke(Stroke::new(
                    if drag_hover || is_sel { 1.4_f32 } else { 1.0_f32 },
                    if drag_hover || is_sel { p.accent } else { p.hairline },
                ))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(8))
                .show(&mut cols[i], |ui| {
                    ui.set_min_height(col_h - 16.0);
                    ui.set_max_height(col_h - 16.0);
                    ui.set_width(ui.available_width());

                    let hdr = ui
                        .horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.label(
                                RichText::new(weekdays[i])
                                    .size(12.0)
                                    .color(if is_wk { p.accent } else { p.muted }),
                            );
                            let day_rt = RichText::new(format!("{}/{}", day.month(), day.day()))
                                .size(12.0)
                                .strong()
                                .color(if is_today {
                                    p.accent
                                } else if is_wk {
                                    Palette::with_alpha(p.accent, 0.90)
                                } else {
                                    p.text
                                });
                            ui.label(day_rt);
                            if app.config.show_holiday_badges {
                                if let Some(hk) = crate::lunar::legal_holiday_badge(day) {
                                    let (bg_c, fg_c) = match hk {
                                        crate::lunar::HolidayKind::Rest => (
                                            Palette::with_alpha(p.emerald(), 0.20),
                                            p.emerald(),
                                        ),
                                        crate::lunar::HolidayKind::Work => (
                                            Palette::with_alpha(p.amber(), 0.22),
                                            p.amber(),
                                        ),
                                    };
                                    let (br, _) = ui.allocate_exact_size(Vec2::new(15.0, 14.0), Sense::hover());
                                    ui.painter().rect_filled(br, CornerRadius::same(4), bg_c);
                                    ui.painter().text(
                                        br.center(),
                                        egui::Align2::CENTER_CENTER,
                                        hk.short_label(i18n.is_zh()),
                                        egui::FontId::proportional(9.5),
                                        fg_c,
                                    );
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    Icon::Plus,
                                    18.0,
                                    p.muted,
                                    p.card_hover,
                                    i18n.pick("为当天新建日程或待办", "Add event/task for this day"),
                                )
                                .clicked()
                                {
                                    app.main_selected_date = day;
                                    app.open_quick_add_prefilled(true, Some(day), None);
                                }
                            });
                        })
                        .response;
                    let hdr_click = hdr.interact(Sense::click());
                    if hdr_click.double_clicked() {
                        app.main_selected_date = day;
                        app.open_quick_add_prefilled(true, Some(day), None);
                    } else if hdr_click.clicked() {
                        app.main_selected_date = day;
                    }

                    if app.config.show_lunar_calendar {
                        if let Some((lunar_txt, is_fest)) = crate::lunar::lunar_cell_label(day) {
                            ui.label(
                                RichText::new(lunar_txt)
                                    .size(11.0)
                                    .color(if is_fest { p.accent } else { p.muted }),
                            );
                        }
                    }

                    ui.add_space(4.0);
                    paint_hairline(ui, p.hairline);
                    ui.add_space(6.0);

                    egui::ScrollArea::vertical()
                        .id_salt(("week_col_scroll", i))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let day_events: Vec<_> = app
                                .cache
                                .all_events()
                                .filter(|e| {
                                    e.occurs_on(day)
                                        && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                                        && event_matches_source_filter(
                                            e,
                                            app.calendar_source_filter.as_deref(),
                                        )
                                        && (cal_q.is_empty()
                                            || e.summary.to_lowercase().contains(&cal_q))
                                })
                                .cloned()
                                .collect();
                            for ev in day_events {
                                let col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                let is_ics = ev.id.starts_with("ics:") || ev.calendar_id.starts_with("ics:");
                                let ev_selected = app
                                    .event_edit_draft
                                    .as_ref()
                                    .is_some_and(|d| d.event_id == ev.id)
                                    || app
                                        .readonly_event_detail
                                        .as_ref()
                                        .is_some_and(|d| d.id == ev.id);
                                let meeting_url = ev.meeting_url();
                                let mut clicked = false;
                                let wf = egui::Frame::NONE
                                    .fill(Palette::with_alpha(col, if ev_selected { 0.28 } else { 0.16 }))
                                    .stroke(if ev_selected {
                                        Stroke::new(1.0_f32, col)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(Margin::symmetric(7, 5))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let editable = event_is_editable(&ev);
                                        let ev_resp = ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(&ev.summary)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(p.text),
                                                )
                                                .wrap()
                                                .sense(if editable {
                                                    Sense::click_and_drag()
                                                } else {
                                                    Sense::click()
                                                }),
                                            )
                                            .on_hover_text(if is_ics {
                                                i18n.pick(
                                                    "点击查看 Outlook / ICS 日程详情与会议链接",
                                                    "Click to view Outlook / ICS details & meeting link",
                                                )
                                            } else if editable {
                                                i18n.pick(
                                                    "点击编辑 · 拖拽到其他列改期 · 右键快捷操作",
                                                    "Click to edit · Drag to another day · Right-click for actions",
                                                )
                                            } else {
                                                i18n.pick(
                                                    "CalDAV 重复日程（只读保护）",
                                                    "CalDAV recurring series (read-only)",
                                                )
                                            });
                                        if editable
                                            && ev_resp
                                                .drag_started_by(egui::PointerButton::Primary)
                                        {
                                            app.calendar_drag_event_id = Some(ev.id.clone());
                                        } else if ev_resp.clicked() {
                                            clicked = true;
                                        }
                                        ev_resp.context_menu(|ui| {
                                            render_event_context_menu(app, ui, &ev, today);
                                        });
                                        ui.horizontal(|ui| {
                                            let mut sub = ev.time_label();
                                            if let Some(span) = ev.day_span_label(day, i18n.is_zh()) {
                                                if !sub.is_empty() {
                                                    sub.push_str(" · ");
                                                }
                                                sub.push_str(&span);
                                            }
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(sub).size(11.5).color(col),
                                                )
                                                .truncate(),
                                            );
                                            if let Some(url) = meeting_url {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        if icon_button(
                                                            ui,
                                                            Icon::Video,
                                                            16.0,
                                                            col,
                                                            p.card_hover,
                                                            i18n.pick("一键加入视频会议", "Join meeting"),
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
                                let wf_resp = wf.response.interact(Sense::click());
                                wf_resp.context_menu(|ui| {
                                    render_event_context_menu(app, ui, &ev, today);
                                });
                                if clicked || wf_resp.clicked() {
                                    app.open_event_detail(&ev);
                                }
                                ui.add_space(4.0);
                            }

                            let day_tasks: Vec<_> = app
                                .cache
                                .tasks
                                .iter()
                                .filter(|t| {
                                    t.is_due_on(day)
                                        && (cal_q.is_empty()
                                            || t.title.to_lowercase().contains(&cal_q))
                                })
                                .cloned()
                                .collect();
                            for t in day_tasks {
                                ui.horizontal_top(|ui| {
                                    let ring = quadrant_color(t.quadrant, p);
                                    if circular_checkbox(ui, t.is_completed(), ring, p.accent, 15.0) {
                                        app.toggle_task_complete(&t.id, 5);
                                    }
                                    let mut rt = RichText::new(&t.title).size(12.5);
                                    if t.is_completed() {
                                        rt = rt.strikethrough().color(p.muted);
                                    } else {
                                        rt = rt.color(p.text);
                                    }
                                    let lbl_resp = ui
                                        .add(
                                            egui::Label::new(rt)
                                                .wrap()
                                                .sense(Sense::click_and_drag()),
                                        )
                                        .on_hover_text(i18n.pick(
                                            "点击查看详情，或拖拽到其他星期列重新排期",
                                            "Click for details, or drag to another day column",
                                        ));
                                    if lbl_resp.drag_started_by(egui::PointerButton::Primary) {
                                        app.calendar_drag_task_id = Some(t.id.clone());
                                    } else if lbl_resp.clicked() {
                                        app.open_task_detail(&t);
                                        app.subtask_input.clear();
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        });
                });
        }
    });

    if let Some((tid, target_day)) = dropped_week_task {
        if app
            .cache
            .set_task_due_date(&tid, Some(target_day), platform::has_saved_tokens())
        {
            app.main_selected_date = target_day;
            app.save_cache();
            app.trigger_sync();
            app.set_banner(if i18n.is_zh() {
                format!("已将任务改期至 {}", target_day.format("%m月%d日"))
            } else {
                format!("Moved task to {}", target_day.format("%b %d"))
            });
        }
        app.calendar_drag_task_id = None;
    } else if pointer_released && app.calendar_drag_task_id.is_some() {
        app.calendar_drag_task_id = None;
    } else if let (Some(drag_id), Some(pos)) = (app.calendar_drag_task_id.as_deref(), pointer_pos) {
        if let Some(t) = app.cache.tasks.iter().find(|x| x.id == drag_id) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("week_drag_ghost"),
            ));
            let title: String = t.title.chars().take(18).collect();
            let galley = painter.layout_no_wrap(title, egui::FontId::proportional(11.5), Color32::WHITE);
            let box_rect = Rect::from_min_size(
                Pos2::new(pos.x + 12.0, pos.y - 12.0),
                Vec2::new(galley.size().x + 18.0, 24.0),
            );
            painter.rect_filled(box_rect, CornerRadius::same(8), p.accent);
            painter.galley(
                Pos2::new(box_rect.left() + 9.0, box_rect.center().y - galley.size().y * 0.5),
                galley,
                Color32::WHITE,
            );
        }
    }

    if let Some((eid, target_day)) = dropped_week_event {
        app.reschedule_event_to_date(&eid, target_day);
        app.main_selected_date = target_day;
        app.calendar_drag_event_id = None;
    } else if pointer_released && app.calendar_drag_event_id.is_some() {
        app.calendar_drag_event_id = None;
    } else if let (Some(drag_id), Some(pos)) = (app.calendar_drag_event_id.as_deref(), pointer_pos) {
        if let Some(ev) = app.cache.events.iter().find(|x| x.id == drag_id) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("week_ev_drag_ghost"),
            ));
            let title: String = ev.summary.chars().take(18).collect();
            let ev_col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
            let galley = painter.layout_no_wrap(title, egui::FontId::proportional(11.5), Color32::WHITE);
            let box_rect = Rect::from_min_size(
                Pos2::new(pos.x + 12.0, pos.y - 12.0),
                Vec2::new(galley.size().x + 18.0, 24.0),
            );
            painter.rect_filled(box_rect, CornerRadius::same(8), ev_col);
            painter.galley(
                Pos2::new(box_rect.left() + 9.0, box_rect.center().y - galley.size().y * 0.5),
                galley,
                Color32::WHITE,
            );
        }
    }
}

/// 24-hour vertical Day Timeline view with live current-time indicator line, overlapping-column
/// event placement, click-hour-to-create, lunar/holiday header, and companion daily task list.
fn render_day_timeline_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let sel = app.main_selected_date;
    let now_time = Local::now().time();
    let avail = ui.available_size();
    let gap = 12.0;
    let side_w = (avail.x * 0.32).clamp(250.0, 340.0).min((avail.x - gap) * 0.42);
    let timeline_w = (avail.x - side_w - gap - 2.0).max(320.0);
    let panel_h = (avail.y - 4.0).max(320.0);

    let cal_q = app.calendar_search_query.trim().to_lowercase();
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_released = !ui.input(|i| i.pointer.primary_down());
    let mut dropped_timebox: Option<(String, u32)> = None;

    let day_events: Vec<CalendarEvent> = app
        .cache
        .all_events()
        .filter(|e| {
            e.occurs_on(sel)
                && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                && event_matches_source_filter(e, app.calendar_source_filter.as_deref())
                && (cal_q.is_empty() || e.summary.to_lowercase().contains(&cal_q))
        })
        .cloned()
        .collect();
    let all_day_events: Vec<&CalendarEvent> =
        day_events.iter().filter(|e| e.all_day || e.start_time.is_none()).collect();
    let mut timed_events: Vec<&CalendarEvent> =
        day_events.iter().filter(|e| !e.all_day && e.start_time.is_some()).collect();
    timed_events.sort_by_key(|e| e.start_time);

    let timeboxed_tasks: Vec<TaskItem> = app
        .cache
        .tasks
        .iter()
        .filter(|t| {
            !t.deleted
                && t.due_date == Some(sel)
                && t.reminder_time.is_some()
                && (cal_q.is_empty() || t.title.to_lowercase().contains(&cal_q))
        })
        .cloned()
        .collect();

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ── Left: 24-Hour Interactive Timeline Card ──
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_size(Vec2::new(timeline_w - 24.0, panel_h - 20.0));
                    ui.set_max_size(Vec2::new(timeline_w - 24.0, panel_h - 20.0));

                    // Lunar + Holiday + Hint strip
                    ui.horizontal(|ui| {
                        if app.config.show_lunar_calendar {
                            if let Some(lh) = crate::lunar::lunar_header_label(sel) {
                                ui.label(RichText::new(lh).size(12.0).color(p.accent));
                            }
                        }
                        if app.config.show_holiday_badges {
                            if let Some(hk) = crate::lunar::legal_holiday_badge(sel) {
                                let (bg_c, fg_c) = match hk {
                                    crate::lunar::HolidayKind::Rest => (
                                        Palette::with_alpha(p.emerald(), 0.18),
                                        p.emerald(),
                                    ),
                                    crate::lunar::HolidayKind::Work => (
                                        Palette::with_alpha(p.amber(), 0.20),
                                        p.amber(),
                                    ),
                                };
                                let label = match (hk, i18n.is_zh()) {
                                    (crate::lunar::HolidayKind::Rest, true) => "法定休假",
                                    (crate::lunar::HolidayKind::Work, true) => "调休上班",
                                    (crate::lunar::HolidayKind::Rest, false) => "Public Holiday",
                                    (crate::lunar::HolidayKind::Work, false) => "Workday",
                                };
                                egui::Frame::NONE
                                    .fill(bg_c)
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(label).size(11.5).strong().color(fg_c));
                                    });
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(i18n.pick(
                                    "拖拽右侧任务到时段即可时间块排期 · 点击空白新建日程",
                                    "Drag tasks from right onto any hour to timebox · Click slot to add event",
                                ))
                                .size(11.5)
                                .color(p.muted),
                            );
                        });
                    });

                    // All-day strip
                    if !all_day_events.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(i18n.pick("全天", "All-day"))
                                    .size(11.5)
                                    .strong()
                                    .color(p.muted),
                            );
                            for ev in &all_day_events {
                                let col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                let chip_lbl = if let Some(span) = ev.day_span_label(sel, i18n.is_zh()) {
                                    format!("{} · {span}", ev.summary)
                                } else {
                                    ev.summary.clone()
                                };
                                let chip_resp = compact_chip_button(
                                    ui,
                                    None,
                                    &chip_lbl,
                                    22.0,
                                    11.0,
                                    Palette::with_alpha(col, 0.18),
                                    Palette::with_alpha(col, 0.28),
                                    p.text,
                                    Stroke::new(1.0_f32, Palette::with_alpha(col, 0.45)),
                                );
                                chip_resp.context_menu(|ui| {
                                    render_event_context_menu(app, ui, ev, today);
                                });
                                if chip_resp.clicked() {
                                    app.open_event_detail(ev);
                                }
                            }
                        });
                    }

                    ui.add_space(6.0);
                    paint_hairline(ui, p.hairline);
                    ui.add_space(4.0);

                    // 24-hour scrollable grid (48px per hour)
                    let hour_h = 48.0_f32;
                    let total_h = 24.0 * hour_h;
                    let gutter_w = 48.0_f32;
                    let init_scroll_y = if sel == today {
                        ((now_time.hour() as f32 - 2.0).max(0.0)) * hour_h
                    } else {
                        7.5 * hour_h
                    };
                    let scroll_init_id = ui.id().with(("day_tl_inited", sel));
                    let needs_init_scroll = ui.ctx().data_mut(|d| {
                        let done = d.get_temp::<bool>(scroll_init_id).unwrap_or(false);
                        if !done {
                            d.insert_temp(scroll_init_id, true);
                        }
                        !done
                    });

                    let mut scroll = egui::ScrollArea::vertical()
                        .id_salt(("day_timeline_scroll", sel))
                        .auto_shrink([false, false]);
                    if needs_init_scroll {
                        scroll = scroll.vertical_scroll_offset(init_scroll_y);
                    }
                    scroll.show(ui, |ui| {
                            let grid_width = ui.available_width().max(260.0);
                            let (canvas_rect, canvas_resp) = ui.allocate_exact_size(
                                Vec2::new(grid_width, total_h),
                                Sense::click(),
                            );
                            let painter = ui.painter_at(canvas_rect);
                            let track_left = canvas_rect.left() + gutter_w;
                            let track_w = (canvas_rect.right() - track_left - 4.0).max(120.0);

                            // Highlight hovered hour slot when dragging a task for Timeboxing
                            if let (Some(drag_id), Some(pos)) =
                                (app.timebox_drag_task_id.as_deref(), pointer_pos)
                            {
                                if canvas_rect.contains(pos) && pos.x >= track_left {
                                    let rel_y = (pos.y - canvas_rect.top()).max(0.0);
                                    let target_hour = ((rel_y / hour_h).floor() as u32).min(23);
                                    let slot_rect = Rect::from_min_size(
                                        Pos2::new(
                                            track_left + 2.0,
                                            canvas_rect.top() + target_hour as f32 * hour_h + 1.0,
                                        ),
                                        Vec2::new(track_w - 4.0, hour_h - 2.0),
                                    );
                                    painter.rect(
                                        slot_rect,
                                        CornerRadius::same(8),
                                        Palette::with_alpha(p.accent, 0.22),
                                        Stroke::new(1.5_f32, p.accent),
                                        StrokeKind::Inside,
                                    );
                                    painter.text(
                                        Pos2::new(slot_rect.left() + 10.0, slot_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        if i18n.is_zh() {
                                            format!("松开鼠标排入 {:02}:00 时间块", target_hour)
                                        } else {
                                            format!("Drop to timebox at {:02}:00", target_hour)
                                        },
                                        egui::FontId::proportional(11.5),
                                        p.accent,
                                    );
                                    if pointer_released {
                                        dropped_timebox = Some((drag_id.to_string(), target_hour));
                                    }
                                }
                            }

                            // Draw 24 hour rows & subtle half-hour lines
                            for h in 0..24 {
                                let y = canvas_rect.top() + h as f32 * hour_h;
                                painter.text(
                                    Pos2::new(canvas_rect.left() + gutter_w - 8.0, y + 6.0),
                                    egui::Align2::RIGHT_CENTER,
                                    format!("{h:02}:00"),
                                    egui::FontId::proportional(11.0),
                                    p.muted,
                                );
                                painter.line_segment(
                                    [Pos2::new(track_left, y), Pos2::new(canvas_rect.right(), y)],
                                    Stroke::new(1.0_f32, p.hairline),
                                );
                                let half_y = y + hour_h * 0.5;
                                painter.line_segment(
                                    [Pos2::new(track_left, half_y), Pos2::new(canvas_rect.right(), half_y)],
                                    Stroke::new(0.6_f32, Palette::with_alpha(p.hairline, 0.45)),
                                );
                            }

                            // Compute simple greedy side-by-side column lanes for overlapping timed events
                            let mut lane_ends: Vec<u32> = Vec::new();
                            let mut placements: Vec<(usize, u32, u32, usize)> = Vec::new();
                            for (idx, ev) in timed_events.iter().enumerate() {
                                let st = ev.start_time.unwrap_or_else(|| NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default());
                                let s_min = st.hour() * 60 + st.minute();
                                let e_min = ev
                                    .end_time
                                    .map(|et| et.hour() * 60 + et.minute())
                                    .filter(|&em| em > s_min)
                                    .unwrap_or((s_min + 60).min(24 * 60));
                                let lane = lane_ends
                                    .iter()
                                    .position(|&end| end <= s_min)
                                    .unwrap_or_else(|| {
                                        lane_ends.push(0);
                                        lane_ends.len() - 1
                                    });
                                lane_ends[lane] = e_min;
                                placements.push((idx, s_min, e_min, lane));
                            }
                            let total_lanes = lane_ends.len().max(1);

                            let mut clicked_any_event = false;
                            for (idx, s_min, e_min, lane) in placements {
                                let ev = timed_events[idx];
                                let col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                let top_y = canvas_rect.top() + (s_min as f32 / 60.0) * hour_h + 1.0;
                                let h_px = (((e_min - s_min) as f32 / 60.0) * hour_h - 2.0).max(24.0);
                                let lane_w = track_w / total_lanes as f32;
                                let ev_rect = Rect::from_min_size(
                                    Pos2::new(track_left + lane as f32 * lane_w + 2.0, top_y),
                                    Vec2::new((lane_w - 6.0).max(40.0), h_px),
                                );
                                let ev_id = ui.id().with(("day_tl_ev", &ev.id, idx));
                                let ev_resp = ui.interact(ev_rect, ev_id, Sense::click());
                                if ev_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }

                                let bg = Palette::with_alpha(col, if ev_resp.hovered() { 0.28 } else { 0.18 });
                                painter.rect(
                                    ev_rect,
                                    CornerRadius::same(8),
                                    bg,
                                    Stroke::new(1.0_f32, Palette::with_alpha(col, 0.55)),
                                    StrokeKind::Inside,
                                );
                                // Crisp 3px left color rail
                                let rail = Rect::from_min_max(
                                    ev_rect.left_top(),
                                    Pos2::new(ev_rect.left() + 3.5, ev_rect.bottom()),
                                );
                                painter.rect_filled(
                                    rail,
                                    CornerRadius { nw: 8, ne: 0, sw: 8, se: 0 },
                                    col,
                                );

                                // Countdown + title + time inside clipped event block (never overflows lane!)
                                let meeting_url = ev.meeting_url();
                                let right_pad = if meeting_url.is_some() { 26.0 } else { 6.0 };
                                let ev_text_clip = Rect::from_min_max(
                                    Pos2::new(ev_rect.left() + 6.0, ev_rect.top() + 1.0),
                                    Pos2::new((ev_rect.right() - right_pad).max(ev_rect.left() + 12.0), ev_rect.bottom() - 1.0),
                                );
                                let ev_painter = painter.with_clip_rect(ev_text_clip);
                                let mut title_line = ev.summary.clone();
                                if let Some((cd, _)) = ev.countdown_badge(today, now_time, i18n.is_zh()) {
                                    if sel == today {
                                        title_line = format!("{title_line} · {cd}");
                                    }
                                }
                                let text_left = ev_rect.left() + 9.0;
                                ev_painter.text(
                                    Pos2::new(text_left, ev_rect.top() + 11.0),
                                    egui::Align2::LEFT_CENTER,
                                    title_line,
                                    egui::FontId::proportional(11.5),
                                    p.text,
                                );
                                if h_px >= 36.0 {
                                    let mut time_meta = ev.time_label();
                                    if let Some(span) = ev.day_span_label(sel, i18n.is_zh()) {
                                        if !time_meta.is_empty() {
                                            time_meta.push_str(" · ");
                                        }
                                        time_meta.push_str(&span);
                                    }
                                    ev_painter.text(
                                        Pos2::new(text_left, ev_rect.top() + 26.0),
                                        egui::Align2::LEFT_CENTER,
                                        time_meta,
                                        egui::FontId::proportional(11.0),
                                        col,
                                    );
                                }
                                if let Some(url) = meeting_url {
                                    let btn_rect = Rect::from_min_size(
                                        Pos2::new(ev_rect.right() - 22.0, ev_rect.top() + 4.0),
                                        Vec2::splat(18.0),
                                    );
                                    let btn_resp = ui.interact(
                                        btn_rect,
                                        ev_id.with("join"),
                                        Sense::click(),
                                    );
                                    paint_icon(
                                        &painter,
                                        btn_rect.shrink(2.0),
                                        Icon::Video,
                                        if btn_resp.hovered() { Color32::WHITE } else { col },
                                    );
                                    if btn_resp
                                        .on_hover_text(i18n.pick("一键加入会议", "Join meeting"))
                                        .clicked()
                                    {
                                        clicked_any_event = true;
                                        let _ = open::that(&url);
                                    }
                                }

                                ev_resp.context_menu(|ui| {
                                    render_event_context_menu(app, ui, ev, today);
                                });
                                if ev_resp.clicked() && !clicked_any_event {
                                    clicked_any_event = true;
                                    app.open_event_detail(ev);
                                }
                            }

                            // Render Timeboxed Tasks directly on the 24h timeline!
                            for (tidx, tb) in timeboxed_tasks.iter().enumerate() {
                                let Some(rt) = tb.reminder_time else { continue };
                                let s_min = rt.hour() * 60 + rt.minute();
                                let dur = tb.estimate_minutes.unwrap_or(30).clamp(25, 240);
                                let top_y = canvas_rect.top() + (s_min as f32 / 60.0) * hour_h + 1.0;
                                let h_px = ((dur as f32 / 60.0) * hour_h - 2.0).max(24.0);
                                let tb_rect = Rect::from_min_size(
                                    Pos2::new(track_left + track_w * 0.48, top_y),
                                    Vec2::new((track_w * 0.50).max(90.0), h_px),
                                );
                                let tb_id = ui.id().with(("day_tl_tb", &tb.id, tidx));
                                let tb_resp = ui.interact(tb_rect, tb_id, Sense::click());
                                if tb_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let qcol = quadrant_color(tb.quadrant, p);
                                painter.rect(
                                    tb_rect,
                                    CornerRadius::same(8),
                                    Palette::with_alpha(
                                        qcol,
                                        if tb_resp.hovered() { 0.24 } else { 0.14 },
                                    ),
                                    Stroke::new(1.1_f32, Palette::with_alpha(qcol, 0.72)),
                                    StrokeKind::Inside,
                                );
                                let prefix = if tb.is_completed() { "✓ " } else { "⏱ " };
                                let tb_painter = painter.with_clip_rect(tb_rect.shrink2(Vec2::new(6.0, 1.0)));
                                tb_painter.text(
                                    Pos2::new(tb_rect.left() + 8.0, tb_rect.top() + 11.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{prefix}{} ({}m)", tb.title, dur),
                                    egui::FontId::proportional(11.0),
                                    if tb.is_completed() { p.muted } else { p.text },
                                );
                                if tb_resp
                                    .on_hover_text(i18n.pick(
                                        "时间块任务 · 点击查看或编辑详情",
                                        "Timeboxed task · Click to view or edit",
                                    ))
                                    .clicked()
                                {
                                    clicked_any_event = true;
                                    app.open_task_detail(tb);
                                }
                            }

                            // Glowing red current-time indicator line when viewing today
                            if sel == today {
                                let now_mins = now_time.hour() as f32 * 60.0 + now_time.minute() as f32;
                                let now_y = canvas_rect.top() + (now_mins / 60.0) * hour_h;
                                let red = Color32::from_rgb(239, 68, 68);
                                painter.circle_filled(Pos2::new(track_left, now_y), 4.0, red);
                                painter.line_segment(
                                    [Pos2::new(track_left, now_y), Pos2::new(canvas_rect.right(), now_y)],
                                    Stroke::new(1.6_f32, red),
                                );
                            }

                            // Click empty time slot -> open Quick Add prefilled with date & hour!
                            if !clicked_any_event && canvas_resp.clicked() {
                                if let Some(pos) = canvas_resp.interact_pointer_pos() {
                                    if pos.x >= track_left {
                                        let rel_y = (pos.y - canvas_rect.top()).max(0.0);
                                        let hour = ((rel_y / hour_h).floor() as u32).min(23);
                                        app.open_quick_add_prefilled(
                                            true,
                                            Some(sel),
                                            NaiveTime::from_hms_opt(hour, 0, 0),
                                        );
                                    }
                                }
                            }
                        });
                });
            });

        // ── Right: Selected Day Tasks & Timeboxing Panel ──
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(12, 12))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_size(Vec2::new(side_w - 24.0, panel_h - 24.0));
                    ui.set_max_size(Vec2::new(side_w - 24.0, panel_h - 24.0));

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.pick("当日待办 & 时间块", "Day Tasks & Timebox"))
                                .size(13.5)
                                .strong()
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if surface_button(
                                ui,
                                Some(Icon::Plus),
                                i18n.pick("新建日程", "Event"),
                                true,
                                p,
                            )
                            .clicked()
                            {
                                app.open_quick_add_prefilled(true, Some(sel), None);
                            }
                        });
                    });
                    ui.add_space(6.0);
                    paint_hairline(ui, p.hairline);
                    ui.add_space(8.0);

                    let day_tasks: Vec<TaskItem> = app
                        .cache
                        .sorted_tasks_by(app.task_sort_mode, |t| {
                            (t.is_due_on(sel) || (t.is_active() && t.due_date.is_none()))
                                && (cal_q.is_empty() || t.title.to_lowercase().contains(&cal_q))
                        })
                        .into_iter()
                        .cloned()
                        .collect();
                    egui::ScrollArea::vertical()
                        .id_salt(("day_timeline_tasks_scroll", sel))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if day_tasks.is_empty() {
                                render_vector_empty_state(
                                    ui,
                                    Icon::CheckCircle,
                                    i18n.pick("当日暂无待办", "No tasks for this day"),
                                    i18n.pick(
                                        "点击左侧空白时间格或上方按钮快速安排",
                                        "Click any timeline slot or button above to schedule",
                                    ),
                                    p,
                                );
                            } else {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                for t in &day_tasks {
                                    let is_tb_drag =
                                        app.timebox_drag_task_id.as_deref() == Some(t.id.as_str());
                                    egui::Frame::NONE
                                        .fill(if is_tb_drag { p.accent_soft } else { p.sidebar_bg })
                                        .stroke(Stroke::new(
                                            if is_tb_drag { 1.3_f32 } else { 1.0_f32 },
                                            if is_tb_drag { p.accent } else { p.hairline },
                                        ))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(Margin::symmetric(8, 7))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                let (grip_r, grip_resp) = ui.allocate_exact_size(
                                                    Vec2::splat(14.0),
                                                    Sense::drag(),
                                                );
                                                paint_icon(
                                                    ui.painter(),
                                                    grip_r.shrink(1.0),
                                                    Icon::Grip,
                                                    if grip_resp.hovered() || is_tb_drag {
                                                        p.accent
                                                    } else {
                                                        p.muted
                                                    },
                                                );
                                                if grip_resp.hovered() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                                }
                                                if grip_resp.drag_started_by(egui::PointerButton::Primary) {
                                                    app.timebox_drag_task_id = Some(t.id.clone());
                                                }
                                                grip_resp.on_hover_text(i18n.pick(
                                                    "拖到左侧 24h 时间轴排入时间块",
                                                    "Drag onto the 24h timeline to timebox",
                                                ));

                                                let ring = quadrant_color(t.quadrant, p);
                                                if circular_checkbox(
                                                    ui,
                                                    t.is_completed(),
                                                    ring,
                                                    p.accent,
                                                    15.0,
                                                ) {
                                                    app.toggle_task_complete(&t.id, 5);
                                                }
                                                let mut rt = RichText::new(&t.title).size(12.0);
                                                if t.is_completed() {
                                                    rt = rt.strikethrough().color(p.muted);
                                                } else {
                                                    rt = rt.color(p.text);
                                                }
                                                let lr = ui.add(
                                                    egui::Label::new(rt)
                                                        .wrap()
                                                        .sense(Sense::click_and_drag()),
                                                );
                                                if lr.drag_started_by(egui::PointerButton::Primary) {
                                                    app.timebox_drag_task_id = Some(t.id.clone());
                                                } else if lr.clicked() {
                                                    app.open_task_detail(t);
                                                }
                                            });
                                            ui.add_space(3.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                if let Some(rt) = t.reminder_time {
                                                    soft_badge(
                                                        ui,
                                                        Some(Icon::Clock),
                                                        &rt.format("%H:%M").to_string(),
                                                        p.accent,
                                                    );
                                                    // 1-click convert timeboxed task into a real timed Calendar Event
                                                    if compact_chip_button(
                                                        ui,
                                                        None,
                                                        i18n.pick("转为日程", "→ Event"),
                                                        19.0,
                                                        10.0,
                                                        p.card_bg,
                                                        p.card_hover,
                                                        p.accent,
                                                        Stroke::new(1.0_f32, p.hairline),
                                                    )
                                                    .clicked()
                                                    {
                                                        let cal_id =
                                                            app.default_writable_calendar_id();
                                                        let dur = i64::from(t.estimate_minutes.unwrap_or(45));
                                                        let end_t = CalendarEvent::clamp_single_day_end_time(rt, dur);
                                                        app.cache.add_calendar_event(
                                                            cal_id.clone(),
                                                            t.title.clone(),
                                                            strip_metadata_from_notes(t.notes.as_deref()),
                                                            sel,
                                                            Some(rt),
                                                            Some(end_t),
                                                            false,
                                                            platform::has_saved_tokens()
                                                                && !app.config.calendar_read_only,
                                                        );
                                                        app.save_cache();
                                                        app.sync_after_calendar_write(&cal_id);
                                                        app.set_banner(
                                                            i18n.pick(
                                                                "已将该时间块转为日历日程",
                                                                "Converted timebox to Calendar Event",
                                                            )
                                                            .to_string(),
                                                        );
                                                    }
                                                } else if t.due_date.is_none() {
                                                    soft_badge(
                                                        ui,
                                                        None,
                                                        i18n.pick("未排期", "Unscheduled"),
                                                        p.muted,
                                                    );
                                                }
                                                if let Some(est) = t.estimate_minutes {
                                                    soft_badge(
                                                        ui,
                                                        None,
                                                        &format!("{est}m"),
                                                        p.success,
                                                    );
                                                }
                                            });
                                        });
                                }
                            }
                        });
                });
            });
    });

    // Resolve Timeboxing drop onto 24h timeline + draw floating drag ghost
    if let Some((tid, hour)) = dropped_timebox {
        let target_time = NaiveTime::from_hms_opt(hour, 0, 0);
        if app
            .cache
            .set_task_timebox(&tid, sel, target_time, platform::has_saved_tokens())
        {
            app.save_cache();
            app.trigger_sync();
            app.set_banner(if i18n.is_zh() {
                format!("已排入 {} {:02}:00 时间块", sel.format("%m/%d"), hour)
            } else {
                format!("Timeboxed to {} {:02}:00", sel.format("%m/%d"), hour)
            });
        }
        app.timebox_drag_task_id = None;
    } else if pointer_released && app.timebox_drag_task_id.is_some() {
        app.timebox_drag_task_id = None;
    } else if let (Some(drag_id), Some(pos)) = (app.timebox_drag_task_id.as_deref(), pointer_pos) {
        if let Some(t) = app.cache.tasks.iter().find(|x| x.id == drag_id) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("timebox_drag_ghost"),
            ));
            let title: String = t.title.chars().take(18).collect();
            let galley = painter.layout_no_wrap(
                format!("⏱ {title}"),
                egui::FontId::proportional(11.5),
                Color32::WHITE,
            );
            let box_rect = Rect::from_min_size(
                Pos2::new(pos.x + 12.0, pos.y - 12.0),
                Vec2::new(galley.size().x + 18.0, 24.0),
            );
            painter.rect_filled(box_rect, CornerRadius::same(8), p.accent);
            painter.galley(
                Pos2::new(box_rect.left() + 9.0, box_rect.center().y - galley.size().y * 0.5),
                galley,
                Color32::WHITE,
            );
        }
    }
}

