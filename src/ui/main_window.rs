use crate::model::{
    CalendarEvent, CalendarLayoutMode, MainTab, SidebarFilter, SyncStatus, TaskItem, TaskPriority,
    TaskQuadrant,
};
use crate::nlp::parse_quick_add;
use crate::platform;
use crate::storage::strip_metadata_from_notes;
use crate::theme::{parse_hex_color, Palette};
use crate::ui::components::{
    accent_button, circular_checkbox, empty_state_card, icon_button, section_group_header,
    segmented_tabs, sidebar_row, sidebar_row_resp, soft_badge, surface_button,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::quadrant_widget::quadrant_color;
use crate::ui::{DeskDoApp, EventEditDraft, TaskEditDraft};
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
        .default_width(232.0)
        .min_width(196.0)
        .max_width(290.0)
        .frame(
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .inner_margin(Margin::symmetric(14, 16))
                .stroke(Stroke::new(1.0_f32, p.hairline)),
        )
        .show(ctx, |ui| {
            // Brand header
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
                        i18n.pick("本地离线模式", "Local Offline Mode")
                    };
                    ui.add(egui::Label::new(RichText::new(sub).size(11.0).color(p.muted)).truncate());
                });
            });

            ui.add_space(14.0);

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

            ui.spacing_mut().item_spacing.y = 2.5;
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

            ui.add_space(12.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(10.0);

            ui.label(
                RichText::new(i18n.lists_header())
                    .size(11.0)
                    .strong()
                    .color(p.muted),
            );
            ui.add_space(4.0);

            let lists_max_h = (ui.available_height() - 196.0).clamp(72.0, 220.0);
            egui::ScrollArea::vertical()
                .id_salt("sidebar_lists_scroll")
                .max_height(lists_max_h)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.5;
                    let lists = app.cache.task_lists.clone();
                    let can_delete_list = lists.len() > 1;
                    for list in lists {
                        let is_renaming = app
                            .rename_list_target
                            .as_ref()
                            .is_some_and(|(rid, _)| rid == &list.id);
                        if is_renaming {
                            let mut commit_rename = false;
                            let mut cancel_rename = false;
                            if let Some((_, ref mut draft_name)) = app.rename_list_target {
                                egui::Frame::NONE
                                    .fill(p.input_bg)
                                    .stroke(Stroke::new(1.2_f32, p.accent))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(7, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let r = ui.add(
                                                egui::TextEdit::singleline(draft_name)
                                                    .frame(false)
                                                    .desired_width((ui.available_width() - 44.0).max(60.0)),
                                            );
                                            if (r.lost_focus() || r.has_focus())
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                            {
                                                commit_rename = true;
                                            }
                                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                                cancel_rename = true;
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::Check,
                                                18.0,
                                                p.success,
                                                p.card_hover,
                                                i18n.pick("保存", "Save"),
                                            )
                                            .clicked()
                                            {
                                                commit_rename = true;
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::Close,
                                                18.0,
                                                p.muted,
                                                p.card_hover,
                                                i18n.pick("取消", "Cancel"),
                                            )
                                            .clicked()
                                            {
                                                cancel_rename = true;
                                            }
                                        });
                                    });
                            }
                            if commit_rename {
                                if let Some((rid, new_name)) = app.rename_list_target.take() {
                                    if app.cache.rename_task_list(
                                        &rid,
                                        new_name,
                                        platform::has_saved_tokens(),
                                    ) {
                                        app.save_cache();
                                        app.trigger_sync();
                                    }
                                }
                            } else if cancel_rename {
                                app.rename_list_target = None;
                            }
                            continue;
                        }

                        let cnt = app
                            .cache
                            .tasks
                            .iter()
                            .filter(|t| t.is_active() && t.list_id == list.id)
                            .count();
                        let selected = app.sidebar_filter == SidebarFilter::List(list.id.clone());
                        let row_resp = sidebar_row_resp(
                            ui,
                            Icon::List,
                            &list.title,
                            cnt,
                            selected,
                            p.muted,
                            p.muted,
                            p,
                        );
                        if row_resp.clicked() {
                            app.sidebar_filter = SidebarFilter::List(list.id.clone());
                        }
                        row_resp.context_menu(|ui| {
                            if ui
                                .button(i18n.pick("重命名清单", "Rename List"))
                                .clicked()
                            {
                                app.rename_list_target =
                                    Some((list.id.clone(), list.title.clone()));
                                ui.close_menu();
                            }
                            ui.add_enabled_ui(can_delete_list, |ui| {
                                if ui
                                    .button(
                                        RichText::new(i18n.pick("删除清单", "Delete List"))
                                            .color(p.danger),
                                    )
                                    .clicked()
                                {
                                    if app
                                        .cache
                                        .delete_task_list(&list.id, platform::has_saved_tokens())
                                    {
                                        if app.sidebar_filter == SidebarFilter::List(list.id.clone())
                                        {
                                            app.sidebar_filter = SidebarFilter::Today;
                                        }
                                        app.save_cache();
                                        app.trigger_sync();
                                    }
                                    ui.close_menu();
                                }
                            });
                        });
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
                                .desired_width(ui.available_width() - 24.0)
                                .hint_text(i18n.pick("新建清单...", "New list...")),
                        );
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let add_click = icon_button(
                            ui,
                            Icon::Plus,
                            20.0,
                            p.accent,
                            p.accent_soft,
                            i18n.pick("添加清单", "Add list"),
                        )
                        .clicked();
                        if (add_click || enter) && !app.new_list_name.trim().is_empty() {
                            let title = app.new_list_name.trim().to_string();
                            app.new_list_name.clear();
                            let list = app
                                .cache
                                .add_task_list(title, platform::has_saved_tokens());
                            app.sidebar_filter = SidebarFilter::List(list.id);
                            app.save_cache();
                            app.trigger_sync();
                        }
                    });
                });

            // Footer controls: dual Desktop Widgets + Settings + Clean Quit
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if icon_button(
                        ui,
                        Icon::Settings,
                        30.0,
                        p.text_secondary,
                        p.card_hover,
                        i18n.settings(),
                    )
                    .clicked()
                    {
                        app.show_settings = true;
                    }
                    let cal_w_col = if app.config.widget.enabled {
                        p.accent
                    } else {
                        p.muted
                    };
                    if icon_button(
                        ui,
                        Icon::Pin,
                        30.0,
                        cal_w_col,
                        p.card_hover,
                        i18n.pick("显示/隐藏日历桌面插件", "Toggle Calendar Desktop Widget"),
                    )
                    .clicked()
                    {
                        app.config.widget.enabled = !app.config.widget.enabled;
                        app.widget_style_applied = false;
                        app.save_config();
                    }
                    let quad_w_col = if app.config.quadrant_widget.enabled {
                        p.accent
                    } else {
                        p.muted
                    };
                    if icon_button(
                        ui,
                        Icon::Matrix,
                        30.0,
                        quad_w_col,
                        p.card_hover,
                        i18n.pick("显示/隐藏四象限桌面插件", "Toggle Quadrant Desktop Widget"),
                    )
                    .clicked()
                    {
                        app.config.quadrant_widget.enabled = !app.config.quadrant_widget.enabled;
                        app.quadrant_widget_style_applied = false;
                        app.save_config();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Power,
                            30.0,
                            p.danger,
                            Palette::with_alpha(p.danger, 0.14),
                            i18n.pick("彻底退出 DeskDo", "Quit DeskDo"),
                        )
                        .clicked()
                        {
                            app.quit_cleanly();
                        }
                    });
                });
                ui.add_space(6.0);
                render_sync_badge(ui, app, p);
                ui.add_space(8.0);

                // ── Sidebar Pomodoro Focus Card (compact, never stretches!) ──
                let pomo_col = if app.pomodoro.running {
                    if app.pomodoro.is_break {
                        p.success
                    } else {
                        p.danger
                    }
                } else {
                    p.accent
                };
                let card_h = if app.pomodoro.task_title.is_some() {
                    76.0
                } else {
                    60.0
                };
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), card_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        egui::Frame::NONE
                            .fill(if app.pomodoro.running {
                                Palette::with_alpha(pomo_col, 0.13)
                            } else {
                                p.card_bg
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if app.pomodoro.running {
                                    Palette::with_alpha(pomo_col, 0.45)
                                } else {
                                    p.hairline
                                },
                            ))
                            .corner_radius(CornerRadius::same(11))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.horizontal(|ui| {
                                    let state_lbl = if app.pomodoro.is_break {
                                        i18n.pick("番茄休息", "Break")
                                    } else if app.pomodoro.running {
                                        i18n.pick("专注中", "Focusing")
                                    } else {
                                        i18n.pick("番茄专注", "Pomodoro")
                                    };
                                    ui.label(
                                        RichText::new(state_lbl)
                                            .size(11.0)
                                            .strong()
                                            .color(if app.pomodoro.running {
                                                pomo_col
                                            } else {
                                                p.muted
                                            }),
                                    );
                                    if app.pomodoro.completed_sessions > 0 {
                                        ui.label(
                                            RichText::new(format!(
                                                "×{}",
                                                app.pomodoro.completed_sessions
                                            ))
                                            .size(10.5)
                                            .color(p.muted),
                                        );
                                    }
                                });

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(app.pomodoro.formatted())
                                            .size(18.0)
                                            .strong()
                                            .color(if app.pomodoro.running {
                                                pomo_col
                                            } else {
                                                p.text
                                            }),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            if icon_button(
                                                ui,
                                                Icon::Sync,
                                                24.0,
                                                p.muted,
                                                p.card_hover,
                                                i18n.pick("重置番茄钟", "Reset timer"),
                                            )
                                            .clicked()
                                            {
                                                app.pomodoro.reset();
                                            }
                                            if icon_button(
                                                ui,
                                                if app.pomodoro.running {
                                                    Icon::Pause
                                                } else {
                                                    Icon::Play
                                                },
                                                24.0,
                                                pomo_col,
                                                Palette::with_alpha(pomo_col, 0.16),
                                                if app.pomodoro.running {
                                                    i18n.pick("暂停专注", "Pause")
                                                } else {
                                                    i18n.pick("开始专注", "Start focus")
                                                },
                                            )
                                            .clicked()
                                            {
                                                app.pomodoro.toggle();
                                            }
                                        },
                                    );
                                });

                                if let Some(ref focused_title) = app.pomodoro.task_title {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(focused_title)
                                                .size(10.5)
                                                .color(p.text_secondary),
                                        )
                                        .truncate(),
                                    );
                                }
                            });
                    },
                );
            });
        });

    // ── Optional Right Detail Drawer (Task OR Calendar Event) ──
    if app.edit_draft.is_some() || app.event_edit_draft.is_some() {
        egui::SidePanel::right("deskdo_detail_drawer")
            .resizable(true)
            .default_width(312.0)
            .min_width(256.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .inner_margin(Margin::same(18))
                    .stroke(Stroke::new(1.0_f32, p.hairline)),
            )
            .show(ctx, |ui| {
                if app.edit_draft.is_some() {
                    render_task_detail_drawer(app, ui, p);
                } else if app.event_edit_draft.is_some() {
                    render_event_detail_drawer(app, ui, p);
                }
            });
    }

    // ── Central Workspace Panel ──
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(22, 16)),
        )
        .show(ctx, |ui| {
            // Top Toolbar: 4 Views + Search + Daily Export + Sync + Quick Add
            // Automatically splits into 2 spacious rows when Task Detail drawer narrows the workspace!
            let compact_toolbar = ui.available_width() < 630.0;
            ui.horizontal(|ui| {
                segmented_tabs(
                    ui,
                    &[
                        (MainTab::List, Icon::List, i18n.tab_list()),
                        (MainTab::Matrix, Icon::Matrix, i18n.tab_matrix()),
                        (MainTab::Board, Icon::Board, i18n.tab_board()),
                        (MainTab::Calendar, Icon::Calendar, i18n.tab_calendar()),
                    ],
                    &mut app.active_tab,
                    p,
                );

                if !compact_toolbar {
                    ui.add_space(6.0);
                    render_toolbar_search(app, ui, p, 145.0);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if accent_button(ui, Some(Icon::Plus), i18n.quick_add(), p).clicked() {
                        app.open_quick_add(app.active_tab == MainTab::Calendar);
                    }

                    if !compact_toolbar {
                        render_toolbar_utility_icons(app, ctx, ui, p, today);
                    }
                });
            });

            if compact_toolbar {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let search_w = (ui.available_width() - 120.0).max(120.0);
                    render_toolbar_search(app, ui, p, search_w);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        render_toolbar_utility_icons(app, ctx, ui, p, today);
                    });
                });
            }

            ui.add_space(12.0);

            // Compact Demo Banner with 1-Click Local Mode OR Connect Google
            if app.cache.is_demo_data {
                egui::Frame::NONE
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.30)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let banner_text = i18n.pick(
                            "当前展示示例数据：可直接清空示例在本地离线使用，或连接 Google 同步。",
                            "Showing sample data: clear samples for Local Offline Mode, or connect Google.",
                        );
                        if compact_toolbar {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(banner_text)
                                            .size(12.0)
                                            .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("清空示例，纯本地使用", "Use Locally (Clear Demo)"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.switch_to_local_mode();
                                    }
                                    if accent_button(
                                        ui,
                                        None,
                                        i18n.pick("连接 Google 账号", "Connect Google"),
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.connect_google_one_click();
                                    }
                                });
                            });
                        } else {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(banner_text)
                                            .size(12.0)
                                            .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if accent_button(
                                            ui,
                                            None,
                                            i18n.pick("连接 Google 账号", "Connect Google"),
                                            p,
                                        )
                                        .clicked()
                                        {
                                            app.connect_google_one_click();
                                        }
                                        if surface_button(
                                            ui,
                                            None,
                                            i18n.pick(
                                                "清空示例，纯本地使用",
                                                "Use Locally (Clear Demo)",
                                            ),
                                            true,
                                            p,
                                        )
                                        .clicked()
                                        {
                                            app.switch_to_local_mode();
                                        }
                                    },
                                );
                            });
                        }
                    });
                ui.add_space(10.0);
            }

            // Persistent Sync Error / Offline diagnostic banner (never silently disappears!)
            let sync_err_opt = match &app.sync_status {
                SyncStatus::Error(m) => Some((true, m.clone())),
                SyncStatus::Offline(m) => Some((false, m.clone())),
                _ => None,
            };
            if let Some((is_err, err_msg)) = sync_err_opt {
                let border_col = if is_err { p.danger } else { p.warning };
                egui::Frame::NONE
                    .fill(Palette::with_alpha(border_col, 0.12))
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(border_col, 0.55)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 5.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{}：{}",
                                        if is_err {
                                            i18n.pick("同步失败", "Sync Failed")
                                        } else {
                                            i18n.pick("网络连接异常", "Network Offline")
                                        },
                                        err_msg
                                    ))
                                    .size(12.0)
                                    .color(p.text),
                                )
                                .wrap(),
                            );
                            ui.horizontal_wrapped(|ui| {
                                if surface_button(
                                    ui,
                                    Some(Icon::Sync),
                                    i18n.pick("重试同步", "Retry Sync"),
                                    true,
                                    p,
                                )
                                .clicked()
                                {
                                    app.trigger_sync();
                                }
                                if surface_button(
                                    ui,
                                    Some(Icon::Settings),
                                    i18n.pick("代理与账号设置", "Proxy & Account Settings"),
                                    true,
                                    p,
                                )
                                .clicked()
                                {
                                    app.show_settings = true;
                                }
                                if ui
                                    .small_button(i18n.pick("复制错误详情", "Copy Error"))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(err_msg.clone());
                                    app.set_banner(i18n.pick("已复制错误详情", "Error copied"));
                                }
                                if ui.small_button(i18n.pick("关闭提示", "Dismiss")).clicked() {
                                    app.sync_status = SyncStatus::Idle;
                                }
                            });
                        });
                    });
                ui.add_space(8.0);
            }

            if let Some((banner, _)) = &app.status_banner.clone() {
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.50)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(banner).size(12.0).color(p.text)).wrap(),
                        );
                    });
                ui.add_space(8.0);
            }

            if let Some(undo) = app.pending_undo.clone() {
                let secs_left = (undo.expires_at - Utc::now()).num_seconds().max(0);
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.success, 0.55)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::Check, p.success);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{}「{}」 ({}s)",
                                        i18n.pick("已完成", "Completed"),
                                        undo.task_title,
                                        secs_left
                                    ))
                                    .size(12.5),
                                )
                                .wrap(),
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
                MainTab::Matrix => render_matrix_view(app, ui, p, today),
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
    let overdue_in_today: Vec<TaskItem> = if app.sidebar_filter == SidebarFilter::Today {
        let q = app.search_query.trim().to_lowercase();
        app.cache
            .sorted_tasks(|t| {
                t.is_overdue(today)
                    && (q.is_empty()
                        || t.title.to_lowercase().contains(&q)
                        || t.notes
                            .as_deref()
                            .is_some_and(|n| n.to_lowercase().contains(&q)))
            })
            .into_iter()
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    // Hide subtasks from top-level if their parent is also visible in this view
    let mut visible_ids: std::collections::HashSet<&str> =
        items.iter().map(|t| t.id.as_str()).collect();
    for t in &overdue_in_today {
        visible_ids.insert(t.id.as_str());
    }
    let top_items: Vec<TaskItem> = items
        .iter()
        .filter(|t| {
            t.parent_id
                .as_deref()
                .is_none_or(|pid| !visible_ids.contains(pid))
        })
        .cloned()
        .collect();
    let top_overdue: Vec<TaskItem> = overdue_in_today
        .iter()
        .filter(|t| {
            t.parent_id
                .as_deref()
                .is_none_or(|pid| !visible_ids.contains(pid))
        })
        .cloned()
        .collect();
    let total_visible = top_items.len() + top_overdue.len();

    // Editorial Header
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(&heading).size(23.0).strong().color(p.text));
            let subtitle = if i18n.is_zh() {
                format!("{}月{}日 · 共 {} 项", today.month(), today.day(), total_visible)
            } else {
                format!("{} · {} tasks", today.format("%b %d"), total_visible)
            };
            ui.label(RichText::new(subtitle).size(12.0).color(p.muted));
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.sidebar_filter != SidebarFilter::Archive
                && ui
                    .checkbox(
                        &mut app.config.show_completed_tasks,
                        RichText::new(i18n.pick("显示已完成", "Show completed"))
                            .size(12.0)
                            .color(p.muted),
                    )
                    .changed()
            {
                app.save_config();
            }
        });
    });

    ui.add_space(10.0);

    // Inline Quick-Add Bar inside List View (Linear / Things 3 frictionless capture)
    if app.sidebar_filter != SidebarFilter::Archive {
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.hairline))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (pr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(ui.painter(), pr, Icon::Plus, p.accent);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.inline_list_quick_add)
                            .frame(false)
                            .desired_width(ui.available_width() - 62.0)
                            .hint_text(i18n.pick(
                                "添加任务（支持自然语言，如：明天下午3点开会 #工作 !高）...",
                                "Add a task (e.g. Review docs tomorrow at 3pm #Work !high)...",
                            )),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let clicked = ui
                        .add(
                            egui::Button::new(
                                RichText::new(i18n.pick("添加", "Add"))
                                    .size(12.0)
                                    .color(p.accent)
                                    .strong(),
                            )
                            .fill(p.accent_soft)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(7)),
                        )
                        .clicked();
                    if (enter || clicked) && !app.inline_list_quick_add.trim().is_empty() {
                        let raw = app.inline_list_quick_add.trim().to_string();
                        app.inline_list_quick_add.clear();
                        let parsed = parse_quick_add(&raw, today);
                        let default_date = match &app.sidebar_filter {
                            SidebarFilter::Today => Some(today),
                            SidebarFilter::Tomorrow => Some(today + Duration::days(1)),
                            _ => None,
                        };
                        let list_id = if let Some(hint) = &parsed.list_hint {
                            let low = hint.to_lowercase();
                            app.cache
                                .task_lists
                                .iter()
                                .find(|l| l.title.to_lowercase().contains(&low))
                                .map(|l| l.id.clone())
                                .unwrap_or_else(|| app.cache.ensure_default_list())
                        } else if let SidebarFilter::List(id) = &app.sidebar_filter {
                            id.clone()
                        } else {
                            app.cache.ensure_default_list()
                        };
                        app.cache.add_task(
                            list_id,
                            parsed.clean_title,
                            None,
                            parsed.due_date.or(default_date),
                            parsed.time,
                            parsed.priority.unwrap_or(TaskPriority::Medium),
                            None,
                            platform::has_saved_tokens(),
                        );
                        app.save_cache();
                        app.trigger_sync();
                    }
                });
            });
        ui.add_space(10.0);
    }

    if total_visible == 0 {
        empty_state_card(
            ui,
            Icon::Check,
            i18n.pick("一切井井有条", "All clear here"),
            i18n.pick(
                "在上方直接输入自然语言，或按 Ctrl+N 快速记下一条任务",
                "Type in the bar above or press Ctrl+N to capture a new task.",
            ),
            p,
        );
        return;
    }

    let is_archive = app.sidebar_filter == SidebarFilter::Archive;
    egui::ScrollArea::vertical()
        .id_salt("main_task_list_scroll")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if !top_overdue.is_empty() {
                section_group_header(ui, i18n.overdue(), top_overdue.len(), p.danger, p);
                ui.add_space(2.0);
                for task in top_overdue {
                    render_task_card(app, ui, &task, is_archive, p, today);
                }
                if !top_items.is_empty() {
                    ui.add_space(10.0);
                    section_group_header(ui, i18n.today(), top_items.len(), p.accent, p);
                    ui.add_space(2.0);
                }
            }
            for task in top_items {
                render_task_card(app, ui, &task, is_archive, p, today);
            }
        });
}

