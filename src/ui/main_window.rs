use crate::model::{MainTab, SidebarFilter, SyncStatus, TaskItem, TaskPriority};
use crate::platform;
use crate::theme::{parse_hex_color, Palette};
use crate::ui::components::{
    accent_button, circular_checkbox, icon_button, segmented_tabs, sidebar_row, soft_badge,
    surface_button,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::{DeskDoApp, TaskEditDraft};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Utc};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

pub fn render_main_workspace(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let today = Local::now().date_naive();
    let tomorrow = today + Duration::days(1);

    // ── Left Sidebar (Refined Go2Do Navigation) ──
    egui::SidePanel::left("deskdo_sidebar")
        .resizable(true)
        .default_width(236.0)
        .min_width(200.0)
        .max_width(300.0)
        .frame(
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .inner_margin(Margin::symmetric(14, 16))
                .stroke(Stroke::new(1.0_f32, p.hairline)),
        )
        .show(ctx, |ui| {
            // Brand header with crisp vector logo
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                paint_icon(ui.painter(), rect, Icon::BrandLogo, p.accent);
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("DeskDo").size(15.5).strong().color(p.text));
                    let sub = if let Some(email) = &app.cache.account_email {
                        email.as_str()
                    } else if app.cache.is_demo_data {
                        i18n.pick("本地演示模式", "Demo Workspace")
                    } else {
                        i18n.pick("未连接 Google", "Offline")
                    };
                    ui.label(RichText::new(sub).size(11.0).color(p.muted));
                });
            });

            ui.add_space(16.0);

            // Smart views
            let count_today = app
                .cache
                .tasks
                .iter()
                .filter(|t| t.is_active() && t.due_date == Some(today))
                .count();
            let count_tomorrow = app
                .cache
                .tasks
                .iter()
                .filter(|t| t.is_active() && t.due_date == Some(tomorrow))
                .count();
            let count_overdue = app
                .cache
                .tasks
                .iter()
                .filter(|t| t.is_overdue(today))
                .count();
            let count_all = app.cache.tasks.iter().filter(|t| t.is_active()).count();
            let count_archive = app
                .cache
                .tasks
                .iter()
                .filter(|t| t.deleted || t.is_completed())
                .count();

            ui.spacing_mut().item_spacing.y = 3.0;
            if sidebar_row(
                ui,
                Icon::Sun,
                i18n.today(),
                count_today,
                app.sidebar_filter == SidebarFilter::Today,
                p.accent,
                p.accent,
                p,
            ) {
                app.sidebar_filter = SidebarFilter::Today;
            }
            if sidebar_row(
                ui,
                Icon::Tomorrow,
                i18n.tomorrow(),
                count_tomorrow,
                app.sidebar_filter == SidebarFilter::Tomorrow,
                p.warning,
                p.muted,
                p,
            ) {
                app.sidebar_filter = SidebarFilter::Tomorrow;
            }
            if sidebar_row(
                ui,
                Icon::Alert,
                i18n.overdue(),
                count_overdue,
                app.sidebar_filter == SidebarFilter::Overdue,
                if count_overdue > 0 { p.danger } else { p.muted },
                if count_overdue > 0 { p.danger } else { p.muted },
                p,
            ) {
                app.sidebar_filter = SidebarFilter::Overdue;
            }
            if sidebar_row(
                ui,
                Icon::Inbox,
                i18n.all_tasks(),
                count_all,
                app.sidebar_filter == SidebarFilter::AllTasks,
                p.muted,
                p.muted,
                p,
            ) {
                app.sidebar_filter = SidebarFilter::AllTasks;
            }
            if sidebar_row(
                ui,
                Icon::Archive,
                i18n.archive(),
                count_archive,
                app.sidebar_filter == SidebarFilter::Archive,
                p.muted,
                p.muted,
                p,
            ) {
                app.sidebar_filter = SidebarFilter::Archive;
            }

            ui.add_space(14.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(10.0);

            ui.label(
                RichText::new(i18n.lists_header())
                    .size(11.0)
                    .strong()
                    .color(p.muted),
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("sidebar_lists_scroll")
                .max_height(240.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let lists = app.cache.task_lists.clone();
                    for list in lists {
                        let cnt = app
                            .cache
                            .tasks
                            .iter()
                            .filter(|t| t.is_active() && t.list_id == list.id)
                            .count();
                        let selected = app.sidebar_filter == SidebarFilter::List(list.id.clone());
                        if sidebar_row(
                            ui,
                            Icon::List,
                            &list.title,
                            cnt,
                            selected,
                            p.muted,
                            p.muted,
                            p,
                        ) {
                            app.sidebar_filter = SidebarFilter::List(list.id.clone());
                        }
                    }
                });

            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(9))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut app.new_list_name)
                                .frame(false)
                                .desired_width(ui.available_width() - 26.0)
                                .hint_text(i18n.pick("新建清单...", "New list...")),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let add_click = icon_button(
                            ui,
                            Icon::Plus,
                            22.0,
                            p.accent,
                            p.accent_soft,
                            i18n.pick("添加清单", "Add list"),
                        )
                        .clicked();
                        if (add_click || enter) && !app.new_list_name.trim().is_empty() {
                            let title = app.new_list_name.trim().to_string();
                            app.new_list_name.clear();
                            let list = app.cache.add_task_list(title, true);
                            app.sidebar_filter = SidebarFilter::List(list.id);
                            app.save_cache();
                            app.trigger_sync();
                        }
                    });
                });

            // Footer: Desktop Widget switch + Settings + Sync status
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.horizontal(|ui| {
                    if surface_button(ui, Some(Icon::Settings), i18n.settings(), true, p).clicked()
                    {
                        app.show_settings = true;
                    }
                    let widget_lbl = if app.config.widget.enabled {
                        i18n.pick("隐藏插件", "Hide")
                    } else {
                        i18n.desktop_widget()
                    };
                    if surface_button(ui, Some(Icon::Pin), widget_lbl, true, p).clicked() {
                        app.config.widget.enabled = !app.config.widget.enabled;
                        app.widget_style_applied = false;
                        app.save_config();
                    }
                });
                ui.add_space(6.0);
                render_sync_badge(ui, app, p);
            });
        });

    // ── Optional Right Detail Drawer ──
    if app.edit_draft.is_some() {
        egui::SidePanel::right("deskdo_task_detail")
            .resizable(true)
            .default_width(310.0)
            .min_width(260.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .inner_margin(Margin::same(18))
                    .stroke(Stroke::new(1.0_f32, p.hairline)),
            )
            .show(ctx, |ui| {
                render_task_detail_drawer(app, ui, p);
            });
    }

    // ── Central Workspace Panel ──
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(26, 18)),
        )
        .show(ctx, |ui| {
            // Top Toolbar: Segmented tabs + Rounded search pill + Sync + Quick Add
            ui.horizontal(|ui| {
                segmented_tabs(
                    ui,
                    &[
                        (MainTab::List, Icon::List, i18n.tab_list()),
                        (MainTab::Board, Icon::Board, i18n.tab_board()),
                        (MainTab::Calendar, Icon::Calendar, i18n.tab_calendar()),
                    ],
                    &mut app.active_tab,
                    p,
                );

                ui.add_space(10.0);

                // Modern rounded search bar with vector magnifying glass
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                            paint_icon(ui.painter(), sr, Icon::Search, p.muted);
                            let search_edit = ui.add(
                                egui::TextEdit::singleline(&mut app.search_query)
                                    .frame(false)
                                    .desired_width(185.0)
                                    .hint_text(i18n.search_placeholder()),
                            );
                            if app.focus_search_requested {
                                search_edit.request_focus();
                                app.focus_search_requested = false;
                            }
                            if !app.search_query.is_empty()
                                && icon_button(
                                    ui,
                                    Icon::Close,
                                    18.0,
                                    p.muted,
                                    p.card_hover,
                                    "",
                                )
                                .clicked()
                            {
                                app.search_query.clear();
                            }
                        });
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if accent_button(
                        ui,
                        Some(Icon::Plus),
                        &format!("{}  Ctrl+N", i18n.quick_add()),
                        p,
                    )
                    .clicked()
                    {
                        app.open_quick_add(app.active_tab == MainTab::Calendar);
                    }

                    let can_sync = app.sync_status != SyncStatus::Syncing;
                    if surface_button(ui, Some(Icon::Sync), i18n.sync_now(), can_sync, p).clicked()
                    {
                        if platform::has_saved_tokens() {
                            app.trigger_sync();
                        } else {
                            app.show_settings = true;
                        }
                    }
                });
            });

            ui.add_space(14.0);

            // Subtle Demo / Status / Undo Bars
            if app.cache.is_demo_data {
                egui::Frame::NONE
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.demo_banner())
                                    .size(12.5)
                                    .color(p.text_secondary),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("连接 Google 账号", "Connect Google"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.show_settings = true;
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(10.0);
            }

            if let Some((banner, _)) = &app.status_banner.clone() {
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.5)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(banner).size(12.5).color(p.text));
                    });
                ui.add_space(8.0);
            }

            if let Some(undo) = app.pending_undo.clone() {
                let secs_left = (undo.expires_at - Utc::now()).num_seconds().max(0);
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.success, 0.55)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::Check, p.success);
                            ui.label(
                                RichText::new(format!(
                                    "{}「{}」 ({}s)",
                                    i18n.pick("已完成", "Completed"),
                                    undo.task_title,
                                    secs_left
                                ))
                                .size(12.5),
                            );
                            if ui
                                .button(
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
                ui.add_space(8.0);
            }

            match app.active_tab {
                MainTab::List => render_list_view(app, ui, p, today),
                MainTab::Board => render_board_view(app, ui, p, today),
                MainTab::Calendar => render_calendar_view(app, ui, p, today),
            }
        });
}

