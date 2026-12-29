//! Optional ultra-lightweight Taskbar Rolling Capsule Pill (`228 × 32` px).
//! Rests cleanly on the Windows taskbar strip (non-activating, topmost, 16px pill radius),
//! rotating smoothly between Weather, next Today Task/Event, and active Pomodoro countdown.
//! Disabled by default -> 0 extra RAM when turned off.

use crate::platform::{self, TASKBAR_CAPSULE_WINDOW_TITLE};
use crate::theme::Palette;
use crate::ui::components::drive_widget_drag;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::DeskDoApp;
use chrono::Local;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};
use std::time::{Duration as StdDuration, Instant};

pub const CAPSULE_WIDTH: f32 = 228.0;
pub const CAPSULE_HEIGHT: f32 = 32.0;

#[derive(Clone)]
struct CapsuleSlide {
    icon: Icon,
    dot_color: Color32,
    text: String,
    tooltip: String,
}

fn default_capsule_pos() -> [f32; 2] {
    if let Some((tx, ty, _tw, th)) = platform::primary_taskbar_rect_logical() {
        let y = ty + ((th - CAPSULE_HEIGHT) * 0.5).max(2.0);
        let x = tx + 14.0;
        [x, y]
    } else if let Some((wx, wy, _ww, wh)) = platform::primary_work_area_logical() {
        [wx + 14.0, wy + wh + 4.0]
    } else {
        [16.0, 764.0]
    }
}