fn render_task_card(
    app: &mut DeskDoApp,
    ui: &mut egui::Ui,
    task: &TaskItem,
    is_archive: bool,
    p: Palette,
    today: NaiveDate,
) {
    let i18n = app.i18n();
    let list_name = app
        .cache
        .task_lists
        .iter()
        .find(|l| l.id == task.list_id)
        .map(|l| l.title.clone())
        .unwrap_or_default();

    let subtasks: Vec<TaskItem> = if is_archive {
        Vec::new()
    } else {
        app.cache
            .subtasks_of(&task.id)
            .into_iter()
            .cloned()
            .collect()
    };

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
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let card_hovered = ui.ui_contains_pointer();

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if is_archive {
                    if surface_button(ui, None, i18n.pick("恢复", "Restore"), true, p).clicked() {
                        app.cache
                            .restore_task(&task.id, platform::has_saved_tokens());
                        app.save_cache();
                        app.trigger_sync();
                    }
                } else {
                    let ring = priority_color(task.priority, p);
                    if circular_checkbox(ui, task.is_completed(), ring, p.accent, 20.0) {
                        app.toggle_task_complete(&task.id, 5);
                    }
                }

                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;

                    // Title row with right-aligned hover quick actions (no layout shift)
                    let row_w = ui.available_width();
                    let actions_w = if is_archive { 0.0 } else { 52.0 };
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.allocate_ui_with_layout(
                            Vec2::new((row_w - actions_w).max(80.0), 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                let mut title_rt = RichText::new(&task.title).size(13.5);
                                if task.is_completed() {
                                    title_rt = title_rt.strikethrough().color(p.muted);
                                } else {
                                    title_rt = title_rt.color(p.text);
                                }
                                let title_resp = ui.add(
                                    egui::Label::new(title_rt).wrap().sense(Sense::click()),
                                );
                                if title_resp.clicked() {
                                    app.edit_draft = Some(TaskEditDraft::from_task(task));
                                    app.event_edit_draft = None;
                                    app.subtask_input.clear();
                                }
                                if !is_archive {
                                    title_resp.context_menu(|ui| {
                                        if ui
                                            .button(i18n.pick(
                                                "开始 25 分钟番茄钟专注",
                                                "Start 25m Focus",
                                            ))
                                            .clicked()
                                        {
                                            app.pomodoro.focus_on_task(task.title.clone());
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(i18n.pick("推迟到明天", "Postpone to Tomorrow"))
                                            .clicked()
                                        {
                                            app.cache.update_task(
                                                &task.id,
                                                task.title.clone(),
                                                strip_metadata_from_notes(task.notes.as_deref()),
                                                Some(today + Duration::days(1)),
                                                task.reminder_time,
                                                task.priority,
                                                task.quadrant,
                                                platform::has_saved_tokens(),
                                            );
                                            app.save_cache();
                                            app.trigger_sync();
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        ui.menu_button(
                                            i18n.pick("移动到四象限", "Move to Quadrant"),
                                            |ui| {
                                                for target_q in TaskQuadrant::ALL.iter().copied() {
                                                    if ui
                                                        .selectable_label(
                                                            task.quadrant == target_q,
                                                            i18n.quadrant_title(target_q),
                                                        )
                                                        .clicked()
                                                    {
                                                        app.cache.set_task_quadrant(
                                                            &task.id,
                                                            target_q,
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
                                                        ui.close_menu();
                                                    }
                                                }
                                            },
                                        );
                                        if ui
                                            .button(
                                                RichText::new(i18n.pick("删除任务", "Delete"))
                                                    .color(p.danger),
                                            )
                                            .clicked()
                                        {
                                            app.cache.delete_task(
                                                &task.id,
                                                platform::has_saved_tokens(),
                                            );
                                            app.save_cache();
                                            app.trigger_sync();
                                            ui.close_menu();
                                        }
                                    });
                                }
                            },
                        );

                        if !is_archive && (card_hovered || selected) {
                            ui.allocate_ui_with_layout(
                                Vec2::new(actions_w, 22.0),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    if icon_button(
                                        ui,
                                        Icon::Trash,
                                        22.0,
                                        p.danger,
                                        Palette::with_alpha(p.danger, 0.14),
                                        i18n.pick("删除任务", "Delete task"),
                                    )
                                    .clicked()
                                    {
                                        app.cache
                                            .delete_task(&task.id, platform::has_saved_tokens());
                                        if app
                                            .edit_draft
                                            .as_ref()
                                            .is_some_and(|d| d.task_id == task.id)
                                        {
                                            app.edit_draft = None;
                                        }
                                        app.save_cache();
                                        app.trigger_sync();
                                    }
                                    if icon_button(
                                        ui,
                                        Icon::Play,
                                        22.0,
                                        p.accent,
                                        p.accent_soft,
                                        i18n.pick("番茄专注 25m", "Focus 25m"),
                                    )
                                    .clicked()
                                    {
                                        app.pomodoro.focus_on_task(task.title.clone());
                                    }
                                },
                            );
                        }
                    });

                    if let Some(clean_note) = strip_metadata_from_notes(task.notes.as_deref()) {
                        if let Some(excerpt) = clean_note.lines().find(|l| !l.trim().is_empty()) {
                            ui.add(
                                egui::Label::new(RichText::new(excerpt).size(11.5).color(p.muted))
                                    .wrap(),
                            );
                        }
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
                        if task.priority == TaskPriority::High {
                            soft_badge(
                                ui,
                                None,
                                i18n.priority_label(task.priority),
                                p.danger,
                            );
                        }
                        if !subtasks.is_empty() {
                            let done_cnt = subtasks.iter().filter(|s| s.is_completed()).count();
                            let sub_col = if done_cnt == subtasks.len() {
                                p.success
                            } else {
                                p.muted
                            };
                            soft_badge(
                                ui,
                                Some(Icon::Check),
                                &format!("{done_cnt}/{}", subtasks.len()),
                                sub_col,
                            );
                        }
                        if let Some(src) = &task.assignment_source {
                            soft_badge(ui, None, src, Color32::from_rgb(56, 189, 248));
                        }
                    });

                    // Nested subtasks directly underneath parent task
                    if !subtasks.is_empty() {
                        ui.add_space(3.0);
                        for sub in &subtasks {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                if circular_checkbox(
                                    ui,
                                    sub.is_completed(),
                                    p.muted,
                                    p.accent,
                                    15.0,
                                ) {
                                    app.toggle_task_complete(&sub.id, 5);
                                }
                                let mut srt = RichText::new(&sub.title).size(12.0);
                                if sub.is_completed() {
                                    srt = srt.strikethrough().color(p.muted);
                                } else {
                                    srt = srt.color(p.text_secondary);
                                }
                                if ui
                                    .add(egui::Label::new(srt).wrap().sense(Sense::click()))
                                    .clicked()
                                {
                                    app.edit_draft = Some(TaskEditDraft::from_task(sub));
                                    app.event_edit_draft = None;
                                    app.subtask_input.clear();
                                }
                            });
                        }
                    }
                });
            });
        });
    let _ = frame_resp;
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
            .size(12.0)
            .color(p.muted),
        );
    });
    ui.add_space(10.0);

    let all_items: Vec<TaskItem> = filtered_tasks(app, today)
        .into_iter()
        .filter(|t| t.is_active())
        .cloned()
        .collect();

    let col_h = (ui.available_height() - 6.0).max(240.0);

    ui.columns(3, |cols| {
        for (idx, priority) in TaskPriority::ALL.iter().copied().enumerate() {
            let col_ui = &mut cols[idx];
            let col_color = priority_color(priority, p);
            let col_items: Vec<&TaskItem> =
                all_items.iter().filter(|t| t.priority == priority).collect();

            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(13))
                .inner_margin(Margin::same(11))
                .show(col_ui, |ui| {
                    ui.set_min_height(col_h - 22.0);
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
                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .id_salt(("board_col", idx))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            for task in col_items {
                                egui::Frame::NONE
                                    .fill(p.card_bg)
                                    .stroke(Stroke::new(1.0_f32, p.hairline))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(11))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_top(|ui| {
                                            if circular_checkbox(
                                                ui,
                                                false,
                                                col_color,
                                                p.accent,
                                                18.0,
                                            ) {
                                                app.toggle_task_complete(&task.id, 5);
                                            }
                                            if ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(&task.title)
                                                            .size(13.0)
                                                            .color(p.text),
                                                    )
                                                    .wrap()
                                                    .sense(Sense::click()),
                                                )
                                                .clicked()
                                            {
                                                app.edit_draft =
                                                    Some(TaskEditDraft::from_task(task));
                                                app.event_edit_draft = None;
                                                app.subtask_input.clear();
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

/// Main workspace Four-Quadrant (Eisenhower Matrix) view synced with Google Tasks `[Q1]`..`[Q4]`.
fn render_matrix_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(i18n.pick("四象限待办矩阵", "Eisenhower Matrix"))
                    .size(22.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new(i18n.pick(
                    "按重要/紧急程度分配任务，分类标记自动通过 [Q1]~[Q4] 同步至 Google Tasks",
                    "Categorize tasks by urgency & importance — synced via [Q1]–[Q4] in Google Tasks",
                ))
                .size(12.0)
                .color(p.muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let lbl = if app.config.quadrant_widget.enabled {
                i18n.pick("隐藏四象限桌面插件", "Hide Quadrant Widget")
            } else {
                i18n.pick("开启四象限桌面插件", "Show Quadrant Widget")
            };
            if surface_button(ui, Some(Icon::Matrix), lbl, true, p).clicked() {
                app.config.quadrant_widget.enabled = !app.config.quadrant_widget.enabled;
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }
            ui.checkbox(
                &mut app.matrix_show_all_active,
                RichText::new(i18n.pick("显示全部活跃待办", "Show all active"))
                    .size(12.0)
                    .color(p.muted),
            );
        });
    });
    ui.add_space(10.0);

    let avail_h = (ui.available_height() - 12.0).max(300.0);
    let row_h = ((avail_h - 10.0) * 0.5).max(145.0);
    let rows = [
        [
            (0usize, TaskQuadrant::Q1UrgentImportant),
            (1usize, TaskQuadrant::Q2NotUrgentImportant),
        ],
        [
            (2usize, TaskQuadrant::Q3UrgentNotImportant),
            (3usize, TaskQuadrant::Q4Neither),
        ],
    ];

    for (ri, pair) in rows.iter().enumerate() {
        ui.columns(2, |cols| {
            for (ci, &(q_idx, q)) in pair.iter().enumerate() {
                let q_col = quadrant_color(q, p);
                let q_search = app.search_query.trim().to_lowercase();
                let items: Vec<TaskItem> = if app.matrix_show_all_active {
                    app.cache
                        .sorted_tasks(|t| {
                            t.is_active()
                                && t.quadrant == q
                                && (q_search.is_empty()
                                    || t.title.to_lowercase().contains(&q_search))
                        })
                        .into_iter()
                        .cloned()
                        .collect()
                } else {
                    filtered_tasks(app, today)
                        .into_iter()
                        .filter(|t| t.is_active() && t.quadrant == q)
                        .cloned()
                        .collect()
                };

                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(13))
                    .inner_margin(Margin::same(12))
                    .show(&mut cols[ci], |ui| {
                        ui.set_min_height(row_h - 24.0);
                        ui.set_max_height(row_h - 24.0);
                        ui.set_width(ui.available_width());

                        // Top accent line
                        let (bar, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 3.0),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(bar, CornerRadius::same(2), q_col);
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.quadrant_title(q))
                                    .size(13.5)
                                    .strong()
                                    .color(q_col),
                            );
                            ui.label(
                                RichText::new(format!("· {}", i18n.quadrant_subtitle(q)))
                                    .size(11.5)
                                    .color(p.muted),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                soft_badge(ui, None, &items.len().to_string(), q_col);
                            });
                        });
                        ui.add_space(6.0);

                        // Per-quadrant quick-add input
                        egui::Frame::NONE
                            .fill(p.input_bg)
                            .stroke(Stroke::new(1.0_f32, p.hairline))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let resp = ui.add(
                                        egui::TextEdit::singleline(
                                            &mut app.matrix_quick_inputs[q_idx],
                                        )
                                        .frame(false)
                                        .desired_width(ui.available_width() - 24.0)
                                        .hint_text(i18n.pick(
                                            "在此象限快速添加待办，回车保存...",
                                            "Quick-add task here, press Enter...",
                                        )),
                                    );
                                    let enter = (resp.lost_focus() || resp.has_focus())
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let add = icon_button(
                                        ui,
                                        Icon::Plus,
                                        19.0,
                                        q_col,
                                        Palette::with_alpha(q_col, 0.14),
                                        "",
                                    )
                                    .clicked();
                                    if (enter || add)
                                        && !app.matrix_quick_inputs[q_idx].trim().is_empty()
                                    {
                                        let raw = app.matrix_quick_inputs[q_idx].trim().to_string();
                                        app.matrix_quick_inputs[q_idx].clear();
                                        let parsed = parse_quick_add(&raw, today);
                                        let prio = parsed.priority.unwrap_or(match q {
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
                                            q,
                                            None,
                                            platform::has_saved_tokens(),
                                        );
                                        app.save_cache();
                                        app.trigger_sync();
                                    }
                                });
                            });
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical()
                            .id_salt(("matrix_tab_scroll", q_idx))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 5.0;
                                if items.is_empty() {
                                    ui.label(
                                        RichText::new(i18n.pick("当前象限暂无待办", "No tasks here"))
                                            .size(12.0)
                                            .color(p.muted),
                                    );
                                }
                                for task in items {
                                    let card_resp = egui::Frame::NONE
                                        .fill(p.card_bg)
                                        .stroke(Stroke::new(1.0_f32, p.hairline))
                                        .corner_radius(CornerRadius::same(9))
                                        .inner_margin(Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal_top(|ui| {
                                                if circular_checkbox(
                                                    ui,
                                                    false,
                                                    q_col,
                                                    p.accent,
                                                    18.0,
                                                ) {
                                                    app.toggle_task_complete(&task.id, 5);
                                                }
                                                ui.vertical(|ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    let title_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&task.title)
                                                                .size(13.0)
                                                                .color(p.text),
                                                        )
                                                        .wrap()
                                                        .sense(Sense::click()),
                                                    );
                                                    if title_resp.clicked() {
                                                        app.edit_draft =
                                                            Some(TaskEditDraft::from_task(&task));
                                                        app.event_edit_draft = None;
                                                        app.subtask_input.clear();
                                                    }
                                                    title_resp.context_menu(|ui| {
                                                        if ui
                                                            .button(i18n.pick(
                                                                "开始 25 分钟番茄钟专注",
                                                                "Start 25m Pomodoro Focus",
                                                            ))
                                                            .clicked()
                                                        {
                                                            app.pomodoro
                                                                .focus_on_task(task.title.clone());
                                                            ui.close_menu();
                                                        }
                                                        ui.separator();
                                                        for target_q in
                                                            TaskQuadrant::ALL.iter().copied()
                                                        {
                                                            if ui
                                                                .selectable_label(
                                                                    task.quadrant == target_q,
                                                                    i18n.quadrant_title(target_q),
                                                                )
                                                                .clicked()
                                                            {
                                                                app.cache.set_task_quadrant(
                                                                    &task.id,
                                                                    target_q,
                                                                    platform::has_saved_tokens(),
                                                                );
                                                                app.save_cache();
                                                                app.trigger_sync();
                                                                ui.close_menu();
                                                            }
                                                        }
                                                    });
                                                    if let Some(d) = task.due_date {
                                                        ui.label(
                                                            RichText::new(
                                                                d.format("%m-%d").to_string(),
                                                            )
                                                            .size(10.5)
                                                            .color(if task.is_overdue(today) {
                                                                p.danger
                                                            } else {
                                                                p.muted
                                                            }),
                                                        );
                                                    }
                                                });
                                            });
                                        })
                                        .response;
                                    let _ = card_resp;
                                }
                            });
                    });
            }
        });
        if ri == 0 {
            ui.add_space(8.0);
        }
    }
}