fn paint_hairline(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, color);
}

fn render_sync_badge(ui: &mut egui::Ui, app: &DeskDoApp, p: Palette) {
    let i18n = app.i18n();
    let (text, dot_color) = match &app.sync_status {
        SyncStatus::Authenticating => (
            i18n.pick("等待浏览器完成授权...", "Waiting for browser...").to_string(),
            p.warning,
        ),
        SyncStatus::Syncing => (
            i18n.pick("正在同步 Google...", "Syncing Google...").to_string(),
            p.accent,
        ),
        SyncStatus::Offline(_) => (
            format!(
                "{} ({})",
                i18n.pick("离线·待同步", "Offline · Queued"),
                app.cache.pending_ops.len()
            ),
            p.warning,
        ),
        SyncStatus::Error(_) => (
            i18n.pick("同步失败，点击重试", "Sync error · Retry").to_string(),
            p.danger,
        ),
        SyncStatus::Idle => {
            if let Some(ts) = app.cache.last_sync_utc {
                let local = ts.with_timezone(&Local);
                (
                    format!("{} {}", i18n.pick("已同步", "Synced"), local.format("%H:%M")),
                    p.success,
                )
            } else if !app.cache.pending_ops.is_empty() {
                (
                    format!(
                        "{} {}",
                        app.cache.pending_ops.len(),
                        i18n.pick("项待同步", "pending")
                    ),
                    p.warning,
                )
            } else {
                (i18n.pick("本地缓存就绪", "Local cache ready").to_string(), p.muted)
            }
        }
    };
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.2, dot_color);
        ui.label(RichText::new(text).size(11.5).color(p.muted));
    });
}

