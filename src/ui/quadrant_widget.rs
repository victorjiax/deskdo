use crate::config::{ThemePreset, QUADRANT_WIDGET_MIN_SIZE};
use crate::model::TaskQuadrant;
use crate::platform::{QUADRANT_WIDGET_WINDOW_TITLE, WIDGET_WINDOW_TITLE};
use crate::theme::Palette;
use crate::ui::components::{
    circular_checkbox, discrete_font_size, drive_widget_drag, handle_borderless_window_resize,
    icon_button, paint_widget_snap_edge_highlights, pill_chip, render_widget_resize_move_hud,
};
use crate::ui::icon::app_icon_data;
use crate::ui::icons::Icon;
use crate::ui::DeskDoApp;
use chrono::{Duration, Local, Utc};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Order, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2, ViewportBuilder, ViewportId,
};

pub fn quadrant_color(q: TaskQuadrant, p: Palette) -> Color32 {
    match q {
        TaskQuadrant::Q1UrgentImportant => p.danger,
        TaskQuadrant::Q2NotUrgentImportant => p.accent,
        TaskQuadrant::Q3UrgentNotImportant => p.warning,
        TaskQuadrant::Q4Neither => p.muted,
    }
}

/// Flicker-free Four-Quadrant (Eisenhower Matrix) desktop widget viewport.
/// - Immutable `quadrant_boot_pos`/`quadrant_boot_size` prevents any DPI flicker loop.
/// - Each quadrant header has a `+` button to immediately target that quadrant and focus input.
/// - Clear Q1/Q2/Q3/Q4 selector pills + explicit "添加" button + Enter key submission,
///   automatically synced to Google Tasks via `[Q1]`–`[Q4]` metadata tags!
pub fn render_quadrant_widget_viewport(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let widget_id = ViewportId::from_hash_of("deskdo_quadrant_widget");
    let use_wgl_transparent = !cfg!(windows);
    let builder = ViewportBuilder::default()
        .with_title(QUADRANT_WIDGET_WINDOW_TITLE)
        .with_icon(app_icon_data())
        .with_decorations(false)
        .with_transparent(use_wgl_transparent)
        .with_taskbar(false)
        .with_resizable(!app.config.quadrant_widget.locked)
        .with_position(app.quadrant_boot_pos)
        .with_inner_size(app.quadrant_boot_size)
        .with_min_inner_size(QUADRANT_WIDGET_MIN_SIZE);

    ctx.show_viewport_immediate(widget_id, builder, |wctx, _class| {
        let theme_key = (app.config.theme, app.config.accent, p.is_dark);
        if app.applied_quadrant_theme != Some(theme_key) {
            p.apply_to_ctx(wctx);
            app.applied_quadrant_theme = Some(theme_key);
        }

        let i18n = app.i18n();
        let today = Local::now().date_naive();
        let opacity = app
            .config
            .quadrant_widget
            .opacity
            .clamp(crate::config::WIDGET_OPACITY_MIN, 1.0);
        let scale = app.config.quadrant_widget.font_scale.clamp(0.85, 1.35);

        let mut live_size = app.config.quadrant_widget.size;
        // Save position/size ONLY for next launch (never feed back into ViewportBuilder!)
        if let Some(outer) = wctx.input(|i| i.viewport().outer_rect) {
            let new_pos = [outer.min.x, outer.min.y];
            let valid_pos = new_pos[0].is_finite()
                && new_pos[1].is_finite()
                && new_pos[0] > -10_000.0
                && new_pos[1] > -10_000.0
                && new_pos[0] < 16_000.0
                && new_pos[1] < 16_000.0;
            if valid_pos
                && ((new_pos[0] - app.config.quadrant_widget.pos[0]).abs() > 6.0
                    || (new_pos[1] - app.config.quadrant_widget.pos[1]).abs() > 6.0)
            {
                app.config.quadrant_widget.pos = new_pos;
                app.widget_config_dirty_since = Some(std::time::Instant::now());
            }
        }
        if let Some(inner) = wctx.input(|i| i.viewport().inner_rect) {
            let new_size = [inner.width(), inner.height()];
            live_size = new_size;
            let sz_i = [new_size[0].round() as i32, new_size[1].round() as i32];
            if sz_i != app.quadrant_last_size {
                let delta = (sz_i[0] - app.quadrant_last_size[0]).abs()
                    + (sz_i[1] - app.quadrant_last_size[1]).abs();
                app.quadrant_last_size = sz_i;
                let _ = crate::platform::apply_window_round_region(
                    QUADRANT_WIDGET_WINDOW_TITLE,
                    20.0,
                );
                if delta >= 3 && app.frame_count > 6 {
                    app.quadrant_hud_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(2400));
                }
            }
            if new_size[0] >= QUADRANT_WIDGET_MIN_SIZE[0] - 1.0
                && new_size[1] >= QUADRANT_WIDGET_MIN_SIZE[1] - 1.0
                && ((new_size[0] - app.config.quadrant_widget.size[0]).abs() > 6.0
                    || (new_size[1] - app.config.quadrant_widget.size[1]).abs() > 6.0)
            {
                app.config.quadrant_widget.size = [
                    new_size[0].max(QUADRANT_WIDGET_MIN_SIZE[0]),
                    new_size[1].max(QUADRANT_WIDGET_MIN_SIZE[1]),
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
            Palette::with_alpha(p.card_bg, (opacity * 0.90).min(0.98))
        };
        let hover_fill = Palette::with_alpha(p.card_hover, 0.78);
        let outer_margin = if cfg!(windows) {
            Margin::ZERO
        } else {
            Margin::same(4)
        };
        let outer_radius = CornerRadius::same(20);
        let pointer_in_widget = wctx.input(|i| i.pointer.has_pointer());
        let show_top_bar = !app.config.quadrant_widget.hide_top_bar
            && (!app.config.quadrant_widget.hover_reveal_top_bar || pointer_in_widget);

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
                // always lets buttons, Q1–Q4 pills, checkboxes, and TextEdit win on top,
                // while dragging ANY non-interactive area moves the widget smoothly!
                let bg_sense = if app.config.quadrant_widget.locked {
                    Sense::click()
                } else {
                    Sense::click_and_drag()
                };
                let bg_resp = ui.interact(
                    ui.max_rect(),
                    ui.id().with("qwidget_bg_ctx_menu"),
                    bg_sense,
                );
                let mut drag_trigger = !app.config.quadrant_widget.locked
                    && bg_resp.dragged_by(egui::PointerButton::Primary);
                bg_resp.context_menu(|ui| {
                    if ui
                        .button(i18n.pick("打开 DeskDo 主窗口", "Open DeskDo Main Window"))
                        .clicked()
                    {
                        app.show_and_focus_main(ctx);
                        ui.close();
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
                        ui.close();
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
                        ui.close();
                    }
                    let hover_lbl = if app.config.quadrant_widget.hover_reveal_top_bar {
                        i18n.pick("关闭悬停显隐顶栏", "Disable Hover-Reveal Top Bar")
                    } else {
                        i18n.pick("开启悬停显隐顶栏", "Enable Hover-Reveal Top Bar")
                    };
                    if ui.button(hover_lbl).clicked() {
                        app.config.quadrant_widget.hover_reveal_top_bar =
                            !app.config.quadrant_widget.hover_reveal_top_bar;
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

                egui::Frame::NONE
                    .fill(panel_fill)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(outer_radius)
                    .inner_margin(Margin::same(13))
                    .show(ui, |ui| {
                        // ── Top Bar ──
                        if show_top_bar {
                            ui.horizontal(|ui| {
                                let title_sense = if app.config.quadrant_widget.locked {
                                    Sense::hover()
                                } else {
                                    Sense::drag()
                                };
                                let title_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(
                                            i18n.pick("四象限待办", "Eisenhower Matrix"),
                                        )
                                        .size(discrete_font_size(15.0 * scale))
                                        .strong()
                                        .color(p.text),
                                    )
                                    .sense(title_sense),
                                );
                                if !app.config.quadrant_widget.locked {
                                    if title_resp.hovered() {
                                        wctx.set_cursor_icon(egui::CursorIcon::Grab);
                                    }
                                    if title_resp.dragged_by(egui::PointerButton::Primary) {
                                        drag_trigger = true;
                                    }
                                }
                                let active_total =
                                    app.cache.tasks.iter().filter(|t| t.is_active()).count();
                                ui.label(
                                    RichText::new(format!("· {active_total}"))
                                        .size(discrete_font_size(11.5 * scale))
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
                                            app.show_and_focus_main(ctx);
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
                                            i18n.pick("锁定/解锁位置与大小", "Lock/Unlock"),
                                        )
                                        .clicked()
                                        {
                                            app.config.quadrant_widget.locked =
                                                !app.config.quadrant_widget.locked;
                                            app.quadrant_widget_style_applied = false;
                                            app.save_config();
                                        }
                                        if icon_button(
                                            ui,
                                            Icon::Plus,
                                            23.0,
                                            p.accent,
                                            p.accent_soft,
                                            i18n.pick("添加待办到四象限", "Add task to matrix"),
                                        )
                                        .clicked()
                                        {
                                            app.quadrant_widget_add_open = true;
                                            app.quadrant_widget_focus_input = true;
                                            wctx.request_repaint();
                                        }
                                        // Disjoint empty spacer drag area (never overlaps any button!)
                                        if !app.config.quadrant_widget.locked {
                                            let rem_w = ui.available_width().max(0.0);
                                            if rem_w > 8.0 {
                                                let (_, drag_resp) = ui.allocate_exact_size(
                                                    Vec2::new(rem_w, 23.0),
                                                    Sense::drag(),
                                                );
                                                if drag_resp.hovered() {
                                                    wctx.set_cursor_icon(egui::CursorIcon::Grab);
                                                }
                                                if drag_resp.dragged_by(egui::PointerButton::Primary)
                                                {
                                                    drag_trigger = true;
                                                }
                                            }
                                        }
                                    },
                                );
                            });
                            ui.add_space(6.0);
                        }

                        // Optional undo bar (for task completion OR deletion)
                        if let Some(undo) = app.pending_undo.clone() {
                            let secs = (undo.expires_at - Utc::now()).num_seconds().max(0);
                            let verb = match undo.kind {
                                crate::model::UndoKind::StatusChange { .. } => {
                                    i18n.pick("已完成", "Done")
                                }
                                crate::model::UndoKind::TaskDeleted => i18n.pick("已删除", "Deleted"),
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
                                            RichText::new(format!(
                                                "{verb}「{}」({secs}s)",
                                                undo.task_title
                                            ))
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
                            ui.add_space(6.0);
                        }

                        // ── Full-Height 2×2 Eisenhower Matrix Grid (with live cross-quadrant drag & drop!) ──
                        let q_ptr = wctx.input(|i| i.pointer.hover_pos());
                        let q_released = !wctx.input(|i| i.pointer.primary_down());
                        let mut dropped_quad: Option<(String, TaskQuadrant)> = None;

                        let sp_y = ui.spacing().item_spacing.y;
                        let grid_h = (ui.available_height() - 2.0).max(180.0);
                        let row_h = ((grid_h - 6.0 - sp_y) * 0.5).max(84.0);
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
                                    let is_target = app.quadrant_widget_add_open
                                        && app.quadrant_widget_target == q;
                                    let tasks: Vec<_> = app
                                        .cache
                                        .sorted_tasks(|t| t.is_active() && t.quadrant == q)
                                        .into_iter()
                                        .cloned()
                                        .collect();
                                    let mut done_today: Vec<_> = app
                                        .cache
                                        .tasks
                                        .iter()
                                        .filter(|t| {
                                            t.quadrant == q && is_task_completed_today(t, today)
                                        })
                                        .cloned()
                                        .collect();
                                    done_today.sort_by(|a, b| {
                                        b.completed_at
                                            .cmp(&a.completed_at)
                                            .then_with(|| a.title.cmp(&b.title))
                                    });

                                    let cell_frame = egui::Frame::NONE
                                        .fill(card_fill)
                                        .stroke(Stroke::new(
                                            if is_target { 1.4_f32 } else { 1.0_f32 },
                                            if is_target { q_col } else { p.hairline },
                                        ))
                                        .corner_radius(CornerRadius::same(12))
                                        .inner_margin(Margin::same(8))
                                        .show(&mut cols[ci], |ui| {
                                            ui.set_min_height(row_h - 16.0);
                                            ui.set_max_height(row_h - 16.0);
                                            ui.set_width(ui.available_width());

                                            // Quadrant header with direct '+' button opening the Add Popup
                                            ui.horizontal(|ui| {
                                                let (dot, _) = ui.allocate_exact_size(
                                                    Vec2::splat(8.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().circle_filled(dot.center(), 3.5, q_col);
                                                let title = match q {
                                                    TaskQuadrant::Q1UrgentImportant => {
                                                        i18n.pick("Q1 重要紧急", "Q1 Do First")
                                                    }
                                                    TaskQuadrant::Q2NotUrgentImportant => {
                                                        i18n.pick("Q2 重要不紧急", "Q2 Schedule")
                                                    }
                                                    TaskQuadrant::Q3UrgentNotImportant => {
                                                        i18n.pick("Q3 紧急不重要", "Q3 Delegate")
                                                    }
                                                    TaskQuadrant::Q4Neither => {
                                                        i18n.pick("Q4 不重要不紧急", "Q4 Later")
                                                    }
                                                };
                                                if ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(title)
                                                                .font(crate::theme::semibold_font(
                                                                    discrete_font_size(12.0 * scale),
                                                                ))
                                                                .color(q_col),
                                                        )
                                                        .sense(Sense::click()),
                                                    )
                                                    .clicked()
                                                {
                                                    app.quadrant_widget_target = q;
                                                    app.quadrant_widget_add_open = true;
                                                    app.quadrant_widget_focus_input = true;
                                                }
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                    |ui| {
                                                        ui.spacing_mut().item_spacing.x = 3.0;
                                                        if icon_button(
                                                            ui,
                                                            Icon::Plus,
                                                            18.0,
                                                            q_col,
                                                            Palette::with_alpha(q_col, 0.16),
                                                            i18n.pick(
                                                                "弹窗添加到此象限",
                                                                "Add task to this quadrant",
                                                            ),
                                                        )
                                                        .clicked()
                                                        {
                                                            app.quadrant_widget_target = q;
                                                            app.quadrant_widget_add_open = true;
                                                            app.quadrant_widget_focus_input = true;
                                                        }
                                                        let count_str = if done_today.is_empty() {
                                                            tasks.len().to_string()
                                                        } else {
                                                            format!("{}/{}", tasks.len(), tasks.len() + done_today.len())
                                                        };
                                                        ui.label(
                                                            RichText::new(count_str)
                                                                .size(discrete_font_size(
                                                                    11.0 * scale,
                                                                ))
                                                                .color(p.muted),
                                                        );
                                                    },
                                                );
                                            });
                                            ui.add_space(4.0);

                                            egui::ScrollArea::vertical()
                                                .id_salt(("qwidget_cell", ri, ci))
                                                .auto_shrink([false, false])
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    if tasks.is_empty() && done_today.is_empty() {
                                                        ui.label(
                                                            RichText::new(i18n.pick("暂无待办", "Empty"))
                                                                .size(discrete_font_size(
                                                                    11.5 * scale,
                                                                ))
                                                                .color(Palette::with_alpha(
                                                                    p.muted, 0.55,
                                                                )),
                                                        );
                                                    } else {
                                                        ui.spacing_mut().item_spacing.y = 4.0;
                                                        if tasks.is_empty() {
                                                            ui.label(
                                                                RichText::new(i18n.pick(
                                                                    "待办已清空",
                                                                    "All caught up",
                                                                ))
                                                                .size(discrete_font_size(
                                                                    11.5 * scale,
                                                                ))
                                                                .color(Palette::with_alpha(
                                                                    p.muted, 0.55,
                                                                )),
                                                            );
                                                        }
                                                        for t in tasks {
                                                            let is_dragging = app
                                                                .quadrant_widget_drag_task_id
                                                                .as_deref()
                                                                == Some(t.id.as_str());
                                                            let row_resp = ui
                                                                .horizontal_top(|ui| {
                                                                    if circular_checkbox(
                                                                        ui,
                                                                        false,
                                                                        q_col,
                                                                        p.accent,
                                                                        16.0 * scale,
                                                                    ) {
                                                                        app.toggle_task_complete(
                                                                            &t.id, 5,
                                                                        );
                                                                    }
                                                                    let mut rt = RichText::new(
                                                                        &t.title,
                                                                    )
                                                                    .size(discrete_font_size(
                                                                        12.5 * scale,
                                                                    ))
                                                                    .color(if is_dragging {
                                                                        q_col
                                                                    } else {
                                                                        p.text
                                                                    });
                                                                    if t.is_overdue(today) {
                                                                        rt = rt.color(p.danger);
                                                                    }
                                                                    let lbl = ui
                                                                        .add(
                                                                            egui::Label::new(rt)
                                                                                .wrap()
                                                                                .sense(
                                                                                    Sense::click_and_drag(),
                                                                                ),
                                                                        )
                                                                        .on_hover_text(i18n.pick(
                                                                            "点击在主窗编辑，拖拽可跨象限移动",
                                                                            "Click to edit in main window; drag to move quadrant",
                                                                        ));
                                                                    if lbl.drag_started_by(
                                                                        egui::PointerButton::Primary,
                                                                    ) {
                                                                        app.quadrant_widget_drag_task_id =
                                                                            Some(t.id.clone());
                                                                    } else if lbl.clicked() {
                                                                        app.open_task_in_main(
                                                                            ctx, &t.id,
                                                                        );
                                                                    }
                                                                    lbl
                                                                })
                                                                .inner;

                                                            row_resp.context_menu(|ui| {
                                                                if ui
                                                                    .button(i18n.pick(
                                                                        "在主窗编辑",
                                                                        "Edit in Main",
                                                                    ))
                                                                    .clicked()
                                                                {
                                                                    app.open_task_in_main(ctx, &t.id);
                                                                    ui.close();
                                                                }
                                                                ui.separator();
                                                                ui.label(
                                                                    RichText::new(i18n.pick(
                                                                        "移动到象限（同步 Google）",
                                                                        "Move Quadrant (Syncs Google)",
                                                                    ))
                                                                    .size(11.5)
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
                                                                                crate::platform::has_saved_tokens(),
                                                                            );
                                                                        app.save_cache();
                                                                        app.trigger_sync();
                                                                        ui.close();
                                                                    }
                                                                }
                                                                ui.separator();
                                                                if ui
                                                                    .button(
                                                                        RichText::new(
                                                                            i18n.pick("删除", "Delete"),
                                                                        )
                                                                        .color(p.danger),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    app.delete_task_with_undo(
                                                                        &t.id, 8,
                                                                    );
                                                                    ui.close();
                                                                }
                                                            });
                                                        }

                                                        // Completed-today tasks kept below a clear divider line
                                                        // so quadrants never look empty and misclicks uncheck in 1 click.
                                                        if !done_today.is_empty() {
                                                            ui.add_space(6.0);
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
                                                                RichText::new(if i18n.is_zh() {
                                                                    format!(
                                                                        "今日已完成 · {}",
                                                                        done_today.len()
                                                                    )
                                                                } else {
                                                                    format!(
                                                                        "Done today · {}",
                                                                        done_today.len()
                                                                    )
                                                                })
                                                                .size(discrete_font_size(10.5 * scale))
                                                                .color(Palette::with_alpha(p.muted, 0.85)),
                                                            );
                                                            for t in done_today {
                                                                ui.horizontal_top(|ui| {
                                                                    if circular_checkbox(
                                                                        ui,
                                                                        true,
                                                                        q_col,
                                                                        q_col,
                                                                        15.5 * scale,
                                                                    ) {
                                                                        app.toggle_task_complete(
                                                                            &t.id, 5,
                                                                        );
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
                                                                            "点击左侧勾选框可还原为未完成；点击标题在主窗查看",
                                                                            "Click checkbox to restore; click title to open in main window",
                                                                        ));
                                                                    if lbl.clicked() {
                                                                        app.open_task_in_main(
                                                                            ctx, &t.id,
                                                                        );
                                                                    }
                                                                });
                                                            }
                                                        }
                                                    }
                                                });
                                        });

                                    // Highlight target quadrant while dragging a task across quadrants
                                    let cell_rect = cell_frame.response.rect;
                                    if let Some(drag_id) = app.quadrant_widget_drag_task_id.as_deref() {
                                        if q_ptr.is_some_and(|pos| cell_rect.contains(pos)) {
                                            cols[ci].painter().rect(
                                                cell_rect.shrink(0.5),
                                                CornerRadius::same(11),
                                                Palette::with_alpha(q_col, 0.12),
                                                Stroke::new(1.8_f32, q_col),
                                                StrokeKind::Inside,
                                            );
                                            if q_released {
                                                dropped_quad = Some((drag_id.to_string(), q));
                                            }
                                        }
                                    }
                                }
                            });
                            if ri == 0 {
                                ui.add_space(6.0);
                            }
                        }

                        // Resolve drop or render floating drag preview ghost pill
                        if let Some((tid, target_q)) = dropped_quad {
                            app.cache.set_task_quadrant(
                                &tid,
                                target_q,
                                crate::platform::has_saved_tokens(),
                            );
                            app.save_cache();
                            app.trigger_sync();
                            ctx.request_repaint();
                            app.quadrant_widget_drag_task_id = None;
                        } else if q_released && app.quadrant_widget_drag_task_id.is_some() {
                            app.quadrant_widget_drag_task_id = None;
                        } else if let (Some(drag_id), Some(pos)) =
                            (app.quadrant_widget_drag_task_id.as_deref(), q_ptr)
                        {
                            if let Some(t) = app.cache.tasks.iter().find(|x| x.id == drag_id) {
                                wctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                let title: String = t.title.chars().take(16).collect();
                                let painter = wctx.layer_painter(egui::LayerId::new(
                                    Order::Tooltip,
                                    egui::Id::new("qwidget_drag_ghost"),
                                ));
                                let galley = painter.layout_no_wrap(
                                    title,
                                    egui::FontId::proportional(11.0),
                                    Color32::WHITE,
                                );
                                let box_r = Rect::from_min_size(
                                    Pos2::new(pos.x + 10.0, pos.y - 12.0),
                                    Vec2::new(galley.size().x + 16.0, 22.0),
                                );
                                painter.rect_filled(box_r, CornerRadius::same(7), p.accent);
                                painter.galley(
                                    Pos2::new(
                                        box_r.left() + 8.0,
                                        box_r.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    Color32::WHITE,
                                );
                            }
                        }
                    });

                // ── Floating Modal Add Popup (hidden by default; opened via any '+' button!) ──
                if app.quadrant_widget_add_open {
                    if wctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                        app.quadrant_widget_add_open = false;
                    }
                    let screen = wctx.screen_rect();
                    // Subtle dark scrim behind popup; clicking scrim dismisses popup
                    egui::Area::new(egui::Id::new("qwidget_add_scrim"))
                        .order(Order::Middle)
                        .fixed_pos(screen.min)
                        .show(wctx, |ui| {
                            let (r, scrim_resp) =
                                ui.allocate_exact_size(screen.size(), Sense::click());
                            ui.painter().rect_filled(
                                r,
                                outer_radius,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                            );
                            if scrim_resp.clicked() {
                                app.quadrant_widget_add_open = false;
                            }
                        });

                    let target_col = quadrant_color(app.quadrant_widget_target, p);
                    let popup_w = (screen.width() - 44.0).clamp(280.0, 380.0);
                    egui::Area::new(egui::Id::new("qwidget_add_popup"))
                        .order(Order::Foreground)
                        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                        .show(wctx, |ui| {
                            egui::Frame::NONE
                                .fill(p.sidebar_bg)
                                .stroke(Stroke::new(
                                    1.2_f32,
                                    Palette::with_alpha(target_col, 0.75),
                                ))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::same(14))
                                .show(ui, |ui| {
                                    ui.set_width(popup_w);
                                    ui.spacing_mut().item_spacing.y = 8.0;

                                    // Popup Header
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(i18n.pick("添加待办到四象限", "Add Quadrant Task"))
                                                .size(14.0)
                                                .strong()
                                                .color(p.text),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if icon_button(
                                                    ui,
                                                    Icon::Close,
                                                    22.0,
                                                    p.muted,
                                                    p.card_hover,
                                                    i18n.pick("关闭 (Esc)", "Close (Esc)"),
                                                )
                                                .clicked()
                                                {
                                                    app.quadrant_widget_add_open = false;
                                                }
                                            },
                                        );
                                    });

                                    // Quadrant Selector Pills
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                        for q in TaskQuadrant::ALL.iter().copied() {
                                            let active = app.quadrant_widget_target == q;
                                            let col = quadrant_color(q, p);
                                            let short = match q {
                                                TaskQuadrant::Q1UrgentImportant => {
                                                    i18n.pick("Q1 紧急", "Q1")
                                                }
                                                TaskQuadrant::Q2NotUrgentImportant => {
                                                    i18n.pick("Q2 重要", "Q2")
                                                }
                                                TaskQuadrant::Q3UrgentNotImportant => {
                                                    i18n.pick("Q3 委托", "Q3")
                                                }
                                                TaskQuadrant::Q4Neither => {
                                                    i18n.pick("Q4 稍后", "Q4")
                                                }
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(short)
                                                            .size(11.0)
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
                                                    .corner_radius(CornerRadius::same(7)),
                                                )
                                                .clicked()
                                            {
                                                app.quadrant_widget_target = q;
                                                app.quadrant_widget_focus_input = true;
                                            }
                                        }
                                    });

                                    // Task Title Input
                                    let mut submit = false;
                                    egui::Frame::NONE
                                        .fill(p.input_bg)
                                        .stroke(Stroke::new(1.0_f32, p.border))
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            let resp = ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut app.quadrant_widget_input,
                                                )
                                                .frame(false)
                                                .font(egui::FontId::proportional(12.5))
                                                .desired_width(f32::INFINITY)
                                                .hint_text(crate::ui::components::soft_hint(
                                                    i18n.pick(
                                                        "输入待办内容，回车确认（支持：明天 15:00 开会）...",
                                                        "Task title, press Enter to save...",
                                                    ),
                                                    12.0,
                                                    p,
                                                )),
                                            );
                                            if app.quadrant_widget_focus_input {
                                                resp.request_focus();
                                                app.quadrant_widget_focus_input = false;
                                            }
                                            if (resp.lost_focus() || resp.has_focus())
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                            {
                                                submit = true;
                                            }
                                        });

                                    // Quick Due Date Row + Action Buttons
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        for (mode, lbl) in [
                                            (0u8, i18n.pick("今天", "Today")),
                                            (1u8, i18n.pick("明天", "Tomorrow")),
                                            (2u8, i18n.pick("无日期", "No date")),
                                        ] {
                                            let active = app.quadrant_widget_due_mode == mode;
                                            if pill_chip(ui, lbl, active, p).clicked() {
                                                app.quadrant_widget_due_mode = mode;
                                            }
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(i18n.pick("添加", "Add"))
                                                                .size(12.0)
                                                                .strong()
                                                                .color(Color32::WHITE),
                                                        )
                                                        .fill(target_col)
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(7)),
                                                    )
                                                    .clicked()
                                                {
                                                    submit = true;
                                                }
                                                if ui
                                                    .button(
                                                        RichText::new(i18n.pick("取消", "Cancel"))
                                                            .size(11.5)
                                                            .color(p.muted),
                                                    )
                                                    .clicked()
                                                {
                                                    app.quadrant_widget_add_open = false;
                                                }
                                            },
                                        );
                                    });

                                    if submit && !app.quadrant_widget_input.trim().is_empty() {
                                        let raw = app.quadrant_widget_input.trim().to_string();
                                        app.quadrant_widget_input.clear();
                                        let fallback_due = match app.quadrant_widget_due_mode {
                                            0 => Some(today),
                                            1 => Some(today + Duration::days(1)),
                                            _ => None,
                                        };
                                        if app
                                            .cache
                                            .add_task_from_quick_text(
                                                &raw,
                                                today,
                                                None,
                                                fallback_due,
                                                Some(app.quadrant_widget_target),
                                                crate::platform::has_saved_tokens(),
                                            )
                                            .is_some()
                                        {
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                        }
                                        app.quadrant_widget_add_open = false;
                                    }
                                });
                        });
                }

                let peer_title = if app.config.widget.enabled {
                    Some(WIDGET_WINDOW_TITLE)
                } else {
                    None
                };
                let snap_fb = drive_widget_drag(
                    wctx,
                    QUADRANT_WIDGET_WINDOW_TITLE,
                    peer_title,
                    app.widget_snap_enabled,
                    app.config.quadrant_widget.locked,
                    drag_trigger && app.quadrant_widget_drag_task_id.is_none(),
                    &mut app.quadrant_drag_anchor,
                );
                app.quadrant_snap_feedback = snap_fb;
                paint_widget_snap_edge_highlights(wctx, snap_fb, p);

                if render_widget_resize_move_hud(
                    wctx,
                    "quadrant_widget",
                    live_size,
                    QUADRANT_WIDGET_MIN_SIZE,
                    app.quadrant_drag_anchor.is_some(),
                    snap_fb,
                    app.config.widget.enabled,
                    &mut app.widget_snap_enabled,
                    &mut app.quadrant_hud_until,
                    i18n.is_zh(),
                    p,
                ) {
                    let _ = crate::platform::match_widget_height_to_peer(
                        QUADRANT_WIDGET_WINDOW_TITLE,
                        WIDGET_WINDOW_TITLE,
                        QUADRANT_WIDGET_MIN_SIZE[1],
                    );
                }

                handle_borderless_window_resize(wctx, ui, app.config.quadrant_widget.locked, p);
            });
    });
}

/// Returns true when a non-deleted completed task was finished today (or has no `completed_at`
/// timestamp yet and was due today) so the Desktop Quadrant Widget keeps it visible below a
/// divider line for same-day visibility and 1-click accidental-check recovery.
pub fn is_task_completed_today(task: &crate::model::TaskItem, today: chrono::NaiveDate) -> bool {
    if task.deleted || !task.is_completed() {
        return false;
    }
    if let Some(done_at) = task.completed_at {
        done_at.with_timezone(&Local).date_naive() == today
    } else {
        task.due_date == Some(today)
    }
}