/// Seamless Month Grid + 7-Day Week View + Scrollable Wrapped Day Agenda.
fn render_calendar_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let month = app.main_calendar_month;

    ui.horizontal(|ui| {
        let header = if app.calendar_mode == CalendarLayoutMode::Week {
            let ws = week_start_date(app.main_selected_date, app.config.week_starts_monday);
            let we = ws + Duration::days(6);
            format!("{} – {}", ws.format("%m/%d"), we.format("%m/%d"))
        } else if i18n.is_zh() {
            format!("{}年 {:02}月", month.year(), month.month())
        } else {
            month.format("%B %Y").to_string()
        };
        ui.label(RichText::new(header).size(21.0).strong().color(p.text));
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
                        if app.calendar_mode == CalendarLayoutMode::Week {
                            app.main_selected_date -= Duration::days(7);
                            app.main_calendar_month = NaiveDate::from_ymd_opt(
                                app.main_selected_date.year(),
                                app.main_selected_date.month(),
                                1,
                            )
                            .unwrap_or(month);
                        } else {
                            app.main_calendar_month = shift_month(month, -1);
                        }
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
                        if app.calendar_mode == CalendarLayoutMode::Week {
                            app.main_selected_date += Duration::days(7);
                            app.main_calendar_month = NaiveDate::from_ymd_opt(
                                app.main_selected_date.year(),
                                app.main_selected_date.month(),
                                1,
                            )
                            .unwrap_or(month);
                        } else {
                            app.main_calendar_month = shift_month(month, 1);
                        }
                        app.trigger_sync();
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(150.0, 32.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    segmented_tabs(
                        ui,
                        &[
                            (
                                CalendarLayoutMode::Month,
                                Icon::Calendar,
                                i18n.pick("月视图", "Month"),
                            ),
                            (
                                CalendarLayoutMode::Week,
                                Icon::Board,
                                i18n.pick("周视图", "Week"),
                            ),
                        ],
                        &mut app.calendar_mode,
                        p,
                    );
                },
            );
        });
    });

    ui.add_space(10.0);

    if app.calendar_mode == CalendarLayoutMode::Week {
        render_week_calendar_view(app, ui, p, today);
        return;
    }

    let avail = ui.available_size();
    let agenda_w = (avail.x * 0.31).clamp(250.0, 310.0);
    let gap = 12.0;
    let grid_w = (avail.x - agenda_w - gap - 4.0).max(360.0);
    let grid_h = (avail.y - 6.0).max(320.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ── Left: Seamless Tight 7×6 Month Grid inside One Sleek Rounded Card ──
        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(13))
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_min_size(Vec2::new(grid_w, grid_h));
                    ui.set_max_size(Vec2::new(grid_w, grid_h));
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    let weekdays = i18n.weekdays_short(app.config.week_starts_monday);
                    let header_h = 28.0;
                    let cell_w = grid_w / 7.0;
                    let cell_h = ((grid_h - header_h) / 6.0).max(48.0);

                    // Weekday header row
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(Vec2::new(grid_w, header_h), Sense::hover());
                    ui.painter().rect_filled(
                        hdr_rect,
                        CornerRadius {
                            nw: 13,
                            ne: 13,
                            sw: 0,
                            se: 0,
                        },
                        p.sidebar_bg,
                    );
                    for (i, wd) in weekdays.iter().enumerate() {
                        let is_weekend = if app.config.week_starts_monday {
                            i >= 5
                        } else {
                            i == 0 || i == 6
                        };
                        let cx = hdr_rect.left() + (i as f32 + 0.5) * cell_w;
                        ui.painter().text(
                            Pos2::new(cx, hdr_rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            *wd,
                            egui::FontId::proportional(11.5),
                            if is_weekend { p.accent } else { p.muted },
                        );
                    }
                    ui.painter().line_segment(
                        [hdr_rect.left_bottom(), hdr_rect.right_bottom()],
                        Stroke::new(1.0_f32, p.hairline),
                    );

                    // 6×7 seamless day cells (ZERO outer margin gaps, 1px hairline grid dividers)
                    let days = month_grid_days(month, app.config.week_starts_monday);
                    for (row_idx, week) in days.chunks(7).enumerate() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::ZERO;
                            for (col_idx, &day) in week.iter().enumerate() {
                                let in_month = day.month() == month.month();
                                let is_today = day == today;
                                let is_selected = day == app.main_selected_date;

                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(cell_w, cell_h),
                                    Sense::click(),
                                );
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
                                    Palette::with_alpha(p.sidebar_bg, 0.72)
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
                                if is_selected {
                                    ui.painter().rect_stroke(
                                        rect.shrink(0.5),
                                        CornerRadius::same(4),
                                        Stroke::new(1.5_f32, p.accent),
                                        StrokeKind::Inside,
                                    );
                                }

                                let num_center = Pos2::new(rect.left() + 15.0, rect.top() + 13.0);
                                if is_today {
                                    ui.painter().circle_filled(num_center, 9.5, p.accent);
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
                                        Palette::with_alpha(p.muted, 0.50)
                                    },
                                );

                                let day_tasks = app
                                    .cache
                                    .tasks
                                    .iter()
                                    .filter(|t| t.is_active() && t.due_date == Some(day))
                                    .count();
                                if day_tasks > 0 {
                                    let badge = Rect::from_min_size(
                                        Pos2::new(rect.right() - 24.0, rect.top() + 5.0),
                                        Vec2::new(19.0, 14.0),
                                    );
                                    ui.painter().rect_filled(
                                        badge,
                                        CornerRadius::same(7),
                                        p.accent_soft,
                                    );
                                    ui.painter().text(
                                        badge.center(),
                                        egui::Align2::CENTER_CENTER,
                                        day_tasks.to_string(),
                                        egui::FontId::proportional(9.5),
                                        p.accent,
                                    );
                                }

                                let day_events: Vec<_> = app
                                    .cache
                                    .events
                                    .iter()
                                    .filter(|e| {
                                        e.occurs_on(day)
                                            && !app
                                                .config
                                                .hidden_calendar_ids
                                                .contains(&e.calendar_id)
                                    })
                                    .collect();

                                let chip_h = 15.0_f32;
                                let chip_gap = 2.0_f32;
                                let content_top = rect.top() + 26.0;
                                let avail_chips_h = (rect.bottom() - 4.0 - content_top).max(0.0);
                                let max_slots = ((avail_chips_h + chip_gap)
                                    / (chip_h + chip_gap))
                                    .floor() as usize;

                                let show_overflow = day_events.len() > max_slots && max_slots > 0;
                                let visible_count = if show_overflow {
                                    max_slots.saturating_sub(1)
                                } else {
                                    day_events.len().min(max_slots)
                                };

                                let mut y = content_top;
                                for ev in day_events.iter().take(visible_count) {
                                    let col = parse_hex_color(&ev.color_hex);
                                    let bar = Rect::from_min_size(
                                        Pos2::new(rect.left() + 4.0, y),
                                        Vec2::new((rect.width() - 8.0).max(16.0), chip_h),
                                    );
                                    ui.painter().rect_filled(
                                        bar,
                                        CornerRadius::same(4),
                                        Palette::with_alpha(col, 0.20),
                                    );
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(bar.left_top(), Vec2::new(2.5, chip_h)),
                                        CornerRadius::same(2),
                                        col,
                                    );
                                    let text_clip = Rect::from_min_max(
                                        Pos2::new(bar.left() + 5.0, bar.top()),
                                        Pos2::new(bar.right() - 3.0, bar.bottom()),
                                    );
                                    let clipped_painter = ui.painter().with_clip_rect(text_clip);
                                    clipped_painter.text(
                                        Pos2::new(text_clip.left(), bar.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &ev.summary,
                                        egui::FontId::proportional(10.0),
                                        p.text,
                                    );
                                    y += chip_h + chip_gap;
                                }

                                if show_overflow {
                                    let more = day_events.len() - visible_count;
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 6.0, y + 6.0),
                                        egui::Align2::LEFT_CENTER,
                                        format!("+{more} {}", i18n.pick("更多", "more")),
                                        egui::FontId::proportional(9.5),
                                        p.muted,
                                    );
                                }

                                if !day_events.is_empty() || day_tasks > 0 {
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
                                    if day_tasks > 0 {
                                        if !tip.is_empty() {
                                            tip.push('\n');
                                        }
                                        tip.push_str(&format!(
                                            "{}: {}",
                                            i18n.pick("到期任务", "Tasks due"),
                                            day_tasks
                                        ));
                                    }
                                    resp.on_hover_text(tip);
                                }
                            }
                        });
                    }
                });
            });

        // ── Right: Scrollable Day Agenda Panel with Proper Text Wrapping ──
        egui::Frame::NONE
            .fill(p.sidebar_bg)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(13))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    let inner_w = (agenda_w - 28.0).max(200.0);
                    ui.set_min_size(Vec2::new(inner_w, grid_h - 28.0));
                    ui.set_max_size(Vec2::new(inner_w, grid_h - 28.0));

                let sel = app.main_selected_date;
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(sel.format("%Y-%m-%d").to_string())
                                .size(15.5)
                                .strong()
                                .color(p.text),
                        );
                        let sub = if sel == today {
                            i18n.today()
                        } else if sel == today + Duration::days(1) {
                            i18n.tomorrow()
                        } else {
                            ""
                        };
                        if !sub.is_empty() {
                            ui.label(RichText::new(sub).size(11.0).color(p.accent));
                        }
                    });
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

                egui::ScrollArea::vertical()
                    .id_salt("calendar_agenda_scroll")
                    .show(ui, |ui| {
                        ui.set_width(inner_w);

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
                                e.occurs_on(sel)
                                    && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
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
                                let ev_selected = app
                                    .event_edit_draft
                                    .as_ref()
                                    .is_some_and(|d| d.event_id == ev.id);
                                egui::Frame::NONE
                                    .fill(if ev_selected { p.card_hover } else { p.card_bg })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if ev_selected { p.accent } else { p.hairline },
                                    ))
                                    .corner_radius(CornerRadius::same(10))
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
                                                let ev_resp = ui
                                                    .add(
                                                        egui::Label::new(
                                                            RichText::new(&ev.summary)
                                                                .strong()
                                                                .size(12.5)
                                                                .color(p.text),
                                                        )
                                                        .wrap()
                                                        .sense(Sense::click()),
                                                    )
                                                    .on_hover_text(i18n.pick(
                                                        "点击编辑或删除此日程",
                                                        "Click to edit or delete event",
                                                    ));
                                                if ev_resp.clicked() {
                                                    app.event_edit_draft =
                                                        Some(EventEditDraft::from_event(&ev));
                                                    app.edit_draft = None;
                                                }
                                                let mut meta = ev.time_label();
                                                if let Some(loc) = &ev.location {
                                                    if !loc.is_empty() {
                                                        meta.push_str(&format!(" · {loc}"));
                                                    }
                                                }
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(meta)
                                                            .size(11.0)
                                                            .color(p.muted),
                                                    )
                                                    .wrap(),
                                                );
                                                if let Some(desc) = &ev.description {
                                                    if !desc.trim().is_empty() {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(desc.trim())
                                                                    .size(11.0)
                                                                    .color(p.text_secondary),
                                                            )
                                                            .wrap(),
                                                        );
                                                    }
                                                }
                                            });
                                        });
                                    });
                                ui.add_space(5.0);
                            }
                        }

                        ui.add_space(10.0);
                        paint_hairline(ui, p.hairline);
                        ui.add_space(10.0);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n.pick("当日 Google Tasks 待办", "Tasks Due"))
                                    .size(11.5)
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
                                        app.quick_add.manual_date = Some(sel);
                                        app.open_quick_add(false);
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
                    });
                });
            });
    });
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
    let col_h = (ui.available_height() - 6.0).max(300.0);

    ui.columns(7, |cols| {
        for i in 0..7 {
            let day = start + Duration::days(i as i64);
            let is_today = day == today;
            let is_sel = day == app.main_selected_date;

            egui::Frame::NONE
                .fill(if is_sel { p.accent_soft } else { p.card_bg })
                .stroke(Stroke::new(
                    if is_sel { 1.4_f32 } else { 1.0_f32 },
                    if is_sel { p.accent } else { p.hairline },
                ))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(8))
                .show(&mut cols[i], |ui| {
                    ui.set_min_height(col_h - 16.0);
                    ui.set_max_height(col_h - 16.0);
                    ui.set_width(ui.available_width());

                    let hdr = ui
                        .horizontal(|ui| {
                            ui.label(RichText::new(weekdays[i]).size(11.0).color(p.muted));
                            let day_rt = RichText::new(format!("{}/{}", day.month(), day.day()))
                                .size(12.0)
                                .strong()
                                .color(if is_today { p.accent } else { p.text });
                            ui.label(day_rt);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    Icon::Plus,
                                    18.0,
                                    p.muted,
                                    p.card_hover,
                                    i18n.pick("为当天快速添加", "Quick-add for this day"),
                                )
                                .clicked()
                                {
                                    app.main_selected_date = day;
                                    app.quick_add.manual_date = Some(day);
                                    app.open_quick_add(false);
                                }
                            });
                        })
                        .response;
                    if hdr.interact(Sense::click()).clicked() {
                        app.main_selected_date = day;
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
                                .events
                                .iter()
                                .filter(|e| {
                                    e.occurs_on(day)
                                        && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
                                })
                                .cloned()
                                .collect();
                            for ev in day_events {
                                let col = parse_hex_color(&ev.color_hex);
                                let ev_selected = app
                                    .event_edit_draft
                                    .as_ref()
                                    .is_some_and(|d| d.event_id == ev.id);
                                egui::Frame::NONE
                                    .fill(Palette::with_alpha(col, if ev_selected { 0.28 } else { 0.16 }))
                                    .stroke(if ev_selected {
                                        Stroke::new(1.0_f32, col)
                                    } else {
                                        Stroke::NONE
                                    })
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::symmetric(7, 5))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let ev_resp = ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(&ev.summary)
                                                        .size(11.5)
                                                        .strong()
                                                        .color(p.text),
                                                )
                                                .wrap()
                                                .sense(Sense::click()),
                                            )
                                            .on_hover_text(i18n.pick(
                                                "点击编辑或删除此日程",
                                                "Click to edit or delete event",
                                            ));
                                        if ev_resp.clicked() {
                                            app.event_edit_draft =
                                                Some(EventEditDraft::from_event(&ev));
                                            app.edit_draft = None;
                                        }
                                        ui.label(
                                            RichText::new(ev.time_label()).size(10.0).color(col),
                                        );
                                    });
                                ui.add_space(4.0);
                            }

                            let day_tasks: Vec<_> = app
                                .cache
                                .tasks
                                .iter()
                                .filter(|t| t.is_due_on(day))
                                .cloned()
                                .collect();
                            for t in day_tasks {
                                ui.horizontal_top(|ui| {
                                    let ring = quadrant_color(t.quadrant, p);
                                    if circular_checkbox(ui, t.is_completed(), ring, p.accent, 15.0) {
                                        app.toggle_task_complete(&t.id, 5);
                                    }
                                    let mut rt = RichText::new(&t.title).size(11.5);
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
                                ui.add_space(3.0);
                            }
                        });
                });
        }
    });
}