fn filtered_tasks<'a>(app: &'a DeskDoApp, today: NaiveDate) -> Vec<&'a TaskItem> {
    let tomorrow = today + Duration::days(1);
    let q = app.search_query.trim().to_lowercase();
    let show_completed = app.config.show_completed_tasks;
    let filter = &app.sidebar_filter;

    app.cache.sorted_tasks(|t| {
        let matches_view = match filter {
            SidebarFilter::Today => {
                !t.deleted && (show_completed || !t.is_completed()) && t.due_date == Some(today)
            }
            SidebarFilter::Tomorrow => {
                !t.deleted
                    && (show_completed || !t.is_completed())
                    && t.due_date == Some(tomorrow)
            }
            SidebarFilter::Overdue => t.is_overdue(today),
            SidebarFilter::AllTasks => !t.deleted && (show_completed || !t.is_completed()),
            SidebarFilter::Archive => t.deleted || t.is_completed(),
            SidebarFilter::List(id) => {
                !t.deleted && (show_completed || !t.is_completed()) && &t.list_id == id
            }
        };
        if !matches_view {
            return false;
        }
        if q.is_empty() {
            return true;
        }
        t.title.to_lowercase().contains(&q)
            || t.notes
                .as_deref()
                .is_some_and(|n| n.to_lowercase().contains(&q))
    })
}

