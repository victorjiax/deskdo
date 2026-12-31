//! Ultra-lightweight floating Mini Pomodoro Bar (`248×54` logical px, always-on-top).
//! Zero RAM / zero CPU when disabled (`config.show_mini_pomodoro_widget == false`).

use crate::model::MainTab;
use crate::platform;
use crate::theme::Palette;
use crate::ui::components::icon_button;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::DeskDoApp;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::f32::consts::PI;

pub const MINI_POMODORO_WINDOW_TITLE: &str = "DeskDo Mini Focus";

pub fn render_mini_pomodoro_viewport(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let vid = egui::ViewportId::from_hash_of("deskdo_mini_pomodoro_bar");
    let builder = egui::ViewportBuilder::default()
        .with_title(MINI_POMODORO_WINDOW_TITLE)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_transparent(false)
        .with_position(app.mini_pomodoro_boot_pos)
        .with_inner_size([262.0, 58.0]);

    let i18n = app.i18n();
    ctx.show_viewport_immediate(vid, builder, |mctx, _class| {
        if mctx.input(|i| i.viewport().close_requested()) {
            app.config.show_mini_pomodoro_widget = false;
            app.mini_pomodoro_style_applied = false;
            app.applied_mini_pomodoro_theme = None;
            app.save_config();
            return;
        }
        let theme_key = (app.config.theme, app.config.accent, p.is_dark);
        if app.applied_mini_pomodoro_theme != Some(theme_key) {
            p.apply_to_ctx(mctx);
            app.applied_mini_pomodoro_theme = Some(theme_key);
        }

        let mut start_drag = false;
        let frame_bg = p.card_bg;
        let accent = if app.pomodoro.is_break {
            Color32::from_rgb(56, 189, 248)
        } else {
            p.accent
        };

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(frame_bg)
                    .stroke(Stroke::new(
                        1.2_f32,
                        if app.pomodoro.running {
                            Palette::with_alpha(accent, 0.70)
                        } else {
                            p.hairline
                        },
                    ))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::symmetric(10, 8)),
            )
            .show(mctx, |ui| {
                // Background drag area registered before child widgets
                let full_rect = ui.max_rect();
                let bg_resp = ui.interact(
                    full_rect,
                    ui.id().with("mini_pomo_drag_bg"),
                    Sense::click_and_drag(),
                );
                if bg_resp.drag_started_by(egui::PointerButton::Primary) {
                    start_drag = true;
                }
                if bg_resp.double_clicked() {
                    app.active_tab = MainTab::Focus;
                    app.show_and_focus_main(ctx);
                }

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;

                    // 1. Mini circular progress ring
                    let total_secs = (if app.pomodoro.is_break {
                        app.pomodoro.break_minutes
                    } else {
                        app.pomodoro.focus_minutes
                    } * 60)
                        .max(1);
                    let progress = 1.0
                        - (app.pomodoro.remaining_secs as f32 / total_secs as f32).clamp(0.0, 1.0);
                    let (ring_rect, ring_resp) =
                        ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                    let c = ring_rect.center();
                    let r = 13.5_f32;
                    ui.painter().circle_stroke(
                        c,
                        r,
                        Stroke::new(2.8_f32, Palette::with_alpha(p.hairline, 0.9)),
                    );
                    let segs = ((progress * 36.0).round() as usize).max(usize::from(app.pomodoro.running));
                    if segs > 0 {
                        let pts: Vec<Pos2> = (0..=segs)
                            .map(|k| {
                                let a = -PI * 0.5 + (k as f32 / 36.0) * 2.0 * PI;
                                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
                            })
                            .collect();
                        ui.painter()
                            .add(egui::Shape::line(pts, Stroke::new(3.0_f32, accent)));
                    }
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(c, Vec2::splat(11.0)),
                        if app.pomodoro.running {
                            Icon::Pause
                        } else {
                            Icon::Play
                        },
                        if ring_resp.hovered() { accent } else { p.text },
                    );
                    if ring_resp.hovered() {
                        mctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if ring_resp
                        .on_hover_text(if app.pomodoro.running {
                            i18n.pick("暂停专注", "Pause")
                        } else {
                            i18n.pick("开始专注", "Start Focus")
                        })
                        .clicked()
                    {
                        app.pomodoro.toggle();
                        app.sync_tray_tooltip();
                        ctx.request_repaint();
                    }

                    // 2. Live countdown + active task title
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            ui.label(
                                RichText::new(app.pomodoro.formatted())
                                    .size(16.0)
                                    .strong()
                                    .color(if app.pomodoro.running { accent } else { p.text }),
                            );
                            let phase = if app.pomodoro.is_break {
                                i18n.pick("休息", "Break")
                            } else if app.pomodoro.running {
                                i18n.pick("专注", "Focus")
                            } else {
                                i18n.pick("待命", "Idle")
                            };
                            let (br, _) = ui.allocate_exact_size(Vec2::new(36.0, 17.0), Sense::hover());
                            ui.painter().rect(
                                br,
                                CornerRadius::same(8),
                                Palette::with_alpha(accent, 0.16),
                                Stroke::NONE,
                                StrokeKind::Inside,
                            );
                            ui.painter().text(
                                br.center(),
                                egui::Align2::CENTER_CENTER,
                                phase,
                                egui::FontId::proportional(11.5),
                                accent,
                            );
                        });
                        let subtitle = app
                            .pomodoro
                            .task_title
                            .as_deref()
                            .unwrap_or_else(|| i18n.pick("双击打开专注视图", "Double-click for Focus"));
                        let trunc: String = if subtitle.chars().count() > 11 {
                            format!("{}…", subtitle.chars().take(10).collect::<String>())
                        } else {
                            subtitle.to_string()
                        };
                        ui.label(RichText::new(trunc).size(12.0).color(p.muted));
                    });

                    // 3. Right actions: Focus view + Close
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if icon_button(
                            ui,
                            Icon::Close,
                            22.0,
                            p.muted,
                            p.card_hover,
                            i18n.pick("关闭迷你番茄条", "Close Mini Focus Bar"),
                        )
                        .clicked()
                        {
                            app.config.show_mini_pomodoro_widget = false;
                            app.mini_pomodoro_boot_pos = app.config.mini_pomodoro_pos;
                            app.mini_pomodoro_style_applied = false;
                            app.applied_mini_pomodoro_theme = None;
                            app.save_config();
                        }
                        if icon_button(
                            ui,
                            Icon::ExternalLink,
                            22.0,
                            p.muted,
                            p.card_hover,
                            i18n.pick("打开专注工作台", "Open Focus View"),
                        )
                        .clicked()
                        {
                            app.active_tab = MainTab::Focus;
                            app.show_and_focus_main(ctx);
                        }
                    });
                });
            });

        if start_drag {
            mctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        // Persist updated outer position when dragged
        if let Some(outer) = mctx.input(|i| i.viewport().outer_rect) {
            let np = [outer.min.x, outer.min.y];
            if (np[0] - app.config.mini_pomodoro_pos[0]).abs() > 2.0
                || (np[1] - app.config.mini_pomodoro_pos[1]).abs() > 2.0
            {
                app.config.mini_pomodoro_pos = np;
                app.widget_config_dirty_since = Some(std::time::Instant::now());
            }
        }

        // Apply Win32 rounded topmost tool-window styling ONCE to Mini Pomodoro's own HWND
        // (never calling apply_main_window_chrome on every frame!).
        if !app.mini_pomodoro_style_applied
            && platform::apply_flyout_window_style(MINI_POMODORO_WINDOW_TITLE, p.is_dark, 14.0)
        {
            app.mini_pomodoro_style_applied = true;
        }
    });
}