fn render_toolbar_utility_icons(
    app: &mut DeskDoApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: Palette,
    today: NaiveDate,
) {
    let i18n = app.i18n();
    let can_sync = app.sync_status != SyncStatus::Syncing;
    if icon_button(
        ui,
        Icon::Sync,
        30.0,
        if can_sync { p.text_secondary } else { p.muted },
        p.card_hover,
        i18n.sync_now(),
    )
    .clicked()
        && can_sync
    {
        if platform::has_saved_tokens() {
            app.trigger_sync();
        } else {
            app.connect_google_one_click();
        }
    }

    if icon_button(
        ui,
        Icon::Copy,
        30.0,
        p.text_secondary,
        p.card_hover,
        i18n.pick("复制今日 Markdown 日报", "Copy Today's Markdown Summary"),
    )
    .clicked()
    {
        let md = app.cache.export_today_markdown(today, i18n.is_zh());
        ctx.copy_text(md);
        let msg = i18n
            .pick(
                "已复制今日日程与待办 Markdown 日报到剪贴板",
                "Copied today's Markdown summary to clipboard",
            )
            .to_string();
        app.set_banner(msg);
    }
}

fn render_toolbar_search(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, width: f32) {
    let i18n = app.i18n();
    egui::Frame::NONE
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (sr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                paint_icon(ui.painter(), sr, Icon::Search, p.muted);
                let search_edit = ui.add(
                    egui::TextEdit::singleline(&mut app.search_query)
                        .frame(false)
                        .desired_width(width)
                        .hint_text(i18n.pick("搜索...", "Search...")),
                );
                if app.focus_search_requested {
                    search_edit.request_focus();
                    app.focus_search_requested = false;
                }
                if !app.search_query.is_empty()
                    && icon_button(ui, Icon::Close, 18.0, p.muted, p.card_hover, "").clicked()
                {
                    app.search_query.clear();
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
            if icon_button(
                ui,
                Icon::Play,
                24.0,
                p.accent,
                p.accent_soft,
                i18n.pick("开始 25 分钟番茄钟专注此任务", "Focus 25m on this task"),
            )
            .clicked()
            {
                app.pomodoro.focus_on_task(draft.title.clone());
            }
        });
    });
    ui.add_space(6.0);
    paint_hairline(ui, p.hairline);
    ui.add_space(10.0);

    egui::ScrollArea::vertical()
        .id_salt("deskdo_task_detail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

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
            ui.horizontal_wrapped(|ui| {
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
            ui.label(
                RichText::new(i18n.pick("四象限（同步 Google Tasks）", "Quadrant (Syncs to Google)"))
                    .size(11.5)
                    .color(p.muted),
            );
            ui.horizontal_wrapped(|ui| {
                for q in TaskQuadrant::ALL.iter().copied() {
                    if ui.selectable_label(draft.quadrant == q, q.code()).clicked() {
                        draft.quadrant = q;
                    }
                }
            });

            ui.add_space(8.0);
            ui.label(RichText::new(i18n.pick("优先级", "Priority")).size(11.5).color(p.muted));
            ui.horizontal_wrapped(|ui| {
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
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );

            // ── Subtasks Section (Google Tasks parent_id support) ──
            ui.add_space(10.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(8.0);
            let subtasks: Vec<TaskItem> = app
                .cache
                .subtasks_of(&draft.task_id)
                .into_iter()
                .cloned()
                .collect();
            let done_sub = subtasks.iter().filter(|s| s.is_completed()).count();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("子任务", "Subtasks"))
                        .size(11.5)
                        .strong()
                        .color(p.muted),
                );
                if !subtasks.is_empty() {
                    soft_badge(
                        ui,
                        None,
                        &format!("{done_sub}/{}", subtasks.len()),
                        if done_sub == subtasks.len() {
                            p.success
                        } else {
                            p.accent
                        },
                    );
                }
            });
            ui.add_space(4.0);
            for sub in &subtasks {
                ui.horizontal(|ui| {
                    if circular_checkbox(ui, sub.is_completed(), p.muted, p.accent, 16.0) {
                        app.toggle_task_complete(&sub.id, 5);
                    }
                    let mut srt = RichText::new(&sub.title).size(12.0);
                    if sub.is_completed() {
                        srt = srt.strikethrough().color(p.muted);
                    } else {
                        srt = srt.color(p.text);
                    }
                    ui.add(egui::Label::new(srt).wrap());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Trash,
                            18.0,
                            p.danger,
                            Palette::with_alpha(p.danger, 0.14),
                            i18n.pick("删除子任务", "Delete subtask"),
                        )
                        .clicked()
                        {
                            app.cache.delete_task(&sub.id, platform::has_saved_tokens());
                            app.save_cache();
                            app.trigger_sync();
                        }
                    });
                });
            }
            ui.add_space(4.0);
            egui::Frame::NONE
                .fill(p.input_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut app.subtask_input)
                                .frame(false)
                                .desired_width((ui.available_width() - 24.0).max(80.0))
                                .hint_text(i18n.pick("添加子任务，回车保存...", "Add subtask, press Enter...")),
                        );
                        let enter = (r.lost_focus() || r.has_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let add = icon_button(
                            ui,
                            Icon::Plus,
                            19.0,
                            p.accent,
                            p.accent_soft,
                            i18n.pick("添加子任务", "Add subtask"),
                        )
                        .clicked();
                        if (enter || add) && !app.subtask_input.trim().is_empty() {
                            let st_title = app.subtask_input.trim().to_string();
                            app.subtask_input.clear();
                            let parent_list_id = app
                                .cache
                                .tasks
                                .iter()
                                .find(|t| t.id == draft.task_id)
                                .map(|t| t.list_id.clone())
                                .unwrap_or_else(|| app.cache.ensure_default_list());
                            app.cache.add_task_in_quadrant(
                                parent_list_id,
                                st_title,
                                None,
                                None,
                                None,
                                TaskPriority::Medium,
                                draft.quadrant,
                                Some(draft.task_id.clone()),
                                platform::has_saved_tokens(),
                            );
                            app.save_cache();
                            app.trigger_sync();
                        }
                    });
                });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if accent_button(ui, Some(Icon::Check), i18n.pick("保存更改", "Save"), p).clicked()
                {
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
            draft.quadrant,
            platform::has_saved_tokens(),
        );
        app.save_cache();
        app.trigger_sync();
        keep_open = false;
    } else if delete_clicked {
        app.cache.delete_task(&draft.task_id, platform::has_saved_tokens());
        app.save_cache();
        app.trigger_sync();
        keep_open = false;
    }

    if keep_open {
        app.edit_draft = Some(draft);
    }
}