fn render_list_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let heading = match &app.sidebar_filter {
        SidebarFilter::Today => i18n.today().to_string(),
        SidebarFilter::Tomorrow => i18n.tomorrow().to_string(),
        SidebarFilter::Overdue => i18n.overdue().to_string(),
        SidebarFilter::AllTasks => i18n.all_tasks().to_string(),
        SidebarFilter::Archive => i18n.archive().to_string(),
        SidebarFilter::List(id) => app
            .cache
            .task_lists
            .iter()
            .find(|l| &l.id == id)
            .map(|l| l.title.clone())
            .unwrap_or_else(|| "List".to_string()),
    };

    let items: Vec<TaskItem> = filtered_tasks(app, today).into_iter().cloned().collect();

    // Calm Go2Do Editorial Header
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(&heading).size(24.0).strong().color(p.text));
            let subtitle = if i18n.is_zh() {
                format!("{}月{}日 · 共 {} 项", today.month(), today.day(), items.len())
            } else {
                format!("{} · {} tasks", today.format("%b %d"), items.len())
            };
            ui.label(RichText::new(subtitle).size(12.5).color(p.muted));
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.sidebar_filter != SidebarFilter::Archive
                && ui
                    .checkbox(
                        &mut app.config.show_completed_tasks,
                        RichText::new(i18n.pick("显示已完成", "Show completed"))
                            .size(12.5)
                            .color(p.muted),
                    )
                    .changed()
            {
                app.save_config();
            }
        });
    });

    ui.add_space(12.0);

    if items.is_empty() {
        ui.add_space(56.0);
        ui.vertical_centered(|ui| {
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            paint_icon(ui.painter(), ir, Icon::Check, Palette::with_alpha(p.accent, 0.55));
            ui.add_space(8.0);
            ui.label(
                RichText::new(i18n.pick(
                    "当前视图一切井井有条，按 Ctrl+N 快速记下一条想法",
                    "All clear here. Press Ctrl+N to capture a task.",
                ))
                .color(p.muted)
                .size(13.5),
            );
        });
        return;
    }

    let is_archive = app.sidebar_filter == SidebarFilter::Archive;
    egui::ScrollArea::vertical()
        .id_salt("main_task_list_scroll")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            for task in items {
                let list_name = app
                    .cache
                    .task_lists
                    .iter()
                    .find(|l| l.id == task.list_id)
                    .map(|l| l.title.clone())
                    .unwrap_or_default();

                let selected = app
                    .edit_draft
                    .as_ref()
                    .is_some_and(|d| d.task_id == task.id);

                let frame_resp = egui::Frame::NONE
                    .fill(if selected { p.card_hover } else { p.card_bg })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected { p.accent } else { p.hairline },
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(14, 11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            if is_archive {
                                if surface_button(ui, None, i18n.pick("恢复", "Restore"), true, p)
                                    .clicked()
                                {
                                    app.cache.restore_task(&task.id, true);
                                    app.save_cache();
                                    app.trigger_sync();
                                }
                            } else {
                                let ring = priority_color(task.priority, p);
                                if circular_checkbox(
                                    ui,
                                    task.is_completed(),
                                    ring,
                                    p.accent,
                                    20.0,
                                ) {
                                    app.toggle_task_complete(&task.id, 5);
                                }
                            }

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                let mut title_rt = RichText::new(&task.title).size(14.0);
                                if task.is_completed() {
                                    title_rt = title_rt.strikethrough().color(p.muted);
                                } else {
                                    title_rt = title_rt.color(p.text);
                                }
                                if ui
                                    .add(egui::Label::new(title_rt).sense(Sense::click()))
                                    .clicked()
                                {
                                    app.edit_draft = Some(TaskEditDraft::from_task(&task));
                                }

                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                    if let Some(d) = task.due_date {
                                        let overdue = task.is_overdue(today);
                                        let mut date_lbl = d.format("%m-%d").to_string();
                                        if let Some(rt) = task.reminder_time {
                                            date_lbl.push_str(&format!(" {}", rt.format("%H:%M")));
                                        }
                                        soft_badge(
                                            ui,
                                            Some(Icon::Calendar),
                                            &date_lbl,
                                            if overdue { p.danger } else { p.accent },
                                        );
                                    }
                                    if !list_name.is_empty() {
                                        soft_badge(ui, None, &list_name, p.muted);
                                    }
                                    let prio_col = priority_color(task.priority, p);
                                    if task.priority == TaskPriority::High {
                                        soft_badge(
                                            ui,
                                            None,
                                            i18n.priority_label(task.priority),
                                            prio_col,
                                        );
                                    }
                                    if let Some(src) = &task.assignment_source {
                                        soft_badge(ui, None, src, Color32::from_rgb(56, 189, 248));
                                    }
                                });
                            });
                        });
                    });

                if frame_resp.response.clicked() {
                    app.edit_draft = Some(TaskEditDraft::from_task(&task));
                }
            }
        });
}

