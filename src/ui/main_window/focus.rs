use super::*;

/// Embedded 2-Column Pomodoro Focus Workspace (zero floating occlusion, zero window stretching).
pub(super) fn render_focus_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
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
    let total_secs = (if app.pomodoro.is_break {
        app.pomodoro.break_minutes
    } else {
        app.pomodoro.focus_minutes
    } * 60)
        .max(1) as f32;
    let progress = 1.0 - (app.pomodoro.remaining_secs as f32 / total_secs).clamp(0.0, 1.0);
    let has_progress = !app.pomodoro.is_break && !app.pomodoro.is_at_full_duration();
    let avail = ui.available_size();
    let gap = 14.0;
    let left_w = (avail.x * 0.46)
        .clamp(240.0, 440.0)
        .min((avail.x - gap) * 0.52);
    let right_w = (avail.x - left_w - gap).max(180.0);
    let panel_h = (avail.y - 6.0).max(320.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;

        // ── Left Glass Island: Centered Glowing Focus Dial + Duration Presets + Controls ──
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                let inner_w = (left_w - 40.0).max(200.0);
                let inner_h = (panel_h - 40.0).max(280.0);
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_size(Vec2::new(inner_w, inner_h));
                let dial_size = 196.0_f32.min((inner_h - 170.0).max(132.0));
                let est_content_h = dial_size + 132.0;
                let top_pad = ((inner_h - est_content_h) * 0.44).max(6.0);

                ui.vertical_centered(|ui| {
                    ui.add_space(top_pad);
                    let phase_lbl = if let Some(title) = &app.pomodoro.task_title {
                        let short: String = title.chars().take(18).collect();
                        if app.pomodoro.running {
                            format!("{} · {short}", i18n.pick("正在专注", "Focusing"))
                        } else {
                            format!("{} · {short}", i18n.pick("已选任务", "Task"))
                        }
                    } else if app.pomodoro.is_break {
                        i18n.pick("番茄休息中", "Break Time").to_string()
                    } else if app.pomodoro.running {
                        i18n.pick("沉浸专注中", "Deep Focus").to_string()
                    } else {
                        i18n.pick("准备开始专注", "Ready to Focus").to_string()
                    };
                    soft_badge(ui, Some(Icon::Focus), &phase_lbl, pomo_col);

                    ui.add_space(16.0);

                    // Vector circular progress ring with soft ambient glow halo + big centered timer
                    let (dial_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(dial_size), Sense::hover());
                    let center = dial_rect.center();
                    let radius = dial_size * 0.44;
                    let painter = ui.painter();

                    painter.circle_stroke(
                        center,
                        radius,
                        Stroke::new(9.5_f32, Palette::with_alpha(p.border, 0.48)),
                    );
                    if progress > 0.002 {
                        let steps = 72usize;
                        let end_idx = ((steps as f32 * progress).ceil() as usize).clamp(1, steps);
                        let pts: Vec<Pos2> = (0..=end_idx)
                            .map(|i| {
                                let a = -std::f32::consts::FRAC_PI_2
                                    + (i as f32 / steps as f32) * std::f32::consts::TAU;
                                Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
                            })
                            .collect();
                        // Soft ambient glow halo behind active arc
                        painter.add(egui::Shape::line(
                            pts.clone(),
                            Stroke::new(15.5_f32, Palette::with_alpha(pomo_col, 0.20)),
                        ));
                        painter.add(egui::Shape::line(pts, Stroke::new(9.5_f32, pomo_col)));
                    }

                    painter.text(
                        Pos2::new(center.x, center.y - 6.0),
                        egui::Align2::CENTER_CENTER,
                        app.pomodoro.formatted(),
                        egui::FontId::proportional((dial_size * 0.22).clamp(26.0, 40.0)),
                        p.text,
                    );
                    let today_sessions = app
                        .cache
                        .pomodoro_history
                        .iter()
                        .filter(|r| r.finished_at.with_timezone(&Local).date_naive() == today)
                        .count();
                    let today_mins: u64 = app
                        .cache
                        .pomodoro_history
                        .iter()
                        .filter(|r| r.finished_at.with_timezone(&Local).date_naive() == today)
                        .map(|r| r.duration_minutes)
                        .sum();
                    let sub_stat = if i18n.is_zh() {
                        format!("今日 {today_sessions} 次 · {today_mins}m")
                    } else {
                        format!("Today {today_sessions}x · {today_mins}m")
                    };
                    painter.text(
                        Pos2::new(center.x, center.y + 26.0),
                        egui::Align2::CENTER_CENTER,
                        sub_stat,
                        egui::FontId::proportional(11.5),
                        p.muted,
                    );

                    ui.add_space(16.0);

                    // Duration preset chips (horizontally centered: 15m / 25m / 45m / 60m / 5m Break)
                    ui.horizontal(|ui| {
                        let presets_w = 270.0_f32;
                        ui.add_space(((inner_w - presets_w) * 0.5).max(0.0));
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for (mins, is_brk, lbl) in [
                            (15u64, false, "15m"),
                            (25u64, false, "25m"),
                            (45u64, false, "45m"),
                            (60u64, false, "60m"),
                            (5u64, true, i18n.pick("5m 休息", "5m Break")),
                        ] {
                            let active = app.pomodoro.is_break == is_brk
                                && if is_brk {
                                    app.pomodoro.break_minutes == mins
                                } else {
                                    app.pomodoro.focus_minutes == mins
                                };
                            let btn = egui::Button::new(
                                RichText::new(lbl)
                                    .size(12.5)
                                    .color(if active { p.accent } else { p.text_secondary }),
                            )
                            .fill(if active { p.accent_soft } else { p.sidebar_bg })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active { p.accent } else { p.hairline },
                            ))
                            .corner_radius(CornerRadius::same(10));
                            if ui.add(btn).clicked() {
                                app.pomodoro.running = false;
                                app.pomodoro.is_break = is_brk;
                                if is_brk {
                                    app.pomodoro.break_minutes = mins;
                                } else {
                                    app.pomodoro.focus_minutes = mins;
                                }
                                app.pomodoro.remaining_secs = mins * 60;
                            }
                        }
                    });

                    ui.add_space(12.0);

                    // Primary playback controls (horizontally centered)
                    ui.horizontal(|ui| {
                        let btns_w = if has_progress { 256.0_f32 } else { 164.0_f32 };
                        ui.add_space(((inner_w - btns_w) * 0.5).max(0.0));
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if accent_button(
                            ui,
                            Some(if app.pomodoro.running {
                                Icon::Pause
                            } else {
                                Icon::Play
                            }),
                            if app.pomodoro.running {
                                i18n.pick("暂停专注", "Pause")
                            } else if has_progress || app.pomodoro.is_break {
                                i18n.pick("继续计时", "Resume")
                            } else {
                                i18n.pick("开始专注", "Start Focus")
                            },
                            p,
                        )
                        .clicked()
                        {
                            app.pomodoro.toggle();
                            app.sync_tray_tooltip();
                        }

                        if has_progress
                            && surface_button(
                                ui,
                                Some(Icon::Check),
                                i18n.pick("完成并记录", "Finish & Log"),
                                true,
                                p,
                            )
                            .clicked()
                        {
                            let mins = app.pomodoro.elapsed_focus_minutes();
                            app.pomodoro.running = false;
                            app.pomodoro.completed_sessions += 1;
                            app.pomodoro.reset();
                            app.open_pomodoro_complete_modal(mins);
                        }

                        if surface_button(
                            ui,
                            Some(Icon::Sync),
                            i18n.pick("重置", "Reset"),
                            true,
                            p,
                        )
                        .clicked()
                        {
                            app.pomodoro.reset();
                            app.sync_tray_tooltip();
                        }
                    });

                    ui.add_space(12.0);

                    // Daily Focus Goal Ring + Goal Adjuster + Floating Mini Pomodoro Bar toggle
                    let goal = app.config.daily_focus_goal_pomodoros.max(1);
                    let goal_ratio = (today_sessions as f32 / goal as f32).clamp(0.0, 1.0);
                    egui::Frame::NONE
                        .fill(p.sidebar_bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let (gr, _) =
                                    ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                                let gc = gr.center();
                                let gr_rad = 10.5_f32;
                                ui.painter().circle_stroke(
                                    gc,
                                    gr_rad,
                                    Stroke::new(2.8_f32, p.hairline),
                                );
                                let segs = (goal_ratio * 32.0).round() as usize;
                                if segs > 0 {
                                    let pts: Vec<Pos2> = (0..=segs)
                                        .map(|k| {
                                            let a = -std::f32::consts::FRAC_PI_2
                                                + (k as f32 / 32.0) * std::f32::consts::TAU;
                                            Pos2::new(gc.x + gr_rad * a.cos(), gc.y + gr_rad * a.sin())
                                        })
                                        .collect();
                                    ui.painter().add(egui::Shape::line(
                                        pts,
                                        Stroke::new(
                                            2.8_f32,
                                            if today_sessions as u32 >= goal {
                                                p.success
                                            } else {
                                                p.accent
                                            },
                                        ),
                                    ));
                                }
                                ui.painter().text(
                                    gc,
                                    egui::Align2::CENTER_CENTER,
                                    format!("{}%", (goal_ratio * 100.0).round() as u32),
                                    egui::FontId::proportional(7.5),
                                    p.text,
                                );

                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(
                                        RichText::new(if i18n.is_zh() {
                                            format!("今日目标 {today_sessions}/{goal} 番茄")
                                        } else {
                                            format!("Daily Goal {today_sessions}/{goal} sessions")
                                        })
                                        .size(12.5)
                                        .strong()
                                        .color(p.text),
                                    );
                                    ui.label(
                                        RichText::new(if today_sessions as u32 >= goal {
                                            i18n.pick("已达成今日专注目标！", "Daily focus goal reached!")
                                        } else {
                                            i18n.pick("保持节奏，稳步推进", "Stay in flow")
                                        })
                                        .size(10.0)
                                        .color(if today_sessions as u32 >= goal {
                                            p.success
                                        } else {
                                            p.muted
                                        }),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if pill_chip(
                                            ui,
                                            if app.config.show_mini_pomodoro_widget {
                                                i18n.pick("悬浮条 ✓", "Mini Bar ✓")
                                            } else {
                                                i18n.pick("悬浮条", "Mini Bar")
                                            },
                                            app.config.show_mini_pomodoro_widget,
                                            p,
                                        )
                                        .on_hover_text(i18n.pick(
                                            "切换始终置顶的极简悬浮番茄条",
                                            "Toggle always-on-top floating Mini Pomodoro Bar",
                                        ))
                                        .clicked()
                                        {
                                            app.config.show_mini_pomodoro_widget =
                                                !app.config.show_mini_pomodoro_widget;
                                            app.save_config();
                                        }
                                        if compact_chip_button(
                                            ui,
                                            None,
                                            "+",
                                            22.0,
                                            12.0,
                                            p.card_bg,
                                            p.card_hover,
                                            p.text,
                                            Stroke::new(1.0_f32, p.hairline),
                                        )
                                        .clicked()
                                        {
                                            app.config.daily_focus_goal_pomodoros =
                                                (app.config.daily_focus_goal_pomodoros + 1).min(24);
                                            app.save_config();
                                        }
                                        if compact_chip_button(
                                            ui,
                                            None,
                                            "−",
                                            22.0,
                                            12.0,
                                            p.card_bg,
                                            p.card_hover,
                                            p.text,
                                            Stroke::new(1.0_f32, p.hairline),
                                        )
                                        .clicked()
                                        {
                                            app.config.daily_focus_goal_pomodoros =
                                                app.config.daily_focus_goal_pomodoros.saturating_sub(1).max(1);
                                            app.save_config();
                                        }
                                    },
                                );
                            });
                        });
                });
            });

        // ── Right Glass Island: Pickable Active Task Queue + Today's Focus History ──
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.glass_rim))
            .corner_radius(CornerRadius::same(18))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                let inner_w = (right_w - 32.0).max(180.0);
                let inner_h = (panel_h - 32.0).max(260.0);
                ui.set_min_size(Vec2::new(inner_w, inner_h));
                ui.set_max_size(Vec2::new(inner_w, inner_h));

                ui.vertical(|ui| {
                ui.set_width(inner_w);
                let today_records: Vec<_> = app
                    .cache
                    .pomodoro_history
                    .iter()
                    .filter(|r| r.finished_at.with_timezone(&Local).date_naive() == today)
                    .cloned()
                    .collect();
                let today_mins: u64 = today_records.iter().map(|r| r.duration_minutes).sum();

                // ── Compact 7-Day Vector Focus Trend & Streak Card (0 extra deps / 0 RAM) ──
                let mut day_totals = [(today, 0_u64); 7];
                for (i, slot) in day_totals.iter_mut().enumerate() {
                    let d = today - Duration::days((6 - i) as i64);
                    let m: u64 = app
                        .cache
                        .pomodoro_history
                        .iter()
                        .filter(|r| r.finished_at.with_timezone(&Local).date_naive() == d)
                        .map(|r| r.duration_minutes)
                        .sum();
                    *slot = (d, m);
                }
                let week_mins: u64 = day_totals.iter().map(|(_, m)| *m).sum();
                let mut streak_days: u32 = 0;
                for offset in 0..365_i64 {
                    let d = today - Duration::days(offset);
                    let has_focus = app
                        .cache
                        .pomodoro_history
                        .iter()
                        .any(|r| r.finished_at.with_timezone(&Local).date_naive() == d);
                    if has_focus {
                        streak_days += 1;
                    } else if offset == 0 {
                        continue; // allow streak from yesterday before today's first session
                    } else {
                        break;
                    }
                }
                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.pick("近 7 日专注趋势", "7-Day Focus Trend"))
                                    .size(12.5)
                                    .strong()
                                    .color(p.text_secondary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                if compact_chip_button(
                                    ui,
                                    None,
                                    i18n.pick("工时 CSV", "CSV"),
                                    20.0,
                                    10.0,
                                    p.card_bg,
                                    p.card_hover,
                                    p.text_secondary,
                                    Stroke::new(1.0_f32, p.hairline),
                                )
                                .on_hover_text(i18n.pick("导出任务与专注工时 CSV 表格", "Export tasks & focus timesheet CSV"))
                                .clicked()
                                {
                                    app.export_interop_file("csv");
                                }
                                if compact_chip_button(
                                    ui,
                                    None,
                                    i18n.pick("周报 MD", "Weekly MD"),
                                    20.0,
                                    10.0,
                                    p.accent_soft,
                                    p.card_hover,
                                    p.accent,
                                    Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)),
                                )
                                .on_hover_text(i18n.pick("导出近 7 日周报与工时 Markdown", "Export 7-day Markdown report"))
                                .clicked()
                                {
                                    app.export_interop_file("weekly_md");
                                }
                                let stats_txt = if i18n.is_zh() {
                                    format!("本周 {week_mins}m · 连续 {streak_days} 天")
                                } else {
                                    format!("7d {week_mins}m · {streak_days}d")
                                };
                                ui.label(RichText::new(stats_txt).size(10.5).color(p.accent));
                            });
                        });
                        ui.add_space(6.0);
                        let max_m = day_totals.iter().map(|(_, m)| *m).max().unwrap_or(0).max(25) as f32;
                        let chart_w = ui.available_width();
                        let (chart_rect, _) =
                            ui.allocate_exact_size(Vec2::new(chart_w, 52.0), Sense::hover());
                        let col_w = chart_rect.width() / 7.0;
                        let bar_w = (col_w * 0.44).clamp(10.0, 22.0);
                        let bar_area_h = 34.0_f32;
                        let bar_bottom = chart_rect.top() + bar_area_h;

                        for (idx, (d, mins)) in day_totals.iter().enumerate() {
                            let cx = chart_rect.left() + col_w * (idx as f32 + 0.5);
                            let frac = (*mins as f32 / max_m).clamp(0.0, 1.0);
                            let h = if *mins > 0 {
                                (bar_area_h * frac).max(5.0)
                            } else {
                                3.0
                            };
                            let bar_r = Rect::from_min_max(
                                Pos2::new(cx - bar_w * 0.5, bar_bottom - h),
                                Pos2::new(cx + bar_w * 0.5, bar_bottom),
                            );
                            let is_td = *d == today;
                            let bar_col = if *mins == 0 {
                                Palette::with_alpha(p.border, 0.55)
                            } else if is_td {
                                p.accent
                            } else {
                                Palette::with_alpha(p.accent, 0.52)
                            };
                            ui.painter().rect_filled(bar_r, CornerRadius::same(4), bar_col);
                            if *mins > 0 {
                                let hover_hit = ui.interact(
                                    Rect::from_min_max(
                                        Pos2::new(cx - col_w * 0.45, chart_rect.top()),
                                        Pos2::new(cx + col_w * 0.45, chart_rect.bottom()),
                                    ),
                                    ui.id().with(("focus_bar", idx)),
                                    Sense::hover(),
                                );
                                hover_hit.on_hover_text(format!("{} · {mins}m", d.format("%m/%d")));
                            }
                            let day_lbl = if is_td {
                                i18n.pick("今", "Now").to_string()
                            } else {
                                let w = i18n.weekday_cn_or_en(d.weekday());
                                w.strip_prefix('周').unwrap_or(w).to_string()
                            };
                            ui.painter().text(
                                Pos2::new(cx, bar_bottom + 10.0),
                                egui::Align2::CENTER_CENTER,
                                day_lbl,
                                egui::FontId::proportional(11.0),
                                if is_td { p.accent } else { p.muted },
                            );
                        }
                    });
                ui.add_space(10.0);

                // ── Embedded Daily Habit Tracker (14-Day Mini Heatmap, 0 extra windows) ──
                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let done_habits_today = app
                            .cache
                            .habits
                            .iter()
                            .filter(|h| h.is_done_on(today))
                            .count();
                        let total_habits = app.cache.habits.len();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.pick("每日习惯打卡", "Daily Habits"))
                                    .size(12.5)
                                    .strong()
                                    .color(p.text_secondary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{done_habits_today}/{total_habits}"))
                                        .size(10.5)
                                        .strong()
                                        .color(if total_habits > 0 && done_habits_today == total_habits {
                                            p.success
                                        } else {
                                            p.accent
                                        }),
                                );
                            });
                        });
                        ui.add_space(5.0);

                        let habits_snapshot = app.cache.habits.clone();
                        let mut toggle_habit_id: Option<String> = None;
                        let mut delete_habit_id: Option<String> = None;
                        for h in &habits_snapshot {
                            let h_col = crate::theme::parse_hex_color(&h.color_hex);
                            let done_today = h.is_done_on(today);
                            let streak = h.streak(today);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if circular_checkbox(ui, done_today, h_col, h_col, 16.0) {
                                    toggle_habit_id = Some(h.id.clone());
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&h.name)
                                            .size(12.5)
                                            .color(if done_today { p.muted } else { p.text }),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if icon_button(
                                            ui,
                                            Icon::Trash,
                                            16.0,
                                            p.muted,
                                            Palette::with_alpha(p.danger, 0.14),
                                            i18n.pick("删除习惯", "Delete habit"),
                                        )
                                        .clicked()
                                        {
                                            delete_habit_id = Some(h.id.clone());
                                        }
                                        // 14-day pure-vector mini heatmap
                                        let cell = 6.5_f32;
                                        let gap_c = 2.0_f32;
                                        let hm_w = 14.0 * cell + 13.0 * gap_c;
                                        let (hm_r, _) = ui.allocate_exact_size(
                                            Vec2::new(hm_w, cell + 2.0),
                                            Sense::hover(),
                                        );
                                        for k in 0..14 {
                                            let d = today - Duration::days((13 - k) as i64);
                                            let hit = h.is_done_on(d);
                                            let x = hm_r.left() + k as f32 * (cell + gap_c);
                                            let cr = Rect::from_min_size(
                                                Pos2::new(x, hm_r.top() + 1.0),
                                                Vec2::splat(cell),
                                            );
                                            ui.painter().rect_filled(
                                                cr,
                                                CornerRadius::same(2),
                                                if hit {
                                                    h_col
                                                } else {
                                                    Palette::with_alpha(p.border, 0.45)
                                                },
                                            );
                                        }
                                        if streak > 0 {
                                            ui.label(
                                                RichText::new(format!("{streak}d"))
                                                    .size(10.0)
                                                    .strong()
                                                    .color(h_col),
                                            );
                                        }
                                    },
                                );
                            });
                            ui.add_space(3.0);
                        }
                        if let Some(hid) = toggle_habit_id {
                            app.cache.toggle_habit_on_date(&hid, today);
                            app.save_cache();
                        }
                        if let Some(hid) = delete_habit_id {
                            app.cache.delete_habit(&hid);
                            app.save_cache();
                        }

                        // Compact inline add habit bar
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut app.new_habit_input)
                                    .font(egui::FontId::proportional(11.5))
                                    .desired_width((ui.available_width() - 32.0).max(80.0))
                                    .hint_text(soft_hint(
                                        i18n.pick("添加新习惯（如 每日阅读 20m）...", "Add daily habit..."),
                                        11.5,
                                        p,
                                    )),
                            );
                            let enter = (r.lost_focus() || r.has_focus())
                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let clicked = icon_button(
                                ui,
                                Icon::Plus,
                                20.0,
                                p.accent,
                                p.accent_soft,
                                i18n.pick("添加习惯", "Add habit"),
                            )
                            .clicked();
                            if (enter || clicked) && !app.new_habit_input.trim().is_empty() {
                                let title = app.new_habit_input.trim().to_string();
                                app.new_habit_input.clear();
                                let colors = ["#10B981", "#3B82F6", "#8B5CF6", "#F59E0B", "#EC4899"];
                                let col = colors[app.cache.habits.len() % colors.len()].to_string();
                                app.cache.add_habit(title, col);
                                app.cache.is_demo_data = false;
                                app.save_cache();
                            }
                        });
                    });
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n.pick("选择待办开始专注", "Pick a Task to Focus"))
                            .size(14.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        soft_badge(
                            ui,
                            Some(Icon::Clock),
                            &if i18n.is_zh() {
                                format!("今日 {} 次 · {}m", today_records.len(), today_mins)
                            } else {
                                format!("Today {}x · {}m", today_records.len(), today_mins)
                            },
                            p.accent,
                        );
                    });
                });
                ui.add_space(10.0);

                let active_tasks: Vec<TaskItem> = app
                    .cache
                    .sorted_tasks_by(app.task_sort_mode, |t| t.is_active() && t.parent_id.is_none())
                    .into_iter()
                    .cloned()
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("focus_workspace_right_scroll")
                    .max_height((inner_h - 38.0).max(160.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 6.0;

                        if active_tasks.is_empty() {
                            ui.label(
                                RichText::new(i18n.pick(
                                    "当前没有未完成任务，可直接在左侧开始自由专注。",
                                    "No pending tasks — start a Free Focus session on the left.",
                                ))
                                .size(12.0)
                                .color(p.muted),
                            );
                        } else {
                            for t in active_tasks.iter().take(24) {
                                let is_cur = app.pomodoro.task_id.as_deref() == Some(t.id.as_str());
                                let row = egui::Frame::NONE
                                    .fill(if is_cur { p.accent_soft } else { p.sidebar_bg })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_cur { p.accent } else { p.hairline },
                                    ))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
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
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&t.title)
                                                        .size(12.5)
                                                        .color(p.text),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if icon_button(
                                                        ui,
                                                        if is_cur && app.pomodoro.running {
                                                            Icon::Pause
                                                        } else {
                                                            Icon::Play
                                                        },
                                                        22.0,
                                                        p.accent,
                                                        p.accent_soft,
                                                        i18n.pick("专注此任务", "Focus this task"),
                                                    )
                                                    .clicked()
                                                    {
                                                        if is_cur {
                                                            app.pomodoro.toggle();
                                                        } else {
                                                            app.pomodoro.focus_on_task_with_id(
                                                                Some(t.id.clone()),
                                                                t.title.clone(),
                                                            );
                                                        }
                                                        app.sync_tray_tooltip();
                                                    }
                                                },
                                            );
                                        });
                                    });
                                if row.response.interact(Sense::click()).clicked() {
                                    app.pomodoro.focus_on_task_with_id(
                                        Some(t.id.clone()),
                                        t.title.clone(),
                                    );
                                    app.sync_tray_tooltip();
                                }
                            }
                        }

                        if !today_records.is_empty() {
                            ui.add_space(10.0);
                            paint_hairline(ui, p.hairline);
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(i18n.pick("今日专注记录", "Today's Focus Log"))
                                    .size(12.0)
                                    .strong()
                                    .color(p.muted),
                            );
                            for rec in today_records.iter().take(10) {
                                let ts = rec.finished_at.with_timezone(&Local).format("%H:%M");
                                egui::Frame::NONE
                                    .fill(p.sidebar_bg)
                                    .stroke(Stroke::new(1.0_f32, p.hairline))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let (ir, _) = ui.allocate_exact_size(
                                                Vec2::splat(13.0),
                                                Sense::hover(),
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                ir,
                                                Icon::CheckCircle,
                                                if rec.completed_task {
                                                    p.success
                                                } else {
                                                    p.accent
                                                },
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&rec.task_title)
                                                        .size(12.0)
                                                        .color(p.text),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{}m · {ts}",
                                                            rec.duration_minutes
                                                        ))
                                                        .size(12.0)
                                                        .color(p.muted),
                                                    );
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
}