fn render_event_detail_drawer(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let Some(mut draft) = app.event_edit_draft.take() else {
        return;
    };
    let mut keep_open = true;
    let mut save_clicked = false;
    let mut delete_clicked = false;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n.pick("日程详情", "Event Details"))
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

    egui::ScrollArea::vertical()
        .id_salt("deskdo_event_detail_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.label(RichText::new(i18n.pick("日程主题", "Event Title")).size(11.5).color(p.muted));
            ui.add(egui::TextEdit::singleline(&mut draft.summary).desired_width(f32::INFINITY));

            ui.add_space(8.0);
            ui.label(
                RichText::new(i18n.pick("日期 (YYYY-MM-DD)", "Date (YYYY-MM-DD)"))
                    .size(11.5)
                    .color(p.muted),
            );
            ui.add(egui::TextEdit::singleline(&mut draft.date_text).desired_width(f32::INFINITY));
            let today = Local::now().date_naive();
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(i18n.today()).clicked() {
                    draft.date_text = today.format("%Y-%m-%d").to_string();
                }
                if ui.small_button(i18n.tomorrow()).clicked() {
                    draft.date_text = (today + Duration::days(1)).format("%Y-%m-%d").to_string();
                }
                if ui.small_button("+7d").clicked() {
                    draft.date_text = (today + Duration::days(7)).format("%Y-%m-%d").to_string();
                }
            });

            ui.add_space(8.0);
            ui.checkbox(
                &mut draft.all_day,
                RichText::new(i18n.pick("全天日程", "All-day event")).size(12.5),
            );

            if !draft.all_day {
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    cols[0].label(
                        RichText::new(i18n.pick("开始时间 (HH:MM)", "Start (HH:MM)"))
                            .size(11.5)
                            .color(p.muted),
                    );
                    cols[0].add(
                        egui::TextEdit::singleline(&mut draft.start_time_text)
                            .desired_width(f32::INFINITY),
                    );
                    cols[1].label(
                        RichText::new(i18n.pick("结束时间 (HH:MM)", "End (HH:MM)"))
                            .size(11.5)
                            .color(p.muted),
                    );
                    cols[1].add(
                        egui::TextEdit::singleline(&mut draft.end_time_text)
                            .desired_width(f32::INFINITY),
                    );
                });
            }

            ui.add_space(8.0);
            ui.label(RichText::new(i18n.pick("描述 / 备注", "Description")).size(11.5).color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut draft.description)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if accent_button(ui, Some(Icon::Check), i18n.pick("保存更改", "Save"), p).clicked()
                {
                    save_clicked = true;
                }
                if icon_button(
                    ui,
                    Icon::Trash,
                    32.0,
                    p.danger,
                    Palette::with_alpha(p.danger, 0.14),
                    i18n.pick("删除日程", "Delete event"),
                )
                .clicked()
                {
                    delete_clicked = true;
                }
            });
        });

    if save_clicked {
        let title = draft.summary.trim().to_string();
        if !title.is_empty() {
            let parsed_date = NaiveDate::parse_from_str(draft.date_text.trim(), "%Y-%m-%d")
                .unwrap_or_else(|_| Local::now().date_naive());
            let parsed_start = if draft.all_day || draft.start_time_text.trim().is_empty() {
                None
            } else {
                NaiveTime::parse_from_str(draft.start_time_text.trim(), "%H:%M").ok()
            };
            let parsed_end = if draft.all_day || draft.end_time_text.trim().is_empty() {
                None
            } else {
                NaiveTime::parse_from_str(draft.end_time_text.trim(), "%H:%M").ok()
            };
            let desc = if draft.description.trim().is_empty() {
                None
            } else {
                Some(draft.description.clone())
            };
            let enqueue = platform::has_saved_tokens() && !app.config.calendar_read_only;
            app.cache.update_calendar_event(
                &draft.event_id,
                title,
                desc,
                parsed_date,
                parsed_start,
                parsed_end,
                draft.all_day,
                enqueue,
            );
            app.save_cache();
            app.trigger_sync();
            keep_open = false;
        }
    } else if delete_clicked {
        let enqueue = platform::has_saved_tokens() && !app.config.calendar_read_only;
        app.cache.delete_calendar_event(&draft.event_id, enqueue);
        app.save_cache();
        app.trigger_sync();
        keep_open = false;
    }

    if keep_open {
        app.event_edit_draft = Some(draft);
    }
}

impl TaskEditDraft {
    pub fn from_task(t: &TaskItem) -> Self {
        Self {
            task_id: t.id.clone(),
            title: t.title.clone(),
            notes: strip_metadata_from_notes(t.notes.as_deref()).unwrap_or_default(),
            due_text: t
                .due_date
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            time_text: t
                .reminder_time
                .map(|tm| tm.format("%H:%M").to_string())
                .unwrap_or_default(),
            priority: t.priority,
            quadrant: t.quadrant,
        }
    }
}

impl EventEditDraft {
    pub fn from_event(ev: &CalendarEvent) -> Self {
        Self {
            event_id: ev.id.clone(),
            summary: ev.summary.clone(),
            description: ev.description.clone().unwrap_or_default(),
            date_text: ev.start_date.format("%Y-%m-%d").to_string(),
            start_time_text: ev
                .start_time
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_else(|| "09:00".to_string()),
            end_time_text: ev
                .end_time
                .map(|t| t.format("%H:%M").to_string())
                .unwrap_or_else(|| "10:00".to_string()),
            all_day: ev.all_day,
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