fn render_board_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(i18n.tab_board()).size(22.0).strong().color(p.text));
        ui.label(
            RichText::new(i18n.pick(
                "按高 / 中 / 低优先级分组管理，点击卡片箭头快速调整优先级",
                "Organize tasks across High / Medium / Low priorities",
            ))
            .size(12.5)
            .color(p.muted),
        );
    });
    ui.add_space(12.0);

    let all_items: Vec<TaskItem> = filtered_tasks(app, today)
        .into_iter()
        .filter(|t| t.is_active())
        .cloned()
        .collect();

    ui.columns(3, |cols| {
        for (idx, priority) in TaskPriority::ALL.iter().copied().enumerate() {
            let col_ui = &mut cols[idx];
            let col_color = priority_color(priority, p);
            let col_items: Vec<&TaskItem> =
                all_items.iter().filter(|t| t.priority == priority).collect();

            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(12))
                .show(col_ui, |ui| {
                    // Colored top accent bar
                    let (bar, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 3.0),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(2), col_color);
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.priority_label(priority))
                                .strong()
                                .size(13.5)
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            soft_badge(ui, None, &col_items.len().to_string(), col_color);
                        });
                    });
                    ui.add_space(10.0);

                    egui::ScrollArea::vertical()
                        .id_salt(("board_col", idx))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            for task in col_items {
                                egui::Frame::NONE
                                    .fill(p.card_bg)
                                    .stroke(Stroke::new(1.0_f32, p.hairline))
                                    .corner_radius(CornerRadius::same(11))
                                    .inner_margin(Margin::same(12))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if circular_checkbox(ui, false, col_color, p.accent, 18.0) {
                                                app.toggle_task_complete(&task.id, 5);
                                            }
                                            if ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(&task.title)
                                                            .size(13.5)
                                                            .color(p.text),
                                                    )
                                                    .wrap()
                                                    .sense(Sense::click()),
                                                )
                                                .clicked()
                                            {
                                                app.edit_draft =
                                                    Some(TaskEditDraft::from_task(task));
                                            }
                                        });

                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            if let Some(d) = task.due_date {
                                                soft_badge(
                                                    ui,
                                                    Some(Icon::Calendar),
                                                    &d.format("%m-%d").to_string(),
                                                    if task.is_overdue(today) {
                                                        p.danger
                                                    } else {
                                                        p.accent
                                                    },
                                                );
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if idx < 2
                                                        && icon_button(
                                                            ui,
                                                            Icon::ChevronRight,
                                                            22.0,
                                                            p.muted,
                                                            p.card_hover,
                                                            i18n.pick("降低优先级", "Lower priority"),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.cache.set_task_priority(
                                                            &task.id,
                                                            TaskPriority::ALL[idx + 1],
                                                        );
                                                        app.save_cache();
                                                    }
                                                    if idx > 0
                                                        && icon_button(
                                                            ui,
                                                            Icon::ChevronLeft,
                                                            22.0,
                                                            p.muted,
                                                            p.card_hover,
                                                            i18n.pick("提高优先级", "Raise priority"),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.cache.set_task_priority(
                                                            &task.id,
                                                            TaskPriority::ALL[idx - 1],
                                                        );
                                                        app.save_cache();
                                                    }
                                                },
                                            );
                                        });
                                    });
                            }
                        });
                });
        }
    });
}