pub(super) fn render_pomodoro_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let today = Local::now().date_naive();
    let mode = app.pomodoro_modal;
    let open = mode != PomodoroModalMode::Closed;
    let mut close_now = false;

    let win_title = match mode {
        PomodoroModalMode::PickTask => i18n.pick("番茄专注 · 选择清单任务", "Pomodoro · Pick a Task"),
        PomodoroModalMode::CompleteSession => {
            i18n.pick("番茄专注完成 · 记录完成任务", "Focus Complete · Log Task")
        }
        PomodoroModalMode::Closed => return,
    };

    if crate::ui::components::modal_scrim(ctx, "deskdo_pomodoro_modal_backdrop", p) {
        close_now = true;
    }

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(380.0, 520.0);
    let max_h = (screen.y - 44.0).clamp(320.0, 490.0);

    let win_resp = egui::Window::new("deskdo_pomodoro_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(win_w)
        .max_width(win_w)
        .max_height(max_h)
        .frame(
            egui::Frame::NONE
                .fill(p.card_bg)
                .stroke(Stroke::new(1.2_f32, Palette::with_alpha(p.accent, 0.65)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width((win_w - 36.0).max(340.0));
            if crate::ui::components::modal_header(
                ui,
                Icon::Focus,
                win_title,
                i18n.pick("关闭 (Esc)", "Close (Esc)"),
                p,
            ) {
                close_now = true;
            }
            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .id_salt(("pomodoro_modal_outer_scroll", mode as u8))
                .auto_shrink([false, true])
                .max_height((max_h - 80.0).max(220.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match mode {
            PomodoroModalMode::PickTask => {
                // Duration selector pills
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(i18n.pick("专注时长：", "Duration:"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    for mins in [15_u64, 25, 45, 60] {
                        let lbl = if i18n.is_zh() {
                            format!("{mins} 分钟")
                        } else {
                            format!("{mins}m")
                        };
                        if pill_chip(ui, &lbl, app.pomodoro.focus_minutes == mins, p).clicked() {
                            app.pomodoro.focus_minutes = mins;
                            if !app.pomodoro.running && !app.pomodoro.is_break {
                                app.pomodoro.remaining_secs = mins * 60;
                            }
                        }
                    }
                });

                ui.add_space(6.0);

                // Search + list filter pills
                egui::Frame::NONE
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                            paint_icon(ui.painter(), sr, Icon::Search, p.muted);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.pomodoro_picker_query)
                                    .frame(false)
                                    .font(egui::FontId::proportional(12.5))
                                    .desired_width(f32::INFINITY)
                                    .hint_text(soft_hint(
                                        i18n.pick(
                                            "筛选待办任务，点击任意一项立即开始专注...",
                                            "Filter tasks, click any item to start focusing...",
                                        ),
                                        12.0,
                                        p,
                                    )),
                            );
                        });
                    });

                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    let all_sel = app.pomodoro_picker_list_filter.is_none();
                    if pill_chip(ui, i18n.pick("全部清单", "All Lists"), all_sel, p).clicked() {
                        app.pomodoro_picker_list_filter = None;
                    }
                    let lists = app.cache.task_lists.clone();
                    for (idx, list) in lists.iter().enumerate() {
                        let sel = app.pomodoro_picker_list_filter.as_deref()
                            == Some(list.id.as_str());
                        let dot_col = list_dot_color(idx, p);
                        if pill_chip_colored(ui, &list.title, sel, Some(dot_col), p).clicked() {
                            app.pomodoro_picker_list_filter = Some(list.id.clone());
                        }
                    }
                });

                ui.add_space(6.0);

                // Selectable active task list
                let q = app.pomodoro_picker_query.trim().to_lowercase();
                let list_filter = app.pomodoro_picker_list_filter.clone();
                let candidates: Vec<TaskItem> = app
                    .cache
                    .sorted_tasks(|t| {
                        t.is_active()
                            && list_filter.as_deref().is_none_or(|lid| t.list_id == lid)
                            && (q.is_empty() || t.title.to_lowercase().contains(&q))
                    })
                    .into_iter()
                    .cloned()
                    .collect();

                let task_list_max_h = if app.cache.pomodoro_history.is_empty() {
                    200.0
                } else {
                    150.0
                };
                egui::ScrollArea::vertical()
                    .id_salt("pomodoro_pick_task_scroll")
                    .max_height(task_list_max_h)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 5.0;
                        if candidates.is_empty() {
                            ui.label(
                                RichText::new(i18n.pick(
                                    "当前筛选下暂无待办，可在下方直接开始自由专注",
                                    "No active tasks match — start a free focus session below.",
                                ))
                                .size(12.0)
                                .color(p.muted),
                            );
                        }
                        for task in &candidates {
                            let list_info = app
                                .cache
                                .task_lists
                                .iter()
                                .enumerate()
                                .find(|(_, l)| l.id == task.list_id)
                                .map(|(li, l)| (l.title.clone(), list_dot_color(li, p)));
                            let frame_resp = egui::Frame::NONE
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (pr, _) =
                                            ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                        paint_icon(ui.painter(), pr, Icon::Play, p.accent);
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 2.0;
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&task.title)
                                                        .size(12.5)
                                                        .color(p.text),
                                                )
                                                .wrap(),
                                            );
                                            ui.horizontal(|ui| {
                                                if let Some((ref lname, lcol)) = list_info {
                                                    soft_badge(ui, None, lname, lcol);
                                                }
                                                if let Some(d) = task.due_date {
                                                    soft_badge(
                                                        ui,
                                                        Some(Icon::Calendar),
                                                        &d.format("%m-%d").to_string(),
                                                        if task.is_overdue(today) {
                                                            p.danger
                                                        } else {
                                                            p.muted
                                                        },
                                                    );
                                                }
                                            });
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if accent_button(
                                                    ui,
                                                    Some(Icon::Play),
                                                    i18n.pick("专注", "Focus"),
                                                    p,
                                                )
                                                .clicked()
                                                {
                                                    app.pomodoro.focus_on_task_with_id(
                                                        Some(task.id.clone()),
                                                        task.title.clone(),
                                                    );
                                                    app.sync_tray_tooltip();
                                                    close_now = true;
                                                }
                                            },
                                        );
                                    });
                                });
                            let _ = frame_resp;
                        }
                    });

                ui.add_space(6.0);
                // Free focus custom input
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pomodoro_custom_title)
                            .font(egui::FontId::proportional(12.5))
                            .desired_width((ui.available_width() - 120.0).max(160.0))
                            .hint_text(soft_hint(
                                i18n.pick(
                                    "或输入自定义专注主题（可选）...",
                                    "Or custom focus topic (optional)...",
                                ),
                                12.0,
                                p,
                            )),
                    );
                    if surface_button(
                        ui,
                        Some(Icon::Play),
                        i18n.pick("自由专注", "Free Focus"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        let title = if app.pomodoro_custom_title.trim().is_empty() {
                            i18n.pick("自由专注", "Free Focus").to_string()
                        } else {
                            app.pomodoro_custom_title.trim().to_string()
                        };
                        app.pomodoro.focus_on_task_with_id(None, title);
                        app.sync_tray_tooltip();
                        close_now = true;
                    }
                });

                // Recent focus completion log
                if !app.cache.pomodoro_history.is_empty() {
                    ui.add_space(8.0);
                    paint_hairline(ui, p.hairline);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            i18n.pick("最近专注与完成记录", "Recent Focus Log"),
                            app.cache.pomodoro_history.len()
                        ))
                        .size(12.5)
                        .strong()
                        .color(p.muted),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("pomodoro_history_scroll")
                        .max_height(86.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 3.0;
                            for rec in app.cache.pomodoro_history.iter().take(12) {
                                let ts = rec.finished_at.with_timezone(&Local).format("%m-%d %H:%M");
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(ts.to_string()).size(11.5).color(p.muted),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&rec.task_title)
                                                .size(12.5)
                                                .color(p.text_secondary),
                                        )
                                        .truncate(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if rec.completed_task {
                                                soft_badge(
                                                    ui,
                                                    Some(Icon::Check),
                                                    i18n.pick("已完成", "Done"),
                                                    p.success,
                                                );
                                            }
                                            soft_badge(
                                                ui,
                                                None,
                                                &format!("{}m", rec.duration_minutes),
                                                p.accent,
                                            );
                                        },
                                    );
                                });
                            }
                        });
                }
            }
            PomodoroModalMode::CompleteSession => {
                egui::Frame::NONE
                    .fill(Palette::with_alpha(p.success, 0.12))
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.success, 0.45)))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (cr, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            paint_icon(ui.painter(), cr, Icon::Check, p.success);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(
                                    RichText::new(if i18n.is_zh() {
                                        format!(
                                            "本次专注已完成（{} 分钟）",
                                            app.pomodoro_last_duration_mins
                                        )
                                    } else {
                                        format!(
                                            "Focus Session Complete ({} min)",
                                            app.pomodoro_last_duration_mins
                                        )
                                    })
                                    .size(14.0)
                                    .strong()
                                    .color(p.text),
                                );
                                ui.label(
                                    RichText::new(i18n.pick(
                                        "选择刚才专注或完成的清单任务并记录到专注历史中",
                                        "Confirm or pick the task you worked on to log in your focus history",
                                    ))
                                    .size(12.5)
                                    .color(p.muted),
                                );
                            });
                        });
                    });

                ui.add_space(10.0);
                ui.label(
                    RichText::new(i18n.pick("关联清单任务（可切换）：", "Associated Task:"))
                        .size(12.0)
                        .color(p.muted),
                );
                ui.add_space(4.0);

                let active_tasks: Vec<TaskItem> = app
                    .cache
                    .sorted_tasks(|t| t.is_active())
                    .into_iter()
                    .cloned()
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("pomodoro_complete_pick_scroll")
                    .max_height(170.0)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.0;
                        let draw_pick_row = |ui: &mut egui::Ui, label: &str, selected: bool| -> bool {
                            let (r, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 28.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let bg = if selected {
                                p.accent_soft
                            } else if resp.hovered() {
                                p.card_hover
                            } else {
                                p.card_bg
                            };
                            let border = if selected {
                                Palette::with_alpha(p.accent, 0.72)
                            } else {
                                p.hairline
                            };
                            ui.painter().rect(
                                r,
                                CornerRadius::same(8),
                                bg,
                                Stroke::new(1.0_f32, border),
                                StrokeKind::Inside,
                            );
                            ui.painter().text(
                                Pos2::new(r.left() + 10.0, r.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::proportional(12.0),
                                if selected { p.accent } else { p.text },
                            );
                            resp.clicked()
                        };

                        let free_sel = app.pomodoro_complete_task_id.is_none();
                        if draw_pick_row(
                            ui,
                            i18n.pick("仅记录自由专注（不关联待办）", "Free focus (no linked task)"),
                            free_sel,
                        ) {
                            app.pomodoro_complete_task_id = None;
                            app.pomodoro_mark_task_done = false;
                        }
                        for task in &active_tasks {
                            let is_sel = app.pomodoro_complete_task_id.as_deref()
                                == Some(task.id.as_str());
                            let list_name = app
                                .cache
                                .task_lists
                                .iter()
                                .find(|l| l.id == task.list_id)
                                .map(|l| l.title.as_str())
                                .unwrap_or("");
                            let label = if list_name.is_empty() {
                                task.title.clone()
                            } else {
                                format!("{}  [{}]", task.title, list_name)
                            };
                            if draw_pick_row(ui, &label, is_sel) {
                                app.pomodoro_complete_task_id = Some(task.id.clone());
                                app.pomodoro_mark_task_done = true;
                            }
                        }
                    });

                ui.add_space(8.0);
                ui.add_enabled_ui(app.pomodoro_complete_task_id.is_some(), |ui| {
                    let _ = toggle_switch_row(
                        ui,
                        &mut app.pomodoro_mark_task_done,
                        i18n.pick(
                            "同时将所选待办标记为「已完成」（并同步到 Google Tasks）",
                            "Also mark the selected task as Completed (syncs to Google Tasks)",
                        ),
                        p,
                    );
                });

                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if accent_button(
                        ui,
                        Some(Icon::Check),
                        i18n.pick("保存记录", "Save Record"),
                        p,
                    )
                    .clicked()
                    {
                        let tid = app.pomodoro_complete_task_id.clone();
                        let fallback = app
                            .pomodoro
                            .task_title
                            .clone()
                            .unwrap_or_default();
                        let mins = app.pomodoro_last_duration_mins;
                        let done = app.pomodoro_mark_task_done && tid.is_some();
                        app.record_pomodoro_session(tid, fallback, mins, done);
                        close_now = true;
                    }
                    if surface_button(
                        ui,
                        Some(Icon::Play),
                        i18n.pick("保存并开始 5 分钟休息", "Save & Start 5m Break"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        let tid = app.pomodoro_complete_task_id.clone();
                        let fallback = app
                            .pomodoro
                            .task_title
                            .clone()
                            .unwrap_or_default();
                        let mins = app.pomodoro_last_duration_mins;
                        let done = app.pomodoro_mark_task_done && tid.is_some();
                        app.record_pomodoro_session(tid, fallback, mins, done);
                        app.pomodoro.is_break = true;
                        app.pomodoro.remaining_secs = app.pomodoro.break_minutes * 60;
                        app.pomodoro.running = true;
                        app.sync_tray_tooltip();
                        close_now = true;
                    }
                });
            }
            PomodoroModalMode::Closed => {}
                    }
                });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if !open || close_now {
        app.pomodoro_modal = PomodoroModalMode::Closed;
    }
}

