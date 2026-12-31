//! Controller for the native Win32 embedded taskbar capsule (`WS_CHILD` inside `Shell_TrayWnd`).
//! Computes the active slide (Focus countdown / Weather / Upcoming Event / Today Task) and pushes
//! `EmbeddedTaskbarState` to the Win32 tray thread ONLY when state changes (zero extra OpenGL context,
//! < 0.2 MB RAM when enabled, 0 KB RAM when disabled).

use crate::config::TaskbarCapsuleDock;
use crate::platform::{self, EmbeddedTaskbarState};
use crate::theme::Palette;
use crate::ui::DeskDoApp;
use chrono::Local;
use eframe::egui::{self, Color32};
use std::time::{Duration as StdDuration, Instant};

struct CapsuleSlide {
    dot_color: Color32,
    text: String,
}

fn c32_rgb(c: Color32) -> (u8, u8, u8) {
    (c.r(), c.g(), c.b())
}

pub fn sync_embedded_taskbar_capsule(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let cfg = &app.config.taskbar_capsule;
    if !cfg.enabled {
        let disabled = EmbeddedTaskbarState {
            enabled: false,
            dock_left: cfg.dock == TaskbarCapsuleDock::TaskbarLeft,
            offset_x: cfg.offset_x,
            is_dark: p.is_dark,
            is_zh: app.i18n().is_zh(),
            dot_rgb: c32_rgb(p.accent),
            text: String::new(),
            bg_rgb: c32_rgb(p.sidebar_bg),
            border_rgb: c32_rgb(p.hairline),
            text_rgb: c32_rgb(p.text),
        };
        if app.last_embedded_capsule_state.as_ref() != Some(&disabled) {
            platform::update_embedded_taskbar_pill(&disabled);
            app.last_embedded_capsule_state = Some(disabled);
        }
        return;
    }

    let i18n = app.i18n();
    let mut slides: Vec<CapsuleSlide> = Vec::with_capacity(4);

    // 1. Active Pomodoro always takes top priority while running or paused mid-session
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
            dot_color: focus_col,
            text: label,
        });
    }

    let lock_focus = cfg.show_focus && app.pomodoro.running && !slides.is_empty();

    if !lock_focus {
        if cfg.show_weather && app.config.weather.enabled {
            if let Some(w) = &app.cache.weather {
                let temp = w.format_temp(app.config.weather.use_fahrenheit);
                let cond = w.condition_label(i18n.is_zh());
                slides.push(CapsuleSlide {
                    dot_color: p.warning,
                    text: format!("{} {temp} {cond}", w.city_name),
                });
            }
        }

        if cfg.show_tasks {
            let today = Local::now().date_naive();
            let now_time = Local::now().time();

            if let Some(ev) = app
                .cache
                .all_events()
                .filter(|e| {
                    e.occurs_on(today)
                        && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                        && (e.countdown_badge(today, now_time, i18n.is_zh()).is_some()
                            || e.start_time.map(|st| st >= now_time).unwrap_or(true))
                })
                .min_by_key(|e| (e.all_day, e.start_time))
            {
                let prefix = if let Some((cd, _)) = ev.countdown_badge(today, now_time, i18n.is_zh())
                {
                    cd
                } else {
                    ev.start_time
                        .map(|t| t.format("%H:%M").to_string())
                        .unwrap_or_else(|| i18n.pick("全天", "All-day").to_string())
                };
                slides.push(CapsuleSlide {
                    dot_color: app.effective_calendar_color(&ev.calendar_id, &ev.color_hex),
                    text: format!("{prefix} · {}", ev.summary),
                });
            }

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
                    dot_color: p.accent,
                    text: format!("{prefix}{}", task.title),
                });
            }
        }
    }

    if slides.is_empty() {
        slides.push(CapsuleSlide {
            dot_color: p.accent,
            text: i18n.pick("DeskDo · 今日清空", "DeskDo · All Clear").to_string(),
        });
    }

    let rot_secs = cfg.rotate_secs.clamp(3, 60);
    let dock_left = cfg.dock == TaskbarCapsuleDock::TaskbarLeft;
    let offset_x = cfg.offset_x;
    if slides.len() > 1
        && app.capsule_last_rotate.elapsed() >= StdDuration::from_secs(rot_secs)
    {
        app.capsule_ticker_index = (app.capsule_ticker_index + 1) % slides.len();
        app.capsule_last_rotate = Instant::now();
    }
    let current = &slides[app.capsule_ticker_index % slides.len()];

    // Match Windows taskbar theme (`SystemUsesLightTheme`) via 30s cache (zero per-frame registry reads!)
    let taskbar_dark = app.cached_taskbar_dark_mode();
    let (bg_rgb, border_rgb, text_rgb) = if taskbar_dark {
        ((36, 40, 48), (64, 70, 82), (240, 244, 249))
    } else {
        ((244, 246, 250), (206, 214, 224), (24, 30, 40))
    };

    let state = EmbeddedTaskbarState {
        enabled: true,
        dock_left,
        offset_x,
        is_dark: taskbar_dark,
        is_zh: i18n.is_zh(),
        dot_rgb: c32_rgb(current.dot_color),
        text: current.text.clone(),
        bg_rgb,
        border_rgb,
        text_rgb,
    };

    if app.last_embedded_capsule_state.as_ref() != Some(&state) {
        platform::update_embedded_taskbar_pill(&state);
        app.last_embedded_capsule_state = Some(state);
    }

    if slides.len() > 1 || app.pomodoro.running {
        ctx.request_repaint_after(StdDuration::from_secs(if app.pomodoro.running {
            1
        } else {
            rot_secs
        }));
    }
}