fn render_calendar_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let month = app.main_calendar_month;

    ui.horizontal(|ui| {
        let header = if i18n.is_zh() {
            format!("{}年 {:02}月", month.year(), month.month())
        } else {
            month.format("%B %Y").to_string()
        };
        ui.label(RichText::new(header).size(22.0).strong().color(p.text));
        ui.add_space(10.0);

        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::symmetric(4, 2))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if icon_button(ui, Icon::ChevronLeft, 24.0, p.text_secondary, p.card_hover, "").clicked() {
                        app.main_calendar_month = shift_month(month, -1);
                        app.trigger_sync();
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new(i18n.today()).size(12.0).color(p.text))
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        app.main_calendar_month =
                            NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
                        app.main_selected_date = today;
                    }
                    if icon_button(ui, Icon::ChevronRight, 24.0, p.text_secondary, p.card_hover, "").clicked() {
                        app.main_calendar_month = shift_month(month, 1);
                        app.trigger_sync();
                    }
                });
            });
    });

    ui.add_space(12.0);

    let avail = ui.available_size();
    let agenda_w = 296.0_f32.min(avail.x * 0.34);
    let grid_w = (avail.x - agenda_w - 16.0).max(320.0);

    ui.horizontal_top(|ui| {
        // Left Month Grid
        ui.allocate_ui_with_layout(
            Vec2::new(grid_w, avail.y),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
                let cell_w = (grid_w - 18.0) / 7.0;
                ui.horizontal(|ui| {
                    for wd in weekdays {
                        ui.allocate_ui(Vec2::new(cell_w, 22.0), |ui| {
                            ui.centered_and_justified(|ui| {
                                ui.label(RichText::new(wd).size(11.5).strong().color(p.muted));
                            });
                        });
                    }
                });

                let days = month_grid_days(month, app.config.week_starts_monday);
                let cell_h = ((avail.y - 44.0) / 6.0).clamp(64.0, 120.0);

                for week in days.chunks(7) {
                    ui.horizontal(|ui| {
                        for &day in week {
                            let in_month = day.month() == month.month();
                            let is_today = day == today;
                            let is_selected = day == app.main_selected_date;

                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                            if resp.clicked() {
                                app.main_selected_date = day;
                            }

                            let fill = if is_selected {
                                p.accent_soft
                            } else if resp.hovered() {
                                p.card_hover
                            } else if in_month {
                                p.card_bg
                            } else {
                                p.sidebar_bg
                            };
                            let stroke = if is_selected {
                                Stroke::new(1.4_f32, p.accent)
                            } else {
                                Stroke::new(1.0_f32, p.hairline)
                            };
                            ui.painter().rect(
                                rect.shrink(2.0),
                                CornerRadius::same(10),
                                fill,
                                stroke,
                                StrokeKind::Inside,
                            );

                            let num_center = rect.left_top() + Vec2::new(17.0, 16.0);
                            if is_today {
                                ui.painter().circle_filled(num_center, 10.0, p.accent);
                            }
                            ui.painter().text(
                                num_center,
                                egui::Align2::CENTER_CENTER,
                                day.day().to_string(),
                                egui::FontId::proportional(11.5),
                                if is_today {
                                    Color32::WHITE
                                } else if in_month {
                                    p.text
                                } else {
                                    p.muted
                                },
                            );

                            let mut y = rect.top() + 30.0;
                            let max_y = rect.bottom() - 16.0;
                            for ev in app
                                .cache
                                .events
                                .iter()
                                .filter(|e| {
                                    e.occurs_on(day)
                                        && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                                })
                                .take(2)
                            {
                                if y > max_y {
                                    break;
                                }
                                let col = parse_hex_color(&ev.color_hex);
                                let bar = Rect::from_min_size(
                                    Pos2::new(rect.left() + 6.0, y),
                                    Vec2::new(rect.width() - 12.0, 15.0),
                                );
                                ui.painter().rect_filled(
                                    bar,
                                    CornerRadius::same(4),
                                    Palette::with_alpha(col, 0.20),
                                );
                                ui.painter().rect_filled(
                                    Rect::from_min_size(bar.left_top(), Vec2::new(2.5, bar.height())),
                                    CornerRadius::same(2),
                                    col,
                                );
                                ui.painter().text(
                                    bar.left_center() + Vec2::new(6.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    truncate_chars(&ev.summary, 10),
                                    egui::FontId::proportional(10.0),
                                    p.text,
                                );
                                y += 17.0;
                            }

                            let day_tasks = app
                                .cache
                                .tasks
                                .iter()
                                .filter(|t| t.is_active() && t.due_date == Some(day))
                                .count();
                            if day_tasks > 0 && y <= max_y {
                                ui.painter().text(
                                    Pos2::new(rect.left() + 8.0, y + 6.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("• {} {}", day_tasks, i18n.pick("待办", "tasks")),
                                    egui::FontId::proportional(10.0),
                                    p.accent,
                                );
                            }
                        }
                    });
                }
            },
        );

        ui.add_space(12.0);

        // Right Selected Day Agenda Panel
        egui::Frame::NONE
            .fill(p.sidebar_bg)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(agenda_w - 32.0);
                ui.set_min_height((avail.y - 32.0).max(200.0));

                let sel = app.main_selected_date;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(sel.format("%Y-%m-%d").to_string())
                            .size(16.0)
                            .strong()
                            .color(p.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if surface_button(ui, Some(Icon::Plus), i18n.pick("日程", "Event"), true, p)
                            .clicked()
                        {
                            app.quick_add.manual_date = Some(sel);
                            app.open_quick_add(true);
                        }
                    });
                });
                ui.add_space(10.0);

                ui.label(
                    RichText::new(i18n.pick("Google 日历日程", "Calendar Events"))
                        .size(11.5)
                        .strong()
                        .color(p.muted),
                );
                ui.add_space(6.0);

                let day_events: Vec<_> = app
                    .cache
                    .events
                    .iter()
                    .filter(|e| {
                        e.occurs_on(sel) && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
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
                        let col = parse_hex_color(&ev.color_hex);
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.0_f32, p.hairline))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (bar, _) = ui.allocate_exact_size(
                                        Vec2::new(3.5, 32.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(bar, CornerRadius::same(2), col);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.label(
                                            RichText::new(&ev.summary)
                                                .strong()
                                                .size(13.0)
                                                .color(p.text),
                                        );
                                        let mut meta = ev.time_label();
                                        if let Some(loc) = &ev.location {
                                            if !loc.is_empty() {
                                                meta.push_str(&format!(" · {loc}"));
                                            }
                                        }
                                        ui.label(RichText::new(meta).size(11.0).color(p.muted));
                                    });
                                });
                            });
                        ui.add_space(5.0);
                    }
                }

                ui.add_space(12.0);
                paint_hairline(ui, p.hairline);
                ui.add_space(10.0);

                ui.label(
                    RichText::new(i18n.pick("当日 Google Tasks 待办", "Tasks Due"))
                        .size(11.5)
                        .strong()
                        .color(p.muted),
                );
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
                    for t in day_tasks {
                        ui.horizontal(|ui| {
                            let ring = priority_color(t.priority, p);
                            if circular_checkbox(ui, t.is_completed(), ring, p.accent, 18.0) {
                                app.toggle_task_complete(&t.id, 5);
                            }
                            let mut rt = RichText::new(&t.title).size(13.0);
                            if t.is_completed() {
                                rt = rt.strikethrough().color(p.muted);
                            }
                            ui.label(rt);
                        });
                    }
                }
            });
    });
}