pub fn render_taskbar_capsule_viewport(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let cfg = app.config.taskbar_capsule.clone();
    let boot_pos = app
        .capsule_boot_pos
        .get_or_insert_with(|| cfg.pos.unwrap_or_else(default_capsule_pos));
    let pos = *boot_pos;

    let vp_id = egui::ViewportId::from_hash_of("deskdo_taskbar_rolling_capsule");
    let use_wgl_transparent = !cfg!(windows);
    let builder = egui::ViewportBuilder::default()
        .with_title(TASKBAR_CAPSULE_WINDOW_TITLE)
        .with_decorations(false)
        .with_transparent(use_wgl_transparent)
        .with_taskbar(false)
        .with_always_on_top()
        .with_resizable(false)
        .with_position(pos)
        .with_inner_size([CAPSULE_WIDTH, CAPSULE_HEIGHT]);

    // Build active rotation slides
    let mut slides: Vec<CapsuleSlide> = Vec::with_capacity(4);

    // 1. Active Pomodoro always takes top priority when running!
    if cfg.show_focus && (app.pomodoro.running || !app.pomodoro.is_at_full_duration()) {
        let focus_col = if app.pomodoro.is_break {
            p.success
        } else if app.pomodoro.running {
            p.danger
        } else {
            p.accent
        };
        let label = if let Some(t) = &app.pomodoro.task_title {
            format!("{} · {}", app.pomodoro.formatted(), t)
        } else if app.pomodoro.is_break {
            format!("{} · {}", app.pomodoro.formatted(), i18n.pick("休息中", "Break"))
        } else {
            format!("{} · {}", app.pomodoro.formatted(), i18n.pick("专注中", "Focusing"))
        };
        slides.push(CapsuleSlide {
            icon: Icon::Focus,
            dot_color: focus_col,
            text: label,
            tooltip: i18n
                .pick(
                    "专注进行中 · 点击展开任务栏日历面板",
                    "Focus active · Click to open Taskbar Calendar Flyout",
                )
                .to_string(),
        });
    }

    // If Pomodoro is actively ticking, lock onto the countdown slide so user sees real-time progress
    let lock_focus = cfg.show_focus && app.pomodoro.running && !slides.is_empty();

    if !lock_focus {
        if cfg.show_weather && app.config.weather.enabled {
            if let Some(w) = &app.cache.weather {
                let temp = w.format_temp(app.config.weather.use_fahrenheit);
                let cond = w.condition_label(i18n.is_zh());
                slides.push(CapsuleSlide {
                    icon: w.icon(),
                    dot_color: p.warning,
                    text: format!("{} {temp} {cond}", w.city_name),
                    tooltip: i18n
                        .pick(
                            "实时天气 · 点击展开日历与待办面板（右键切换/拖动）",
                            "Live Weather · Click to open Calendar Flyout",
                        )
                        .to_string(),
                });
            }
        }

        if cfg.show_tasks {
            let today = Local::now().date_naive();
            let now_time = Local::now().time();

            // Next upcoming event today
            if let Some(ev) = app
                .cache
                .all_events()
                .filter(|e| {
                    e.occurs_on(today)
                        && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                        && e.start_time.map(|st| st >= now_time).unwrap_or(true)
                })
                .min_by_key(|e| (e.all_day, e.start_time))
            {
                let t_str = ev
                    .start_time
                    .map(|t| t.format("%H:%M").to_string())
                    .unwrap_or_else(|| i18n.pick("全天", "All-day").to_string());
                slides.push(CapsuleSlide {
                    icon: Icon::Calendar,
                    dot_color: crate::theme::parse_hex_color(&ev.color_hex),
                    text: format!("{t_str} {}", ev.summary),
                    tooltip: i18n
                        .pick("即将开始的日程 · 点击展开面板", "Upcoming Event · Click to open")
                        .to_string(),
                });
            }

            // Next active task due today (or highest-priority active task)
            if let Some(task) = app
                .cache
                .tasks
                .iter()
                .filter(|t| t.is_active() && t.parent_id.is_none() && t.due_date == Some(today))
                .min_by_key(|t| (t.priority, t.reminder_time))
                .or_else(|| {
                    app.cache
                        .tasks
                        .iter()
                        .filter(|t| t.is_active() && t.parent_id.is_none())
                        .min_by_key(|t| (t.priority, t.due_date))
                })
            {
                let prefix = task
                    .reminder_time
                    .map(|rt| format!("{} ", rt.format("%H:%M")))
                    .unwrap_or_default();
                slides.push(CapsuleSlide {
                    icon: Icon::CheckCircle,
                    dot_color: p.accent,
                    text: format!("{prefix}{}", task.title),
                    tooltip: i18n
                        .pick("待办提醒 · 点击展开日历与待办面板", "Task Reminder · Click to open")
                        .to_string(),
                });
            }
        }
    }

    if slides.is_empty() {
        slides.push(CapsuleSlide {
            icon: Icon::BrandLogo,
            dot_color: p.accent,
            text: i18n.pick("DeskDo · 今日清空", "DeskDo · All Clear").to_string(),
            tooltip: i18n
                .pick("点击展开任务栏日历浮窗", "Click to open Taskbar Calendar Flyout")
                .to_string(),
        });
    }

    let rot_secs = cfg.rotate_secs.clamp(3, 60);
    if slides.len() > 1
        && app.capsule_last_rotate.elapsed() >= StdDuration::from_secs(rot_secs)
    {
        app.capsule_ticker_index = (app.capsule_ticker_index + 1) % slides.len();
        app.capsule_last_rotate = Instant::now();
    }
    let current = &slides[app.capsule_ticker_index % slides.len()];

    ctx.show_viewport_immediate(vp_id, builder, |cctx, _class| {
        let theme_key = (app.config.theme, app.config.accent, p.is_dark);
        if app.applied_capsule_theme != Some(theme_key) {
            p.apply_to_ctx(cctx);
            app.applied_capsule_theme = Some(theme_key);
        }

        if !app.capsule_style_applied {
            if platform::apply_taskbar_capsule_style(TASKBAR_CAPSULE_WINDOW_TITLE, p.is_dark, 16.0)
            {
                app.capsule_style_applied = true;
            }
        }

        // Persist user-dragged position for next launch
        if let Some(outer) = cctx.input(|i| i.viewport().outer_rect) {
            let cur = [outer.min.x, outer.min.y];
            let prev = app.config.taskbar_capsule.pos.unwrap_or(pos);
            if (cur[0] - prev[0]).abs() > 6.0 || (cur[1] - prev[1]).abs() > 6.0 {
                app.config.taskbar_capsule.pos = Some(cur);
                app.save_config();
            }
        }

        if slides.len() > 1 || app.pomodoro.running {
            cctx.request_repaint_after(StdDuration::from_secs(if app.pomodoro.running {
                1
            } else {
                rot_secs
            }));
        }

        let mut toggle_flyout_now = false;
        let mut advance_slide = false;
        let mut open_main = false;
        let mut disable_capsule = false;
        let mut drag_trigger = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(if cfg!(windows) {
                p.sidebar_bg
            } else {
                Color32::TRANSPARENT
            }))
            .show(cctx, |ui| {
                let frame = egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::symmetric(10, 5));

                let resp = frame
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(CAPSULE_WIDTH - 20.0, CAPSULE_HEIGHT - 10.0));
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            paint_icon(ui.painter(), ir, current.icon, current.dot_color);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&current.text).size(11.5).color(p.text),
                                )
                                .truncate(),
                            );
                        });
                    })
                    .response
                    .interact(Sense::click_and_drag())
                    .on_hover_text(&current.tooltip);

                if resp.dragged_by(egui::PointerButton::Primary) {
                    drag_trigger = true;
                } else if resp.clicked() {
                    toggle_flyout_now = true;
                } else if resp.middle_clicked() {
                    advance_slide = true;
                }

                resp.context_menu(|ui| {
                    if ui
                        .button(i18n.pick("展开任务栏日历浮窗", "Open Calendar Flyout"))
                        .clicked()
                    {
                        toggle_flyout_now = true;
                        ui.close_menu();
                    }
                    if slides.len() > 1
                        && ui
                            .button(i18n.pick("切换到下一条", "Next Item"))
                            .clicked()
                    {
                        advance_slide = true;
                        ui.close_menu();
                    }
                    if ui
                        .button(i18n.pick("打开 DeskDo 主窗口", "Open DeskDo"))
                        .clicked()
                    {
                        open_main = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(i18n.pick("关闭任务栏滚动胶囊", "Hide Taskbar Capsule"))
                        .clicked()
                    {
                        disable_capsule = true;
                        ui.close_menu();
                    }
                });
            });

        drive_widget_drag(
            cctx,
            TASKBAR_CAPSULE_WINDOW_TITLE,
            false,
            drag_trigger,
            &mut app.capsule_drag_anchor,
        );

        if toggle_flyout_now {
            crate::ui::taskbar_flyout::toggle_flyout(app);
            ctx.request_repaint();
        }
        if advance_slide {
            app.capsule_ticker_index = (app.capsule_ticker_index + 1) % slides.len().max(1);
            app.capsule_last_rotate = Instant::now();
            cctx.request_repaint();
        }
        if open_main {
            app.show_and_focus_main(ctx);
        }
        if disable_capsule {
            app.config.taskbar_capsule.enabled = false;
            app.capsule_style_applied = false;
            app.save_config();
            ctx.request_repaint();
        }
    });
}
