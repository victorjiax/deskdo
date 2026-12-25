use crate::config::ThemePreset;
use crate::model::{TaskPriority, TaskQuadrant};
use crate::nlp::parse_quick_add;
use crate::platform::QUADRANT_WIDGET_WINDOW_TITLE;
use crate::theme::Palette;
use crate::ui::components::{circular_checkbox, icon_button};
use crate::ui::icon::app_icon_data;
use crate::ui::icons::Icon;
use crate::ui::DeskDoApp;
use chrono::{Local, Utc};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId,
};

pub fn quadrant_color(q: TaskQuadrant, p: Palette) -> Color32 {
    match q {
        TaskQuadrant::Q1UrgentImportant => p.danger,
        TaskQuadrant::Q2NotUrgentImportant => p.accent,
        TaskQuadrant::Q3UrgentNotImportant => p.warning,
        TaskQuadrant::Q4Neither => p.muted,
    }
}

/// Independent DeskCal-style Four-Quadrant (Eisenhower Matrix) desktop widget viewport.
/// Supports direct inline task creation in Q1–Q4, 3-second undo completion, quadrant
/// moving via right-click, and automatic Google Tasks `[Q1]`–`[Q4]` cloud sync!
pub fn render_quadrant_widget_viewport(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let widget_id = ViewportId::from_hash_of("deskdo_quadrant_widget");
    let builder = ViewportBuilder::default()
        .with_title(QUADRANT_WIDGET_WINDOW_TITLE)
        .with_icon(app_icon_data())
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_resizable(!app.config.quadrant_widget.locked)
        .with_position(app.config.quadrant_widget.pos)
        .with_inner_size(app.config.quadrant_widget.size)
        .with_min_inner_size([320.0, 320.0]);

    ctx.show_viewport_immediate(widget_id, builder, |wctx, _class| {
        p.apply_to_ctx(wctx);
        let i18n = app.i18n();
        let today = Local::now().date_naive();
        let opacity = app.config.quadrant_widget.opacity.clamp(0.45, 1.0);
        let scale = app.config.quadrant_widget.font_scale.clamp(0.85, 1.35);

        if let Some(outer) = wctx.input(|i| i.viewport().outer_rect) {
            let new_pos = [outer.min.x, outer.min.y];
            if (new_pos[0] - app.config.quadrant_widget.pos[0]).abs() > 2.0
                || (new_pos[1] - app.config.quadrant_widget.pos[1]).abs() > 2.0
            {
                app.config.quadrant_widget.pos = new_pos;
                app.save_config();
            }
        }
        if let Some(inner) = wctx.input(|i| i.viewport().inner_rect) {
            let new_size = [inner.width(), inner.height()];
            if (new_size[0] - app.config.quadrant_widget.size[0]).abs() > 2.0
                || (new_size[1] - app.config.quadrant_widget.size[1]).abs() > 2.0
            {
                app.config.quadrant_widget.size = new_size;
                app.save_config();
            }
        }

        let panel_fill = Palette::with_alpha(p.bg, opacity);
        let card_fill = Palette::with_alpha(p.card_bg, (opacity * 0.90).min(0.98));
        let hover_fill = Palette::with_alpha(p.card_hover, 0.78);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT).inner_margin(Margin::same(4)))
            .show(wctx, |ui| {
                let outer_resp = egui::Frame::NONE
                    .fill(panel_fill)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::same(13))
                    .show(ui, |ui| {
                        // ── Top Bar ──
                        if !app.config.quadrant_widget.hide_top_bar {
                            let header_resp = ui
                                .horizontal(|ui| {
                                    ui.label(
                                        RichText::new(i18n.pick("四象限待办", "Eisenhower Matrix"))
                                            .size(15.0 * scale)
                                            .strong()
                                            .color(p.text),
                                    );
                                    let active_total =
                                        app.cache.tasks.iter().filter(|t| t.is_active()).count();
                                    ui.label(
                                        RichText::new(format!("· {active_total}"))
                                            .size(11.5 * scale)
                                            .color(p.muted),
                                    );

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 2.0;
                                            if icon_button(
                                                ui,
                                                Icon::Settings,
                                                23.0,
                                                p.muted,
                                                hover_fill,
                                                i18n.settings(),
                                            )
                                            .clicked()
                                            {
                                                app.show_settings = true;
                                                app.main_visible = true;
                                                ctx.send_viewport_cmd(ViewportCommand::Visible(
                                                    true,
                                                ));
                                                ctx.send_viewport_cmd(ViewportCommand::Focus);
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::Sync,
                                                23.0,
                                                p.muted,
                                                hover_fill,
                                                i18n.sync_now(),
                                            )
                                            .clicked()
                                            {
                                                app.trigger_sync();
                                            }
                                            let lock_ic = if app.config.quadrant_widget.locked {
                                                Icon::Lock
                                            } else {
                                                Icon::Unlock
                                            };
                                            let lock_col = if app.config.quadrant_widget.locked {
                                                p.accent
                                            } else {
                                                p.muted
                                            };
                                            if icon_button(
                                                ui,
                                                lock_ic,
                                                23.0,
                                                lock_col,
                                                hover_fill,
                                                i18n.pick("锁定/解锁位置", "Lock/Unlock"),
                                            )
                                            .clicked()
                                            {
                                                app.config.quadrant_widget.locked =
                                                    !app.config.quadrant_widget.locked;
                                                app.quadrant_widget_style_applied = false;
                                                app.save_config();
                                            }
                                        },
                                    );
                                })
                                .response;

                            if !app.config.quadrant_widget.locked {
                                let drag_sense = ui.interact(
                                    header_resp.rect,
                                    ui.id().with("qwidget_drag_bar"),
                                    Sense::drag(),
                                );
                                if drag_sense.drag_started() {
                                    wctx.send_viewport_cmd(ViewportCommand::StartDrag);
                                }
                            }
                            ui.add_space(6.0);
                        }

                        // Optional 3-second undo bar
                        if let Some(undo) = app.pending_undo.clone() {
                            let secs = (undo.expires_at - Utc::now()).num_seconds().max(0);
                            egui::Frame::NONE
                                .fill(p.accent_soft)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(9, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "{}「{}」({}s)",
                                                i18n.pick("已完成", "Done"),
                                                undo.task_title,
                                                secs
                                            ))
                                            .size(11.0 * scale)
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
                            ui.add_space(6.0);
                        }

                        // ── 2×2 Eisenhower Matrix Grid ──
                        let footer_h = 52.0;
                        let grid_h = (ui.available_height() - footer_h - 10.0).max(170.0);
                        let row_h = ((grid_h - 8.0) * 0.5).max(82.0);
                        let rows = [
                            [
                                TaskQuadrant::Q1UrgentImportant,
                                TaskQuadrant::Q2NotUrgentImportant,
                            ],
                            [
                                TaskQuadrant::Q3UrgentNotImportant,
                                TaskQuadrant::Q4Neither,
                            ],
                        ];

                        for (ri, pair) in rows.iter().enumerate() {
                            ui.columns(2, |cols| {
                                for (ci, &q) in pair.iter().enumerate() {
                                    let q_col = quadrant_color(q, p);
                                    let tasks: Vec<_> = app
                                        .cache
                                        .sorted_tasks(|t| t.is_active() && t.quadrant == q)
                                        .into_iter()
                                        .cloned()
                                        .collect();

                                    egui::Frame::NONE
                                        .fill(card_fill)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if app.quadrant_widget_target == q {
                                                Palette::with_alpha(q_col, 0.75)
                                            } else {
                                                p.hairline
                                            },
                                        ))
                                        .corner_radius(CornerRadius::same(11))
                                        .inner_margin(Margin::same(8))
                                        .show(&mut cols[ci], |ui| {
                                            ui.set_min_height(row_h - 16.0);
                                            ui.set_max_height(row_h - 16.0);
                                            ui.set_width(ui.available_width());

                                            // Quadrant header
                                            ui.horizontal(|ui| {
                                                let (dot, _) = ui.allocate_exact_size(
                                                    Vec2::splat(8.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(dot.center(), 3.5, q_col);
                                                let title = match q {
                                                    TaskQuadrant::Q1UrgentImportant => {
                                                        i18n.pick("重要紧急", "Do First")
                                                    }
                                                    TaskQuadrant::Q2NotUrgentImportant => {
                                                        i18n.pick("重要不紧急", "Schedule")
                                                    }
                                                    TaskQuadrant::Q3UrgentNotImportant => {
                                                        i18n.pick("紧急不重要", "Delegate")
                                                    }
                                                    TaskQuadrant::Q4Neither => {
                                                        i18n.pick("不重要不紧急", "Later")
                                                    }
                                                };
                                                if ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(title)
                                                                .size(11.5 * scale)
                                                                .strong()
                                                                .color(q_col),
                                                        )
                                                        .sense(Sense::click()),
                                                    )
                                                    .clicked()
                                                {
                                                    app.quadrant_widget_target = q;
                                                }
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(tasks.len().to_string())
                                                                .size(10.5 * scale)
                                                                .color(p.muted),
                                                        );
                                                    },
                                                );
                                            });
                                            ui.add_space(4.0);

                                            egui::ScrollArea::vertical()
                                                .id_salt(("qwidget_cell", ri, ci))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    if tasks.is_empty() {
                                                        ui.label(
                                                            RichText::new(i18n.pick("空", "Empty"))
                                                                .size(10.5 * scale)
                                                                .color(Palette::with_alpha(
                                                                    p.muted, 0.55,
                                                                )),
                                                        );
                                                    } else {
                                                        ui.spacing_mut().item_spacing.y = 4.0;
                                                        for t in tasks {
                                                            let row_resp = ui
                                                                .horizontal_top(|ui| {
                                                                    if circular_checkbox(
                                                                        ui,
                                                                        false,
                                                                        q_col,
                                                                        p.accent,
                                                                        15.5 * scale,
                                                                    ) {
                                                                        app.toggle_task_complete(
                                                                            &t.id, 3,
                                                                        );
                                                                    }
                                                                    let mut rt = RichText::new(
                                                                        &t.title,
                                                                    )
                                                                    .size(11.5 * scale)
                                                                    .color(p.text);
                                                                    if t.is_overdue(today) {
                                                                        rt = rt.color(p.danger);
                                                                    }
                                                                    ui.add(
                                                                        egui::Label::new(rt).wrap(),
                                                                    )
                                                                })
                                                                .inner;

                                                            // Right-click a task to move across Q1–Q4 (syncs to Google Tasks!)
                                                            row_resp.context_menu(|ui| {
                                                                ui.label(
                                                                    RichText::new(i18n.pick(
                                                                        "移动到象限（同步 Google Tasks）",
                                                                        "Move to Quadrant (Syncs to Google)",
                                                                    ))
                                                                    .size(11.0)
                                                                    .color(p.muted),
                                                                );
                                                                for target_q in
                                                                    TaskQuadrant::ALL.iter().copied()
                                                                {
                                                                    if ui
                                                                        .selectable_label(
                                                                            t.quadrant == target_q,
                                                                            i18n.quadrant_title(
                                                                                target_q,
                                                                            ),
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        app.cache
                                                                            .set_task_quadrant(
                                                                                &t.id,
                                                                                target_q,
                                                                                true,
                                                                            );
                                                                        app.save_cache();
                                                                        app.trigger_sync();
                                                                        ui.close_menu();
                                                                    }
                                                                }
                                                            });
                                                        }
                                                    }
                                                });
                                        });
                                }
                            });
                            if ri == 0 {
                                ui.add_space(6.0);
                            }
                        }

                        // ── Bottom Quick-Add Bar (Q1–Q4 selector + Enter to add & sync Google Tasks) ──
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(card_fill)
                            .stroke(Stroke::new(1.0_f32, p.hairline))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for q in TaskQuadrant::ALL.iter().copied() {
                                        let active = app.quadrant_widget_target == q;
                                        let col = quadrant_color(q, p);
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(q.code())
                                                        .size(10.5)
                                                        .strong()
                                                        .color(if active {
                                                            Color32::WHITE
                                                        } else {
                                                            col
                                                        }),
                                                )
                                                .fill(if active {
                                                    col
                                                } else {
                                                    Palette::with_alpha(col, 0.14)
                                                })
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(6)),
                                            )
                                            .clicked()
                                        {
                                            app.quadrant_widget_target = q;
                                        }
                                    }

                                    let resp = ui.add(
                                        egui::TextEdit::singleline(&mut app.quadrant_widget_input)
                                            .frame(false)
                                            .desired_width((ui.available_width() - 26.0).max(80.0))
                                            .hint_text(i18n.pick(
                                                "输入待办，回车同步至 Google...",
                                                "Add task, Enter to sync...",
                                            )),
                                    );
                                    let enter = (resp.lost_focus() || resp.has_focus())
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let add = icon_button(
                                        ui,
                                        Icon::Plus,
                                        20.0,
                                        p.accent,
                                        p.accent_soft,
                                        i18n.pick("添加到所选象限", "Add to quadrant"),
                                    )
                                    .clicked();
                                    if (enter || add) && !app.quadrant_widget_input.trim().is_empty()
                                    {
                                        let raw = app.quadrant_widget_input.trim().to_string();
                                        app.quadrant_widget_input.clear();
                                        let parsed = parse_quick_add(&raw, today);
                                        let target_q =
                                            parsed.quadrant.unwrap_or(app.quadrant_widget_target);
                                        let prio = parsed.priority.unwrap_or(match target_q {
                                            TaskQuadrant::Q1UrgentImportant => TaskPriority::High,
                                            TaskQuadrant::Q2NotUrgentImportant
                                            | TaskQuadrant::Q3UrgentNotImportant => {
                                                TaskPriority::Medium
                                            }
                                            TaskQuadrant::Q4Neither => TaskPriority::Low,
                                        });
                                        let list_id = app.cache.ensure_default_list();
                                        app.cache.add_task_in_quadrant(
                                            list_id,
                                            parsed.clean_title,
                                            None,
                                            parsed.due_date.or(Some(today)),
                                            parsed.time,
                                            prio,
                                            target_q,
                                            None,
                                            true,
                                        );
                                        app.save_cache();
                                        app.trigger_sync();
                                    }
                                });
                            });
                    })
                    .response;

                outer_resp.context_menu(|ui| {
                    if ui
                        .button(i18n.pick("打开 DeskDo 主窗口", "Open DeskDo Main Window"))
                        .clicked()
                    {
                        app.main_visible = true;
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Focus);
                        ui.close_menu();
                    }
                    let lock_lbl = if app.config.quadrant_widget.locked {
                        i18n.pick("解锁位置与大小", "Unlock Position & Size")
                    } else {
                        i18n.pick("锁定位置与大小", "Lock Position & Size")
                    };
                    if ui.button(lock_lbl).clicked() {
                        app.config.quadrant_widget.locked = !app.config.quadrant_widget.locked;
                        app.quadrant_widget_style_applied = false;
                        app.save_config();
                        ui.close_menu();
                    }
                    let bar_lbl = if app.config.quadrant_widget.hide_top_bar {
                        i18n.pick("显示顶栏", "Show Top Bar")
                    } else {
                        i18n.pick("隐藏顶栏", "Hide Top Bar")
                    };
                    if ui.button(bar_lbl).clicked() {
                        app.config.quadrant_widget.hide_top_bar =
                            !app.config.quadrant_widget.hide_top_bar;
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
                        app.trigger_sync();
                        ui.close_menu();
                    }
                });
            });
    });
}