fn render_task_detail_drawer(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let Some(mut draft) = app.edit_draft.take() else {
        return;
    };
    let mut keep_open = true;
    let mut save_clicked = false;
    let mut delete_clicked = false;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n.pick("任务详情", "Task Details"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, Icon::Close, 24.0, p.muted, p.card_hover, "").clicked() {
                keep_open = false;
            }
        });
    });
    ui.add_space(6.0);
    paint_hairline(ui, p.hairline);
    ui.add_space(10.0);

    ui.label(RichText::new(i18n.pick("标题", "Title")).size(11.5).color(p.muted));
    ui.add(egui::TextEdit::singleline(&mut draft.title).desired_width(f32::INFINITY));

    ui.add_space(8.0);
    ui.label(
        RichText::new(i18n.pick("截止日期 (YYYY-MM-DD)", "Due Date (YYYY-MM-DD)"))
            .size(11.5)
            .color(p.muted),
    );
    ui.add(egui::TextEdit::singleline(&mut draft.due_text).desired_width(f32::INFINITY));
    let today = Local::now().date_naive();
    ui.horizontal(|ui| {
        if ui.small_button(i18n.today()).clicked() {
            draft.due_text = today.format("%Y-%m-%d").to_string();
        }
        if ui.small_button(i18n.tomorrow()).clicked() {
            draft.due_text = (today + Duration::days(1)).format("%Y-%m-%d").to_string();
        }
        if ui.small_button("+7d").clicked() {
            draft.due_text = (today + Duration::days(7)).format("%Y-%m-%d").to_string();
        }
        if ui.small_button(i18n.pick("清除", "Clear")).clicked() {
            draft.due_text.clear();
        }
    });

    ui.add_space(8.0);
    ui.label(
        RichText::new(i18n.pick("提醒时间 (HH:MM，存入备注)", "Reminder Time (HH:MM)"))
            .size(11.5)
            .color(p.muted),
    );
    ui.add(egui::TextEdit::singleline(&mut draft.time_text).desired_width(f32::INFINITY));

    ui.add_space(8.0);
    ui.label(RichText::new(i18n.pick("优先级", "Priority")).size(11.5).color(p.muted));
    ui.horizontal(|ui| {
        for prio in TaskPriority::ALL.iter().copied() {
            if ui
                .selectable_label(draft.priority == prio, i18n.priority_label(prio))
                .clicked()
            {
                draft.priority = prio;
            }
        }
    });

    ui.add_space(8.0);
    ui.label(RichText::new(i18n.pick("备注", "Notes")).size(11.5).color(p.muted));
    ui.add(
        egui::TextEdit::multiline(&mut draft.notes)
            .desired_rows(5)
            .desired_width(f32::INFINITY),
    );

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if accent_button(ui, Some(Icon::Check), i18n.pick("保存更改", "Save"), p).clicked() {
            save_clicked = true;
        }
        if icon_button(
            ui,
            Icon::Trash,
            32.0,
            p.danger,
            Palette::with_alpha(p.danger, 0.14),
            i18n.pick("删除任务", "Delete task"),
        )
        .clicked()
        {
            delete_clicked = true;
        }
    });

    if save_clicked {
        let parsed_date = if draft.due_text.trim().is_empty() {
            None
        } else {
            NaiveDate::parse_from_str(draft.due_text.trim(), "%Y-%m-%d").ok()
        };
        let parsed_time = if draft.time_text.trim().is_empty() {
            None
        } else {
            NaiveTime::parse_from_str(draft.time_text.trim(), "%H:%M").ok()
        };
        let notes = if draft.notes.trim().is_empty() {
            None
        } else {
            Some(draft.notes.clone())
        };
        app.cache.update_task(
            &draft.task_id,
            draft.title.trim().to_string(),
            notes,
            parsed_date,
            parsed_time,
            draft.priority,
            true,
        );
        app.save_cache();
        app.trigger_sync();
        keep_open = false;
    } else if delete_clicked {
        app.cache.delete_task(&draft.task_id, true);
        app.save_cache();
        app.trigger_sync();
        keep_open = false;
    }

    if keep_open {
        app.edit_draft = Some(draft);
    }
}

impl TaskEditDraft {
    pub fn from_task(t: &TaskItem) -> Self {
        Self {
            task_id: t.id.clone(),
            title: t.title.clone(),
            notes: t.notes.clone().unwrap_or_default(),
            due_text: t
                .due_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            time_text: t
                .reminder_time
                .map(|tm| tm.format("%H:%M").to_string())
                .unwrap_or_default(),
            priority: t.priority,
        }
    }
}

pub fn priority_color(prio: TaskPriority, p: Palette) -> Color32 {
    match prio {
        TaskPriority::High => p.danger,
        TaskPriority::Medium => p.warning,
        TaskPriority::Low => p.muted,
    }
}

pub fn shift_month(first_of_month: NaiveDate, delta_months: i32) -> NaiveDate {
    let total = first_of_month.year() * 12 + (first_of_month.month() as i32 - 1) + delta_months;
    let y = total.div_euclid(12);
    let m = (total.rem_euclid(12) + 1) as u32;
    NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(first_of_month)
}

pub fn month_grid_days(first_of_month: NaiveDate, monday_first: bool) -> Vec<NaiveDate> {
    let first = NaiveDate::from_ymd_opt(first_of_month.year(), first_of_month.month(), 1)
        .unwrap_or(first_of_month);
    let lead = if monday_first {
        first.weekday().num_days_from_monday() as i64
    } else {
        first.weekday().num_days_from_sunday() as i64
    };
    let start = first - Duration::days(lead);
    (0..42).map(|i| start + Duration::days(i)).collect()
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
