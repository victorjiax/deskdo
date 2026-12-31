use crate::model::{
    CalendarEvent, CalendarLayoutMode, MainTab, SidebarFilter, SyncStatus, TaskItem, TaskPriority,
    TaskQuadrant, TaskRecurrence,
};
use crate::platform;
use crate::storage::strip_metadata_from_notes;
use crate::theme::{semibold_font, Palette};
use crate::ui::components::{
    accent_button, calendar_color_picker_dot, circular_checkbox, compact_accent_button,
    compact_chip_button, date_picker_popup_button, icon_button, list_dot_color, pill_chip,
    pill_chip_colored, pill_toggle_switch, section_group_header, segmented_tabs,
    sidebar_list_row_resp, sidebar_rail_item, sidebar_row, soft_badge, soft_hint, surface_button,
    time_picker_popup_button, toggle_switch_row,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::quadrant_widget::quadrant_color;
use crate::ui::{DeskDoApp, EventEditDraft, PomodoroModalMode, TaskEditDraft};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike, Utc};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    Vec2,
};

pub fn render_main_workspace(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let today = Local::now().date_naive();
    let tomorrow = today + Duration::days(1);

    // 8-direction borderless resize rim for the frameless main window
    handle_main_window_borderless_resize(ctx);

    // Subtle 1px outer frame around the frameless window so it stays crisp on Win10 & dark wallpapers
    let screen_rect = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        egui::Id::new("deskdo_frameless_outer_rim"),
    ))
    .rect_stroke(
        screen_rect.shrink(0.5),
        CornerRadius::same(0),
        Stroke::new(1.0_f32, p.hairline),
        StrokeKind::Inside,
    );

    // ── Single Unified Frameless Top Bar (Brand + 5 Tabs + Drag Area + Living Pill + Weather + Add + Menu + Window Controls) ──
    render_unified_top_bar(app, ctx, p, today);

    // Precompute sidebar counts once for both collapsed rail & expanded sidebar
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

    let (sync_short_label, sync_dot_color) = compute_sync_summary(app, p);

    // ── Left Sidebar (Floating 20px Rounded Glass Island: Expanded OR Compact Count Rail) ──
    if app.config.sidebar_collapsed {
        egui::SidePanel::left("deskdo_sidebar_rail")
            .resizable(false)
            .exact_width(68.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin {
                        left: 10,
                        right: 2,
                        top: 8,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(CornerRadius::same(20))
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        // 1. Fixed Top: Brand logo centered on the exact 38px rail axis (click to expand)
                        egui::TopBottomPanel::top("deskdo_rail_top")
                            .show_separator_line(false)
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin {
                                        left: 8,
                                        right: 8,
                                        top: 12,
                                        bottom: 8,
                                    }),
                            )
                            .show_inside(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    let (slot_rect, logo_resp) =
                                        ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
                                    if logo_resp.hovered() {
                                        ui.painter().rect_filled(
                                            slot_rect,
                                            CornerRadius::same(10),
                                            p.card_hover,
                                        );
                                    }
                                    let logo_rect =
                                        Rect::from_center_size(slot_rect.center(), Vec2::splat(28.0));
                                    paint_icon(ui.painter(), logo_rect, Icon::BrandLogo, p.accent);
                                    if logo_resp
                                        .on_hover_text(i18n.pick(
                                            "展开侧边栏 (Ctrl+\\)",
                                            "Expand Sidebar (Ctrl+\\)",
                                        ))
                                        .clicked()
                                    {
                                        app.config.sidebar_collapsed = false;
                                        app.save_config();
                                    }
                                });
                            });

                        // 2. Fixed Bottom: Archive, Sync Status, Expand + Settings (all 38×38 centered)
                        egui::TopBottomPanel::bottom("deskdo_rail_footer")
                            .show_separator_line(false)
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin {
                                        left: 8,
                                        right: 8,
                                        top: 6,
                                        bottom: 12,
                                    }),
                            )
                            .show_inside(ui, |ui| {
                                ui.set_width(ui.available_width());
                                paint_hairline(ui, p.hairline);
                                ui.add_space(6.0);
                                ui.vertical_centered(|ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    if sidebar_rail_item(
                                        ui,
                                        Some(Icon::Archive),
                                        None,
                                        count_archive,
                                        app.sidebar_filter == SidebarFilter::Archive,
                                        p.muted,
                                        p.muted,
                                        &format!("{} · {}", i18n.archive(), count_archive),
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.sidebar_filter = SidebarFilter::Archive;
                                        app.active_tab = MainTab::List;
                                    }
                                    if sidebar_rail_item(
                                        ui,
                                        Some(Icon::Cloud),
                                        None,
                                        app.cache.pending_ops.len(),
                                        app.show_sync_panel,
                                        sync_dot_color,
                                        sync_dot_color,
                                        &format!(
                                            "{}：{}",
                                            i18n.pick("同步状态", "Sync Status"),
                                            sync_short_label
                                        ),
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.show_sync_panel = !app.show_sync_panel;
                                    }
                                    if sidebar_rail_item(
                                        ui,
                                        Some(Icon::Sidebar),
                                        None,
                                        0,
                                        false,
                                        p.text_secondary,
                                        p.accent,
                                        i18n.pick(
                                            "展开侧边栏 (Ctrl+\\)",
                                            "Expand Sidebar (Ctrl+\\)",
                                        ),
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.config.sidebar_collapsed = false;
                                        app.save_config();
                                    }
                                    let settings_badge =
                                        usize::from(app.update_state.has_actionable_update());
                                    if sidebar_rail_item(
                                        ui,
                                        Some(Icon::Settings),
                                        None,
                                        settings_badge,
                                        app.show_settings,
                                        p.text_secondary,
                                        p.accent,
                                        &format!("{} (Ctrl+,)", i18n.settings()),
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.show_settings = !app.show_settings;
                                    }
                                });
                            });

                        // 3. Scrollable Middle: Smart Views + Task Lists (zero scrollbar shift)
                        egui::CentralPanel::default()
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin::symmetric(8, 2)),
                            )
                            .show_inside(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("sidebar_rail_middle_scroll")
                                    .scroll_bar_visibility(
                                        egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                    )
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.vertical_centered(|ui| {
                                            ui.spacing_mut().item_spacing.y = 4.0;
                                            if sidebar_rail_item(
                                                ui,
                                                Some(Icon::Sun),
                                                None,
                                                count_today,
                                                app.sidebar_filter == SidebarFilter::Today,
                                                p.accent,
                                                p.accent,
                                                &format!("{} · {}", i18n.today(), count_today),
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.set_sidebar_filter(SidebarFilter::Today);
                                                app.active_tab = MainTab::List;
                                            }
                                            if sidebar_rail_item(
                                                ui,
                                                Some(Icon::Tomorrow),
                                                None,
                                                count_tomorrow,
                                                app.sidebar_filter == SidebarFilter::Tomorrow,
                                                p.warning,
                                                p.warning,
                                                &format!(
                                                    "{} · {}",
                                                    i18n.tomorrow(),
                                                    count_tomorrow
                                                ),
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.set_sidebar_filter(SidebarFilter::Tomorrow);
                                                app.active_tab = MainTab::List;
                                            }
                                            if sidebar_rail_item(
                                                ui,
                                                Some(Icon::Clock),
                                                None,
                                                count_overdue,
                                                app.sidebar_filter == SidebarFilter::Overdue,
                                                if count_overdue > 0 { p.danger } else { p.muted },
                                                if count_overdue > 0 { p.danger } else { p.muted },
                                                &format!("{} · {}", i18n.overdue(), count_overdue),
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.set_sidebar_filter(SidebarFilter::Overdue);
                                                app.active_tab = MainTab::List;
                                            }
                                            if sidebar_rail_item(
                                                ui,
                                                Some(Icon::CheckCircle),
                                                None,
                                                count_all,
                                                app.sidebar_filter == SidebarFilter::AllTasks,
                                                p.text_secondary,
                                                p.text_secondary,
                                                &format!("{} · {}", i18n.all_tasks(), count_all),
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.set_sidebar_filter(SidebarFilter::AllTasks);
                                                app.active_tab = MainTab::List;
                                            }

                                            ui.add_space(6.0);
                                            paint_hairline(ui, p.hairline);
                                            ui.add_space(6.0);

                                            let lists = app.cache.task_lists.clone();
                                            for (idx, list) in lists.into_iter().enumerate() {
                                                let cnt = app
                                                    .cache
                                                    .tasks
                                                    .iter()
                                                    .filter(|t| {
                                                        t.is_active() && t.list_id == list.id
                                                    })
                                                    .count();
                                                let dc = list_dot_color(idx, p);
                                                let selected = app.sidebar_filter
                                                    == SidebarFilter::List(list.id.clone());
                                                if sidebar_rail_item(
                                                    ui,
                                                    None,
                                                    Some(dc),
                                                    cnt,
                                                    selected,
                                                    dc,
                                                    dc,
                                                    &format!("{} · {}", list.title, cnt),
                                                    p,
                                                )
                                                .clicked()
                                                {
                                                    app.set_sidebar_filter(SidebarFilter::List(
                                                        list.id,
                                                    ));
                                                    app.active_tab = MainTab::List;
                                                }
                                            }
                                        });
                                    });
                            });
                    });
            });
    } else {
        egui::SidePanel::left("deskdo_sidebar")
            .resizable(true)
            .default_width(224.0)
            .min_width(204.0)
            .max_width(292.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin {
                        left: 10,
                        right: 2,
                        top: 8,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(CornerRadius::same(20))
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        // 1. Fixed Top: Compact Search Box (brand logo now lives in the unified top bar above!)
                        egui::TopBottomPanel::top("deskdo_sidebar_top")
                            .show_separator_line(false)
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin {
                                        left: 12,
                                        right: 12,
                                        top: 12,
                                        bottom: 6,
                                    }),
                            )
                            .show_inside(ui, |ui| {
                                render_toolbar_search(app, ui, p, ui.available_width());
                            });

                        // 2. Fixed Bottom Footer: Today Overview Card + Horizontal Sync Row + Utility Bar
                        egui::TopBottomPanel::bottom("deskdo_sidebar_footer")
                            .show_separator_line(false)
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin {
                                        left: 12,
                                        right: 12,
                                        top: 6,
                                        bottom: 10,
                                    }),
                            )
                            .show_inside(ui, |ui| {
                                if app.config.show_sidebar_today_overview {
                                    render_sidebar_today_overview(app, ui, p, today);
                                    ui.add_space(6.0);
                                }

                                paint_hairline(ui, p.hairline);
                                ui.add_space(6.0);

                                render_sidebar_sync_status_row(
                                    ui,
                                    app,
                                    &sync_short_label,
                                    sync_dot_color,
                                    p,
                                );

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    // [◧ Collapse] immediately followed by [⚙ Settings] on its right!
                                    if icon_button(
                                        ui,
                                        Icon::Sidebar,
                                        28.0,
                                        p.text_secondary,
                                        p.card_hover,
                                        i18n.pick(
                                            "收起侧边栏，仅显任务量 (Ctrl+\\)",
                                            "Collapse Sidebar (Ctrl+\\)",
                                        ),
                                    )
                                    .clicked()
                                    {
                                        app.config.sidebar_collapsed = true;
                                        app.save_config();
                                    }
                                    let settings_resp = icon_button(
                                        ui,
                                        Icon::Settings,
                                        28.0,
                                        if app.show_settings {
                                            p.accent
                                        } else {
                                            p.text_secondary
                                        },
                                        if app.show_settings {
                                            p.accent_soft
                                        } else {
                                            p.card_hover
                                        },
                                        &format!("{} (Ctrl+,)", i18n.settings()),
                                    );
                                    if app.update_state.has_actionable_update() {
                                        let dot_col = if matches!(
                                            app.update_state,
                                            crate::updater::UpdateState::ReadyToRestart { .. }
                                        ) {
                                            p.success
                                        } else {
                                            p.accent
                                        };
                                        let dot_pos = Pos2::new(
                                            settings_resp.rect.right() - 5.0,
                                            settings_resp.rect.top() + 5.0,
                                        );
                                        ui.painter().circle_filled(dot_pos, 3.2, dot_col);
                                    }
                                    if settings_resp.clicked() {
                                        app.show_settings = !app.show_settings;
                                    }
                                    let cal_w_col = if app.config.widget.enabled {
                                        p.accent
                                    } else {
                                        p.muted
                                    };
                                    if icon_button(
                                        ui,
                                        Icon::Pin,
                                        28.0,
                                        cal_w_col,
                                        p.card_hover,
                                        i18n.pick(
                                            "显示/隐藏日历桌面插件（支持月/周/天）",
                                            "Toggle Calendar Desktop Widget (Month/Week/Day)",
                                        ),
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
                                        28.0,
                                        quad_w_col,
                                        p.card_hover,
                                        i18n.pick(
                                            "显示/隐藏四象限桌面插件",
                                            "Toggle Quadrant Desktop Widget",
                                        ),
                                    )
                                    .clicked()
                                    {
                                        app.config.quadrant_widget.enabled =
                                            !app.config.quadrant_widget.enabled;
                                        app.quadrant_widget_style_applied = false;
                                        app.save_config();
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Power,
                                                28.0,
                                                p.danger,
                                                Palette::with_alpha(p.danger, 0.14),
                                                i18n.pick("彻底退出 DeskDo", "Quit DeskDo"),
                                            )
                                            .clicked()
                                            {
                                                app.quit_cleanly();
                                            }
                                        },
                                    );
                                });
                            });

                        // 3. Scrollable Middle Section: Smart Views + Lists + "+ 新建清单..."
                        egui::CentralPanel::default()
                            .frame(
                                egui::Frame::NONE
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin::symmetric(12, 2)),
                            )
                            .show_inside(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("sidebar_middle_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.spacing_mut().item_spacing.y = 1.5;

                                        // Smart views (consistent labels + crisp vector icons)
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
                                            app.set_sidebar_filter(SidebarFilter::Today);
                                            app.active_tab = MainTab::List;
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
                                            app.set_sidebar_filter(SidebarFilter::Tomorrow);
                                            app.active_tab = MainTab::List;
                                        }
                                        if sidebar_row(
                                            ui,
                                            Icon::Clock,
                                            i18n.overdue(),
                                            count_overdue,
                                            app.sidebar_filter == SidebarFilter::Overdue,
                                            if count_overdue > 0 { p.danger } else { p.muted },
                                            if count_overdue > 0 { p.danger } else { p.muted },
                                            p,
                                        ) {
                                            app.set_sidebar_filter(SidebarFilter::Overdue);
                                            app.active_tab = MainTab::List;
                                        }
                                        if sidebar_row(
                                            ui,
                                            Icon::CheckCircle,
                                            i18n.all_tasks(),
                                            count_all,
                                            app.sidebar_filter == SidebarFilter::AllTasks,
                                            p.text_secondary,
                                            p.muted,
                                            p,
                                        ) {
                                            app.set_sidebar_filter(SidebarFilter::AllTasks);
                                            app.active_tab = MainTab::List;
                                        }
                                        if sidebar_row(
                                            ui,
                                            Icon::Archive,
                                            i18n.pick("已完成", "Completed"),
                                            count_archive,
                                            app.sidebar_filter == SidebarFilter::Archive,
                                            p.muted,
                                            p.muted,
                                            p,
                                        ) {
                                            app.set_sidebar_filter(SidebarFilter::Archive);
                                            app.active_tab = MainTab::List;
                                        }

                                ui.add_space(8.0);
                                paint_hairline(ui, p.hairline);
                                ui.add_space(6.0);

                                ui.label(
                                    RichText::new(i18n.lists_header())
                                        .size(11.0)
                                        .strong()
                                        .color(p.muted),
                                );
                                ui.add_space(4.0);

                                let lists = app.cache.task_lists.clone();
                                let can_delete_list = lists.len() > 1;
                                for (idx, list) in lists.into_iter().enumerate() {
                                    let is_renaming = app
                                        .rename_list_target
                                        .as_ref()
                                        .is_some_and(|(rid, _)| rid == &list.id);
                                    if is_renaming {
                                        let mut commit_rename = false;
                                        let mut cancel_rename = false;
                                        if let Some((_, ref mut draft_name)) =
                                            app.rename_list_target
                                        {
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
                                                                .desired_width(
                                                                    (ui.available_width() - 44.0)
                                                                        .max(60.0),
                                                                ),
                                                        );
                                                        if (r.lost_focus() || r.has_focus())
                                                            && ui.input(|i| {
                                                                i.key_pressed(egui::Key::Enter)
                                                            })
                                                        {
                                                            commit_rename = true;
                                                        }
                                                        if ui.input(|i| {
                                                            i.key_pressed(egui::Key::Escape)
                                                        }) {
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
                                            if let Some((rid, new_name)) =
                                                app.rename_list_target.take()
                                            {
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
                                    let selected = app.sidebar_filter
                                        == SidebarFilter::List(list.id.clone());
                                    let dc = list_dot_color(idx, p);
                                    let row_resp = sidebar_list_row_resp(
                                        ui,
                                        dc,
                                        &list.title,
                                        cnt,
                                        selected,
                                        p,
                                    );
                                    if row_resp.clicked() {
                                        app.set_sidebar_filter(SidebarFilter::List(list.id.clone()));
                                        app.active_tab = MainTab::List;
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
                                                    RichText::new(i18n.pick(
                                                        "删除清单",
                                                        "Delete List",
                                                    ))
                                                    .color(p.danger),
                                                )
                                                .clicked()
                                            {
                                                if app.cache.delete_task_list(
                                                    &list.id,
                                                    platform::has_saved_tokens(),
                                                ) {
                                                    if app.sidebar_filter
                                                        == SidebarFilter::List(list.id.clone())
                                                    {
                                                        app.set_sidebar_filter(SidebarFilter::Today);
                                                    }
                                                    if let Some(ref draft) = app.edit_draft {
                                                        if !app
                                                            .cache
                                                            .tasks
                                                            .iter()
                                                            .any(|t| t.id == draft.task_id)
                                                        {
                                                            app.edit_draft = None;
                                                        }
                                                    }
                                                    app.save_cache();
                                                    app.trigger_sync();
                                                }
                                                ui.close_menu();
                                            }
                                        });
                                    });
                                }

                                ui.add_space(6.0);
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
                                                    .font(egui::FontId::proportional(12.0))
                                                    .desired_width(
                                                        (ui.available_width() - 24.0).max(60.0),
                                                    )
                                                    .hint_text(soft_hint(
                                                        i18n.pick(
                                                            "+ 新建清单...",
                                                            "+ New list...",
                                                        ),
                                                        12.0,
                                                        p,
                                                    )),
                                            );
                                            let enter = resp.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                            let add_click = icon_button(
                                                ui,
                                                Icon::Plus,
                                                20.0,
                                                p.accent,
                                                p.accent_soft,
                                                i18n.pick("添加清单", "Add list"),
                                            )
                                            .clicked();
                                            if (add_click || enter)
                                                && !app.new_list_name.trim().is_empty()
                                            {
                                                let title = app.new_list_name.trim().to_string();
                                                app.new_list_name.clear();
                                                let list = app.cache.add_task_list(
                                                    title,
                                                    platform::has_saved_tokens(),
                                                );
                                                app.sidebar_filter = SidebarFilter::List(list.id);
                                                app.save_cache();
                                                app.trigger_sync();
                                            }
                                        });
                                    });
                                ui.add_space(4.0);
                            });
                    });
                });
            });
    }

    // ── Floating Rounded Right Detail Drawer (List / Matrix / Board — Calendar uses in-place right detail!) ──
    if !matches!(app.active_tab, MainTab::Focus | MainTab::Calendar)
        && (app.edit_draft.is_some()
            || app.event_edit_draft.is_some()
            || app.readonly_event_detail.is_some())
    {
        egui::SidePanel::right("deskdo_detail_drawer")
            .resizable(true)
            .default_width(316.0)
            .min_width(268.0)
            .max_width(400.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin {
                        left: 2,
                        right: 10,
                        top: 8,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.glass_rim))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        if app.edit_draft.is_some() {
                            render_task_detail_drawer(app, ui, p);
                        } else if app.event_edit_draft.is_some() {
                            render_event_detail_drawer(app, ui, p);
                        } else if app.readonly_event_detail.is_some() {
                            render_readonly_event_detail_drawer(app, ui, p);
                        }
                    });
            });
    }

    // ── Interactive Sync Status Modal (opened from sidebar "同步状态") ──
    if app.show_sync_panel {
        render_sync_status_modal(app, ctx, p);
    }

    // ── Interactive Pomodoro Task Picker & Focus Completion Modal ──
    if app.pomodoro_modal != PomodoroModalMode::Closed {
        render_pomodoro_modal(app, ctx, p);
    }

    // ── Central Workspace Panel (starts cleanly right below the unified top bar!) ──
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin {
                    left: 16,
                    right: 16,
                    top: 8,
                    bottom: 12,
                }),
        )
        .show(ctx, |ui| {
            // Ultra-compact single-line Demo Banner (only when viewing initial sample data)
            if app.cache.is_demo_data {
                egui::Frame::NONE
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.25)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().interact_size.y = 28.0;
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(i18n.pick(
                                        "示例数据模式：可直接清空纯本地离线使用，或连接云端同步",
                                        "Sample data: clear for Local Offline Mode, or connect cloud sync",
                                    ))
                                    .size(12.5)
                                    .color(p.text_secondary),
                                )
                                .truncate(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if accent_button(
                                        ui,
                                        None,
                                        i18n.pick("连接 Google", "Connect Google"),
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.connect_google_one_click();
                                    }
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("清空示例", "Use Locally"),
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
                    });
                ui.add_space(8.0);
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
                                if pill_chip(
                                    ui,
                                    i18n.pick("复制错误详情", "Copy Error"),
                                    false,
                                    p,
                                )
                                .clicked()
                                {
                                    ui.ctx().copy_text(err_msg.clone());
                                    app.set_banner(i18n.pick("已复制错误详情", "Error copied"));
                                }
                                if pill_chip(
                                    ui,
                                    i18n.pick("关闭提示", "Dismiss"),
                                    false,
                                    p,
                                )
                                .clicked()
                                {
                                    app.sync_status = SyncStatus::Idle;
                                }
                            });
                        });
                    });
                ui.add_space(8.0);
            }

            if !app.update_banner_dismissed {
                match app.update_state.clone() {
                    crate::updater::UpdateState::Available(info) => {
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.55)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    paint_icon(ui.painter(), ir, Icon::Download, p.accent);
                                    let msg = if i18n.is_zh() {
                                        format!("发现 DeskDo 新版本 {}", info.tag_name)
                                    } else {
                                        format!("New DeskDo {} available", info.tag_name)
                                    };
                                    ui.label(RichText::new(msg).size(12.0).strong().color(p.text));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Close,
                                                22.0,
                                                p.muted,
                                                p.card_hover,
                                                i18n.pick("稍后提醒", "Dismiss"),
                                            )
                                            .clicked()
                                            {
                                                app.update_banner_dismissed = true;
                                            }
                                            if surface_button(
                                                ui,
                                                Some(Icon::Settings),
                                                i18n.pick("代理/设置", "Settings"),
                                                true,
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.show_settings = true;
                                                app.settings_tab = crate::ui::SettingsTab::Data;
                                            }
                                            if accent_button(
                                                ui,
                                                Some(Icon::Download),
                                                i18n.pick("立即下载", "Download"),
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.trigger_download_update(info.clone());
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(8.0);
                    }
                    crate::updater::UpdateState::Downloading {
                        info,
                        downloaded,
                        total,
                        via_proxy,
                    } => {
                        let pct_txt = match total {
                            Some(t) if t > 0 => format!(
                                "{:.0}% ({:.1}/{:.1} MB)",
                                (downloaded as f64 / t as f64 * 100.0).clamp(0.0, 100.0),
                                downloaded as f64 / 1_048_576.0,
                                t as f64 / 1_048_576.0
                            ),
                            _ => format!("{:.1} MB", downloaded as f64 / 1_048_576.0),
                        };
                        let route = if via_proxy {
                            i18n.pick("代理加速", "Proxy")
                        } else {
                            i18n.pick("GitHub 直连", "Direct")
                        };
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.45)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    paint_icon(ui.painter(), ir, Icon::Download, p.accent);
                                    ui.label(
                                        RichText::new(format!(
                                            "{} {} · {} ({})",
                                            i18n.pick("正在下载更新", "Downloading"),
                                            info.tag_name,
                                            pct_txt,
                                            route
                                        ))
                                        .size(12.0)
                                        .color(p.text),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if surface_button(
                                                ui,
                                                None,
                                                i18n.pick("查看详情", "Details"),
                                                true,
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.show_settings = true;
                                                app.settings_tab = crate::ui::SettingsTab::Data;
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(8.0);
                    }
                    crate::updater::UpdateState::ReadyToRestart { info, .. } => {
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.success, 0.70)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 7))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ir, _) =
                                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                    paint_icon(ui.painter(), ir, Icon::CheckCircle, p.success);
                                    let msg = if i18n.is_zh() {
                                        format!(
                                            "新版本 {} 已就绪，重启后自动升级并删除旧版本",
                                            info.tag_name
                                        )
                                    } else {
                                        format!(
                                            "{} ready — restart to upgrade & remove old version",
                                            info.tag_name
                                        )
                                    };
                                    ui.label(RichText::new(msg).size(12.0).strong().color(p.text));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Close,
                                                22.0,
                                                p.muted,
                                                p.card_hover,
                                                i18n.pick("稍后重启", "Later"),
                                            )
                                            .clicked()
                                            {
                                                app.update_banner_dismissed = true;
                                            }
                                            if accent_button(
                                                ui,
                                                Some(Icon::Sync),
                                                i18n.pick("重启更新", "Restart to Update"),
                                                p,
                                            )
                                            .clicked()
                                            {
                                                app.restart_to_apply_update();
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(8.0);
                    }
                    _ => {}
                }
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
                let (verb, badge_col, badge_icon) = match undo.kind {
                    crate::model::UndoKind::StatusChange { .. } => {
                        (i18n.pick("已完成", "Completed"), p.success, Icon::Check)
                    }
                    crate::model::UndoKind::TaskDeleted => {
                        (i18n.pick("已删除", "Deleted"), p.danger, Icon::Trash)
                    }
                };
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(badge_col, 0.55)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            paint_icon(ui.painter(), ir, badge_icon, badge_col);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "{verb}「{}」 ({secs_left}s)",
                                        undo.task_title
                                    ))
                                    .size(12.5),
                                )
                                .wrap(),
                            );
                            if pill_chip(
                                ui,
                                i18n.pick("撤销 (Ctrl+Z)", "Undo (Ctrl+Z)"),
                                true,
                                p,
                            )
                            .clicked()
                            {
                                app.apply_undo();
                            }
                        });
                    });
                ui.add_space(8.0);
            }

            // Optional Stretchly-style Eye-Care & Posture Break Banner (0 extra windows / ~0 KB RAM)
            if app.eye_care_prompt_open {
                egui::Frame::NONE
                    .fill(Palette::with_alpha(p.success, 0.12))
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.success, 0.45)))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                            ui.label(
                                RichText::new(i18n.pick(
                                    "护眼提醒：已连续专注用眼一段时间，远眺 20 秒、喝口水活动肩颈吧～",
                                    "Eye-Care Break: Look 20 ft away for 20s, hydrate & stretch!",
                                ))
                                .size(12.0)
                                .strong()
                                .color(p.text),
                            );
                            if pill_chip(ui, i18n.pick("已休息", "Done"), true, p).clicked() {
                                app.eye_care_prompt_open = false;
                                app.eye_care_since = std::time::Instant::now();
                                app.eye_care_snooze_until = None;
                            }
                            if pill_chip(ui, i18n.pick("推迟 5 分钟", "Snooze 5m"), false, p)
                                .clicked()
                            {
                                app.eye_care_prompt_open = false;
                                app.eye_care_snooze_until = Some(
                                    std::time::Instant::now()
                                        + std::time::Duration::from_secs(5 * 60),
                                );
                            }
                            if pill_chip(ui, i18n.pick("今日暂停", "Pause Today"), false, p)
                                .clicked()
                            {
                                app.eye_care_prompt_open = false;
                                app.eye_care_paused_day = Some(today);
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
                MainTab::Focus => render_focus_view(app, ui, p, today),
            }
        });
}

fn render_living_focus_pill(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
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
    let total = (if app.pomodoro.is_break {
        app.pomodoro.break_minutes
    } else {
        app.pomodoro.focus_minutes
    } * 60)
        .max(1) as f32;
    let progress = 1.0 - (app.pomodoro.remaining_secs as f32 / total).clamp(0.0, 1.0);

    let time_txt = app.pomodoro.formatted();
    let time_galley = ui.painter().layout_no_wrap(
        time_txt,
        egui::FontId::proportional(11.5),
        p.text,
    );
    let pill_w = (time_galley.size().x + 48.0).clamp(84.0, 128.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(pill_w, 26.0), Sense::click());

    let fill = Palette::with_alpha(
        pomo_col,
        if resp.hovered() {
            0.22
        } else if app.pomodoro.running {
            0.16
        } else {
            0.10
        },
    );
    ui.painter().rect(
        rect,
        CornerRadius::same(13),
        fill,
        Stroke::new(1.0_f32, Palette::with_alpha(pomo_col, 0.42)),
        StrokeKind::Inside,
    );

    // Status dot
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 11.0, rect.center().y), 3.3, pomo_col);

    // Countdown text (pixel-centered)
    ui.painter().galley(
        Pos2::new(
            rect.left() + 19.0,
            rect.center().y - time_galley.size().y * 0.5,
        ),
        time_galley,
        p.text,
    );

    // Play/Pause hit zone on right side of pill
    let play_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 13.0, rect.center().y),
        Vec2::splat(18.0),
    );
    let play_resp = ui.interact(
        play_rect,
        ui.id().with("deskdo_living_focus_play"),
        Sense::click(),
    );
    if play_resp.hovered() {
        ui.painter().circle_filled(
            play_rect.center(),
            8.5,
            Palette::with_alpha(pomo_col, 0.22),
        );
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(play_rect.center(), Vec2::splat(10.5)),
        if app.pomodoro.running {
            Icon::Pause
        } else {
            Icon::Play
        },
        pomo_col,
    );

    // Subtle living progress hairline along bottom of pill
    if progress > 0.01 {
        let bar_w = (rect.width() - 20.0).max(0.0) * progress;
        let y = rect.bottom() - 1.5;
        ui.painter().line_segment(
            [
                Pos2::new(rect.left() + 10.0, y),
                Pos2::new(rect.left() + 10.0 + bar_w, y),
            ],
            Stroke::new(2.0_f32, pomo_col),
        );
    }

    if play_resp.clicked() {
        app.pomodoro.toggle();
        app.sync_tray_tooltip();
    } else if resp
        .on_hover_text(i18n.pick("打开专注视图 (Ctrl+5)", "Open Focus View (Ctrl+5)"))
        .clicked()
    {
        app.active_tab = MainTab::Focus;
    }
}

fn render_toolbar_weather_pill(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let use_f = app.config.weather.use_fahrenheit;
    let Some(w) = app.cache.weather.clone() else {
        return;
    };

    let tooltip = {
        let mut lines = vec![format!(
            "{} · {} ({} {}, {} {}%, {} {:.0}km/h)",
            w.city_name,
            w.condition_label(i18n.is_zh()),
            i18n.pick("体感", "Feels"),
            crate::weather::format_temp_c(w.apparent_c, use_f),
            i18n.pick("湿度", "Humidity"),
            w.humidity,
            i18n.pick("风速", "Wind"),
            w.wind_kmh
        )];
        for d in w.daily.iter().take(3) {
            lines.push(format!(
                "{}: {} {}/{}",
                d.date,
                crate::weather::wmo_code_label(d.weather_code, i18n.is_zh()),
                crate::weather::format_temp_c(d.temp_min_c, use_f),
                crate::weather::format_temp_c(d.temp_max_c, use_f),
            ));
        }
        lines.push(i18n.pick("点击刷新天气", "Click to refresh weather").to_string());
        lines.join("\n")
    };

    // Compact icon + temperature only (city & forecast in hover tooltip) so the top bar stays airy and never clips.
    let temp_galley = ui.painter().layout_no_wrap(
        w.format_temp(use_f),
        egui::FontId::proportional(11.5),
        p.text,
    );
    let desired = Vec2::new(temp_galley.size().x + 34.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let fill = if resp.hovered() {
        p.card_hover
    } else {
        p.card_bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(13),
        fill,
        Stroke::new(1.0_f32, p.hairline),
        StrokeKind::Inside,
    );
    let ir = Rect::from_center_size(
        Pos2::new(rect.left() + 14.0, rect.center().y),
        Vec2::splat(13.5),
    );
    paint_icon(ui.painter(), ir, w.icon(), p.warning);
    ui.painter().galley(
        Pos2::new(
            rect.left() + 25.0,
            rect.center().y - temp_galley.size().y * 0.5,
        ),
        temp_galley,
        p.text,
    );

    if resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
        .clicked()
    {
        app.trigger_weather_refresh();
    }
}

/// Embedded 2-Column Pomodoro Focus Workspace (zero floating occlusion, zero window stretching).
fn render_focus_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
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
                                egui::FontId::proportional(10.0),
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
                                                        .size(11.0)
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

fn paint_hairline(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, color);
}

/// 8-direction borderless resize rim for the frameless main DeskDo window.
fn handle_main_window_borderless_resize(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.screen_rect();
    let edge = 5.0_f32;
    let corner = 10.0_f32;

    let left = pos.x <= rect.left() + edge;
    let right = pos.x >= rect.right() - edge;
    let top = pos.y <= rect.top() + edge;
    let bottom = pos.y >= rect.bottom() - edge;

    let near_left = pos.x <= rect.left() + corner;
    let near_right = pos.x >= rect.right() - corner;
    let near_top = pos.y <= rect.top() + corner;
    let near_bottom = pos.y >= rect.bottom() - corner;

    let dir = if (top && near_left) || (left && near_top) {
        Some((
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNwSe,
        ))
    } else if (top && near_right) || (right && near_top) {
        Some((
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNeSw,
        ))
    } else if (bottom && near_left) || (left && near_bottom) {
        Some((
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeNeSw,
        ))
    } else if (bottom && near_right) || (right && near_bottom) {
        Some((
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        ))
    } else if left {
        Some((
            egui::ResizeDirection::West,
            egui::CursorIcon::ResizeHorizontal,
        ))
    } else if right {
        Some((
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeHorizontal,
        ))
    } else if top {
        Some((
            egui::ResizeDirection::North,
            egui::CursorIcon::ResizeVertical,
        ))
    } else if bottom {
        Some((
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeVertical,
        ))
    } else {
        None
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

/// Single unified frameless top bar with balanced 3-zone geometry:
/// Left (Brand), True Center (5-Tab Workspace Switcher), Right (Weather / Focus / + Add / ··· / — □ ✕).
/// All right-side controls share an exact 26px height and vertical center axis.
fn render_unified_top_bar(
    app: &mut DeskDoApp,
    ctx: &egui::Context,
    p: Palette,
    today: NaiveDate,
) {
    let i18n = app.i18n();
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    egui::TopBottomPanel::top("deskdo_unified_titlebar")
        .exact_height(44.0)
        .show_separator_line(false)
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin {
                    left: 12,
                    right: 10,
                    top: 5,
                    bottom: 5,
                }),
        )
        .show(ctx, |ui| {
            let bar_rect = ui.max_rect();

            // Subtle bottom hairline separator beneath the unified top bar
            ui.painter().line_segment(
                [
                    Pos2::new(bar_rect.left() - 12.0, bar_rect.bottom() + 4.5),
                    Pos2::new(bar_rect.right() + 10.0, bar_rect.bottom() + 4.5),
                ],
                Stroke::new(1.0_f32, p.hairline),
            );

            // Background drag layer across empty regions of the unified bar (native Win32 Aero Snap)
            let drag_resp = ui.interact(
                bar_rect,
                ui.id().with("deskdo_titlebar_drag"),
                Sense::click_and_drag(),
            );
            if drag_resp.drag_started_by(egui::PointerButton::Primary)
                && !platform::begin_main_window_native_drag()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
            }

            let tab_items = [
                (MainTab::List, Icon::List, i18n.tab_list()),
                (MainTab::Matrix, Icon::Matrix, i18n.tab_matrix()),
                (MainTab::Board, Icon::Board, i18n.tab_board()),
                (MainTab::Calendar, Icon::Calendar, i18n.tab_calendar()),
                (MainTab::Focus, Icon::Focus, i18n.tab_focus()),
            ];

            // Measure exact segmented_tabs width so we can truly center it in `bar_rect`
            let tabs_w: f32 = tab_items
                .iter()
                .map(|(_, _, lbl)| {
                    ui.painter()
                        .layout_no_wrap((*lbl).to_string(), egui::FontId::proportional(12.5), p.text)
                        .size()
                        .x
                        + 34.0
                })
                .sum::<f32>()
                + (tab_items.len().saturating_sub(1) as f32) * 2.0
                + 8.0;

            let mode_chip = if app.cache.account_email.is_some() {
                None
            } else if app.cache.is_demo_data {
                Some(i18n.pick("演示", "Demo"))
            } else {
                Some(i18n.pick("本地", "Local"))
            };
            let left_reserve = if mode_chip.is_some() { 136.0 } else { 98.0 };

            let show_pomo_pill = app.pomodoro.running
                || !app.pomodoro.is_at_full_duration()
                || app.pomodoro.task_title.is_some();
            let show_weather_pill = app.config.weather.enabled
                && app.config.weather.show_in_main_window
                && app.cache.weather.is_some()
                && bar_rect.width() >= 760.0;

            let right_reserve = 216.0
                + if show_weather_pill { 74.0 } else { 0.0 }
                + if show_pomo_pill && bar_rect.width() >= 880.0 {
                    104.0
                } else {
                    0.0
                };

            let ideal_tabs_left = bar_rect.center().x - tabs_w * 0.5;
            let min_tabs_left = bar_rect.left() + left_reserve;
            let max_tabs_left = (bar_rect.right() - right_reserve - tabs_w).max(min_tabs_left);
            let tabs_left = ideal_tabs_left.clamp(min_tabs_left, max_tabs_left);

            // ── 1. Left Brand Zone (clean, anchored left, vertically centered) ──
            let left_rect = Rect::from_min_max(
                bar_rect.left_top(),
                Pos2::new((tabs_left - 8.0).max(bar_rect.left() + 90.0), bar_rect.bottom()),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                    paint_icon(ui.painter(), logo_rect, Icon::BrandLogo, p.accent);
                    let brand_galley = ui.painter().layout_no_wrap(
                        "DeskDo".to_string(),
                        egui::FontId::proportional(14.0),
                        p.text,
                    );
                    let (brand_r, _) = ui.allocate_exact_size(
                        Vec2::new(brand_galley.size().x, 26.0),
                        Sense::hover(),
                    );
                    ui.painter().galley(
                        Pos2::new(
                            brand_r.left(),
                            brand_r.center().y - brand_galley.size().y * 0.5,
                        ),
                        brand_galley,
                        p.text,
                    );
                    if let Some(chip) = mode_chip {
                        let cg = ui.painter().layout_no_wrap(
                            chip.to_string(),
                            egui::FontId::proportional(10.0),
                            p.muted,
                        );
                        let (cr, _) = ui.allocate_exact_size(
                            Vec2::new(cg.size().x + 10.0, 18.0),
                            Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(cr, CornerRadius::same(6), p.card_bg);
                        ui.painter().galley(
                            Pos2::new(cr.center().x - cg.size().x * 0.5, cr.center().y - cg.size().y * 0.5),
                            cg,
                            p.muted,
                        );
                    }
                },
            );

            // ── 2. True Center Zone: 5-Tab Workspace Switcher ──
            let center_rect = Rect::from_min_max(
                Pos2::new(tabs_left, bar_rect.top()),
                Pos2::new((tabs_left + tabs_w + 4.0).min(bar_rect.right()), bar_rect.bottom()),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(center_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    segmented_tabs(ui, &tab_items, &mut app.active_tab, p);
                },
            );

            // ── 3. Right Utility & Native Window Controls Zone (all exact 26px height!) ──
            let right_rect = Rect::from_min_max(
                Pos2::new((tabs_left + tabs_w + 8.0).min(bar_rect.right() - 180.0), bar_rect.top()),
                bar_rect.right_bottom(),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(right_rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    // Window Close button
                    let close_btn = paint_window_ctl_button(
                        ui,
                        WindowCtlKind::Close,
                        p,
                        if app.config.minimize_to_tray_on_close {
                            i18n.pick("隐藏到系统托盘", "Hide to System Tray")
                        } else {
                            i18n.pick("退出 DeskDo", "Quit DeskDo")
                        },
                    );
                    if close_btn.clicked() {
                        if app.config.minimize_to_tray_on_close {
                            app.hide_main_to_tray(ctx);
                        } else {
                            app.quit_cleanly();
                        }
                    }

                    // Window Maximize / Restore button
                    let max_btn = paint_window_ctl_button(
                        ui,
                        if is_maximized {
                            WindowCtlKind::Restore
                        } else {
                            WindowCtlKind::Maximize
                        },
                        p,
                        if is_maximized {
                            i18n.pick("还原窗口", "Restore")
                        } else {
                            i18n.pick("最大化", "Maximize")
                        },
                    );
                    if max_btn.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }

                    // Window Minimize button
                    let min_btn = paint_window_ctl_button(
                        ui,
                        WindowCtlKind::Minimize,
                        p,
                        i18n.pick("最小化", "Minimize"),
                    );
                    if min_btn.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }

                    // Subtle vertical hairline separating window controls from workspace tools
                    let (sep_r, _) = ui.allocate_exact_size(Vec2::new(6.0, 16.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(sep_r.center().x, sep_r.top()),
                            Pos2::new(sep_r.center().x, sep_r.bottom()),
                        ],
                        Stroke::new(1.0_f32, p.hairline),
                    );

                    // Compact Overflow Menu (`···`, vector-painted 3 dots at exact 28x26)
                    let menu_id = ui.make_persistent_id("deskdo_topbar_overflow");
                    let (m_rect, menu_btn) =
                        ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                    let m_fill = if menu_btn.hovered() {
                        p.card_hover
                    } else {
                        p.input_bg
                    };
                    ui.painter().rect(
                        m_rect,
                        CornerRadius::same(8),
                        m_fill,
                        Stroke::new(1.0_f32, p.hairline),
                        StrokeKind::Inside,
                    );
                    let mc = m_rect.center();
                    let dot_col = if menu_btn.hovered() {
                        p.text
                    } else {
                        p.text_secondary
                    };
                    for dx in [-4.5_f32, 0.0, 4.5] {
                        ui.painter()
                            .circle_filled(Pos2::new(mc.x + dx, mc.y), 1.35, dot_col);
                    }
                    let menu_btn = menu_btn.on_hover_text(i18n.pick(
                        "更多操作（同步 / 日历浮窗 / 日报 / 命令面板）",
                        "More Actions (Sync / Flyout / Daily Summary / Commands)",
                    ));
                    if menu_btn.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(menu_id));
                    }
                    egui::popup_below_widget(
                        ui,
                        menu_id,
                        &menu_btn,
                        egui::PopupCloseBehavior::CloseOnClick,
                        |ui| {
                            ui.set_min_width(184.0);
                            let can_sync = app.sync_status != SyncStatus::Syncing;
                            if ui
                                .add_enabled(
                                    can_sync,
                                    egui::Button::new(i18n.pick("立即同步云端", "Sync Now"))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                if platform::has_saved_tokens() {
                                    app.trigger_all_syncs();
                                } else if !app.config.ics_subscriptions.is_empty() {
                                    app.trigger_ics_sync();
                                } else {
                                    app.connect_google_one_click();
                                }
                            }
                            if app.config.taskbar_calendar.enabled
                                && ui
                                    .add(
                                        egui::Button::new(format!(
                                            "{} ({})",
                                            i18n.pick("任务栏日历浮窗", "Taskbar Calendar Flyout"),
                                            app.config.taskbar_calendar.toggle_hotkey
                                        ))
                                        .frame(false),
                                    )
                                    .clicked()
                            {
                                crate::ui::taskbar_flyout::toggle_flyout(app);
                            }
                            if ui
                                .add(
                                    egui::Button::new(i18n.pick(
                                        "复制今日 Markdown 日报",
                                        "Copy Today's Summary",
                                    ))
                                    .frame(false),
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
                            if ui
                                .add(
                                    egui::Button::new(i18n.pick(
                                        "命令面板 (Ctrl+K)",
                                        "Command Palette (Ctrl+K)",
                                    ))
                                    .frame(false),
                                )
                                .clicked()
                            {
                                app.command_palette_open = true;
                                app.command_palette_focus = true;
                                app.command_palette_query.clear();
                                app.command_palette_index = 0;
                            }
                        },
                    );

                    // Primary `+ 添加` CTA (exact 26px height, pixel-aligned with `···` & `— □ ✕`)
                    if compact_accent_button(
                        ui,
                        Some(Icon::Plus),
                        i18n.pick("添加", "Add"),
                        p,
                    )
                    .clicked()
                    {
                        app.open_quick_add(app.active_tab == MainTab::Calendar);
                    }

                    // Compact Weather Pill (exact 26px height, icon + temp only)
                    if show_weather_pill && ui.available_width() >= 68.0 {
                        render_toolbar_weather_pill(app, ui, p);
                    }

                    // Living Focus Pill (exact 26px height, shown only while Pomodoro is active)
                    if show_pomo_pill && ui.available_width() >= 94.0 {
                        render_living_focus_pill(app, ui, p);
                    }
                },
            );
        });
}

#[derive(Clone, Copy)]
enum WindowCtlKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn paint_window_ctl_button(
    ui: &mut egui::Ui,
    kind: WindowCtlKind,
    p: Palette,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
    let is_close = matches!(kind, WindowCtlKind::Close);
    if resp.hovered() {
        let bg = if is_close { p.danger } else { p.card_hover };
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }
    let fg = if resp.hovered() && is_close {
        Color32::WHITE
    } else if resp.hovered() {
        p.text
    } else {
        p.muted
    };
    let c = rect.center();
    let s = Stroke::new(1.35_f32, fg);
    match kind {
        WindowCtlKind::Minimize => {
            ui.painter()
                .line_segment([Pos2::new(c.x - 4.5, c.y + 1.0), Pos2::new(c.x + 4.5, c.y + 1.0)], s);
        }
        WindowCtlKind::Maximize => {
            ui.painter().rect_stroke(
                Rect::from_center_size(c, Vec2::splat(8.5)),
                CornerRadius::same(2),
                s,
                StrokeKind::Inside,
            );
        }
        WindowCtlKind::Restore => {
            ui.painter().rect_stroke(
                Rect::from_center_size(Pos2::new(c.x - 1.2, c.y + 1.2), Vec2::splat(7.0)),
                CornerRadius::same(1),
                s,
                StrokeKind::Inside,
            );
            ui.painter().line_segment(
                [Pos2::new(c.x - 1.5, c.y - 4.0), Pos2::new(c.x + 4.5, c.y - 4.0)],
                s,
            );
            ui.painter().line_segment(
                [Pos2::new(c.x + 4.5, c.y - 4.0), Pos2::new(c.x + 4.5, c.y + 2.0)],
                s,
            );
        }
        WindowCtlKind::Close => {
            ui.painter()
                .line_segment([Pos2::new(c.x - 4.0, c.y - 4.0), Pos2::new(c.x + 4.0, c.y + 4.0)], s);
            ui.painter()
                .line_segment([Pos2::new(c.x + 4.0, c.y - 4.0), Pos2::new(c.x - 4.0, c.y + 4.0)], s);
        }
    }
    resp.on_hover_text(tooltip)
}

/// Interactive Today Overview companion card nestled in the lower sidebar:
/// - Click Header/Progress → jumps to List · Today
/// - Click Next Event → jumps to Calendar · Today
/// - Click Focus Footer → jumps to Focus Studio
fn render_sidebar_today_overview(
    app: &mut DeskDoApp,
    ui: &mut egui::Ui,
    p: Palette,
    today: NaiveDate,
) {
    let i18n = app.i18n();
    let today_active = app
        .cache
        .tasks
        .iter()
        .filter(|t| t.is_active() && t.due_date == Some(today))
        .count();
    let today_done = app
        .cache
        .tasks
        .iter()
        .filter(|t| {
            !t.deleted
                && t.is_completed()
                && (t.due_date == Some(today)
                    || t.completed_at
                        .map(|ts| ts.with_timezone(&Local).date_naive() == today)
                        .unwrap_or(false))
        })
        .count();
    let total = today_active + today_done;
    let pct = if total > 0 {
        (today_done as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let now_time = Local::now().time();
    let next_event = app
        .cache
        .all_events()
        .filter(|e| e.occurs_on(today) && !app.config.hidden_calendar_ids.contains(&e.calendar_id))
        .filter(|e| e.start_time.map(|st| st >= now_time).unwrap_or(true))
        .min_by_key(|e| (e.all_day, e.start_time))
        .cloned();

    let today_focus_mins: u64 = app
        .cache
        .pomodoro_history
        .iter()
        .filter(|r| r.finished_at.with_timezone(&Local).date_naive() == today)
        .map(|r| r.duration_minutes)
        .sum();

    egui::Frame::NONE
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(8, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;

            // 1. Clickable Header + Progress Block → Jump to List · Today
            let (hdr_rect, hdr_resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 32.0),
                Sense::click(),
            );
            if hdr_resp.hovered() {
                ui.painter()
                    .rect_filled(hdr_rect, CornerRadius::same(7), p.card_hover);
            }
            let title_g = ui.painter().layout_no_wrap(
                i18n.pick("今日概览", "Today").to_string(),
                egui::FontId::proportional(11.5),
                p.text,
            );
            ui.painter().galley(
                Pos2::new(hdr_rect.left() + 4.0, hdr_rect.top() + 3.0),
                title_g,
                p.text,
            );
            let ratio_txt = if total > 0 {
                format!("{today_done}/{total} · {}%", (pct * 100.0).round() as u32)
            } else {
                i18n.pick("轻松一天", "Clear day").to_string()
            };
            let ratio_g = ui.painter().layout_no_wrap(
                ratio_txt,
                egui::FontId::proportional(10.5),
                p.accent,
            );
            ui.painter().galley(
                Pos2::new(hdr_rect.right() - 4.0 - ratio_g.size().x, hdr_rect.top() + 4.0),
                ratio_g,
                p.accent,
            );

            // 4.5px rounded completion progress bar
            let bar_r = Rect::from_min_max(
                Pos2::new(hdr_rect.left() + 4.0, hdr_rect.bottom() - 8.0),
                Pos2::new(hdr_rect.right() - 4.0, hdr_rect.bottom() - 3.5),
            );
            ui.painter()
                .rect_filled(bar_r, CornerRadius::same(3), p.input_bg);
            if pct > 0.01 {
                let fill_r = Rect::from_min_size(
                    bar_r.min,
                    Vec2::new((bar_r.width() * pct).max(6.0), bar_r.height()),
                );
                ui.painter()
                    .rect_filled(fill_r, CornerRadius::same(3), p.accent);
            }
            if hdr_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(i18n.pick("点击查看今日待办", "View today's tasks"))
                .clicked()
            {
                app.sidebar_filter = SidebarFilter::Today;
                app.active_tab = MainTab::List;
            }

            // 2. Clickable Next Upcoming Event Row → Jump to Calendar · Today
            if let Some(ev) = next_event {
                let now_time = Local::now().time();
                let cd = ev.countdown_badge(today, now_time, i18n.is_zh());
                let time_txt = ev
                    .start_time
                    .map(|t| t.format("%H:%M").to_string())
                    .unwrap_or_else(|| i18n.pick("全天", "All-day").to_string());
                let ev_col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                let (ev_rect, ev_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 22.0),
                    Sense::click(),
                );
                if ev_resp.hovered() {
                    ui.painter()
                        .rect_filled(ev_rect, CornerRadius::same(6), p.card_hover);
                }
                let bar = Rect::from_center_size(
                    Pos2::new(ev_rect.left() + 6.0, ev_rect.center().y),
                    Vec2::new(2.5, 11.0),
                );
                ui.painter().rect_filled(bar, CornerRadius::same(1), ev_col);

                let mut right_limit = ev_rect.right() - 4.0;
                if let Some((cd_txt, is_now)) = cd {
                    let badge_c = if is_now { p.danger } else { p.accent };
                    let cd_g = ui.painter().layout_no_wrap(
                        cd_txt,
                        egui::FontId::proportional(9.5),
                        badge_c,
                    );
                    let bw = cd_g.size().x + 8.0;
                    let pill_r = Rect::from_center_size(
                        Pos2::new(ev_rect.right() - 3.0 - bw * 0.5, ev_rect.center().y),
                        Vec2::new(bw, 15.0),
                    );
                    ui.painter().rect_filled(
                        pill_r,
                        CornerRadius::same(5),
                        Palette::with_alpha(badge_c, 0.14),
                    );
                    ui.painter().galley(
                        Pos2::new(
                            pill_r.center().x - cd_g.size().x * 0.5,
                            pill_r.center().y - cd_g.size().y * 0.5,
                        ),
                        cd_g,
                        badge_c,
                    );
                    right_limit = pill_r.left() - 4.0;
                }

                let text_rect = Rect::from_min_max(
                    Pos2::new(ev_rect.left() + 12.0, ev_rect.top()),
                    Pos2::new(right_limit.max(ev_rect.left() + 24.0), ev_rect.bottom()),
                );
                let ev_g = ui.painter().layout_no_wrap(
                    format!("{time_txt} {}", ev.summary),
                    egui::FontId::proportional(11.0),
                    p.text_secondary,
                );
                ui.painter().with_clip_rect(text_rect).galley(
                    Pos2::new(text_rect.left(), ev_rect.center().y - ev_g.size().y * 0.5),
                    ev_g,
                    p.text_secondary,
                );

                if ev_resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(i18n.pick("点击在日历中查看", "Open in Calendar"))
                    .clicked()
                {
                    app.main_selected_date = today;
                    app.active_tab = MainTab::Calendar;
                }
            }

            // 3. Clickable Focus Footer Row → Jump to Focus Studio
            let (foc_rect, foc_resp) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), 22.0),
                Sense::click(),
            );
            if foc_resp.hovered() {
                ui.painter()
                    .rect_filled(foc_rect, CornerRadius::same(6), p.card_hover);
            }
            let focus_lbl = if i18n.is_zh() {
                format!("今日专注 {}m", today_focus_mins)
            } else {
                format!("Focus {}m", today_focus_mins)
            };
            let foc_g = ui.painter().layout_no_wrap(
                focus_lbl,
                egui::FontId::proportional(10.5),
                p.muted,
            );
            ui.painter().galley(
                Pos2::new(foc_rect.left() + 4.0, foc_rect.center().y - foc_g.size().y * 0.5),
                foc_g,
                p.muted,
            );
            let go_g = ui.painter().layout_no_wrap(
                i18n.pick("专注 ›", "Focus ›").to_string(),
                egui::FontId::proportional(10.5),
                p.accent,
            );
            ui.painter().galley(
                Pos2::new(
                    foc_rect.right() - 4.0 - go_g.size().x,
                    foc_rect.center().y - go_g.size().y * 0.5,
                ),
                go_g,
                p.accent,
            );
            if foc_resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(i18n.pick("点击进入专注工作台", "Open Focus Studio"))
                .clicked()
            {
                app.active_tab = MainTab::Focus;
            }
        });
}

fn compute_sync_summary(app: &DeskDoApp, p: Palette) -> (String, Color32) {
    let i18n = app.i18n();
    match &app.sync_status {
        SyncStatus::Authenticating => (
            i18n.pick("授权中", "Auth...").to_string(),
            p.warning,
        ),
        SyncStatus::Syncing => (
            i18n.pick("同步中", "Syncing").to_string(),
            p.accent,
        ),
        SyncStatus::Offline(_) => (
            format!(
                "{}({})",
                i18n.pick("离线", "Offline"),
                app.cache.pending_ops.len()
            ),
            p.warning,
        ),
        SyncStatus::Error(_) => (
            i18n.pick("异常", "Error").to_string(),
            p.danger,
        ),
        SyncStatus::Idle => {
            if !platform::has_saved_tokens() {
                (i18n.pick("本地模式", "Local").to_string(), p.muted)
            } else if let Some(ts) = app.cache.last_sync_utc {
                let age_secs = (Utc::now() - ts).num_seconds().max(0);
                if age_secs < 60 {
                    (i18n.pick("刚刚", "Just now").to_string(), p.success)
                } else {
                    let local = ts.with_timezone(&Local);
                    (local.format("%H:%M").to_string(), p.success)
                }
            } else if !app.cache.pending_ops.is_empty() {
                (
                    format!(
                        "{}{}",
                        app.cache.pending_ops.len(),
                        i18n.pick("待传", "q")
                    ),
                    p.warning,
                )
            } else {
                (i18n.pick("已连接", "Ready").to_string(), p.success)
            }
        }
    }
}

/// Strictly single-line horizontal sync status row ("已同步  刚刚") — NEVER wraps characters vertically.
fn render_sidebar_sync_status_row(
    ui: &mut egui::Ui,
    app: &mut DeskDoApp,
    short_label: &str,
    dot_color: Color32,
    p: Palette,
) {
    let i18n = app.i18n();
    let desired = Vec2::new(ui.available_width(), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let bg = if app.show_sync_panel {
        p.accent_soft
    } else if resp.hovered() {
        p.card_hover
    } else {
        p.card_bg
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), bg);

    // Leading live status dot + concise left label (never collides with right timestamp)
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 12.0, rect.center().y), 3.3, dot_color);

    let left_text = if platform::has_saved_tokens() {
        i18n.pick("已同步", "Synced")
    } else {
        i18n.pick("同步状态", "Sync")
    };
    ui.painter().text(
        Pos2::new(rect.left() + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        left_text,
        egui::FontId::proportional(11.5),
        if app.show_sync_panel {
            p.text
        } else {
            p.text_secondary
        },
    );

    // Right-aligned single-line horizontal timestamp/state ("刚刚" / "14:20" / "本地模式")
    let galley = ui.painter().layout_no_wrap(
        short_label.to_string(),
        egui::FontId::proportional(11.0),
        dot_color,
    );
    let text_right = rect.right() - 10.0;
    let text_left = (text_right - galley.size().x).max(rect.left() + 74.0);
    ui.painter().galley(
        Pos2::new(text_left, rect.center().y - galley.size().y * 0.5),
        galley,
        dot_color,
    );

    if resp
        .on_hover_text(i18n.pick(
            "查看云端同步详情、离线队列、.ics 订阅与日志",
            "View sync status, offline queue, .ics feeds & logs",
        ))
        .clicked()
    {
        app.show_sync_panel = !app.show_sync_panel;
    }
}

fn render_sync_status_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let mut open = app.show_sync_panel;
    let mut should_close = false;
    let (short_status, dot_col) = compute_sync_summary(app, p);
    let has_tokens = platform::has_saved_tokens();
    let busy = matches!(
        app.sync_status,
        SyncStatus::Authenticating | SyncStatus::Syncing
    );

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(340.0, 440.0);
    let max_h = (screen.y - 48.0).clamp(260.0, 440.0);

    egui::Window::new(i18n.pick("同步状态 · Sync Status", "Sync Status"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(win_w)
        .max_width(win_w)
        .max_height(max_h)
        .frame(
            egui::Frame::NONE
                .fill(p.card_bg)
                .stroke(Stroke::new(1.1_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width((win_w - 36.0).max(300.0));
            egui::ScrollArea::vertical()
                .id_salt("sync_status_modal_scroll")
                .auto_shrink([false, true])
                .max_height((max_h - 48.0).max(200.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
            // Connection summary card
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                        paint_icon(ui.painter(), r, Icon::Cloud, dot_col);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let mode_title = if has_tokens {
                                app.cache
                                    .account_email
                                    .clone()
                                    .unwrap_or_else(|| i18n.pick("Google 账号已连接", "Google Connected").to_string())
                            } else {
                                i18n.pick("纯本地离线模式（未连接 Google）", "Local Offline Mode").to_string()
                            };
                            ui.label(RichText::new(mode_title).size(13.5).strong().color(p.text));
                            let last_sync = app
                                .cache
                                .last_sync_utc
                                .map(|ts| ts.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string())
                                .unwrap_or_else(|| i18n.pick("尚未同步", "Never synced").to_string());
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}: {}",
                                    short_status,
                                    i18n.pick("上次同步", "Last sync"),
                                    last_sync
                                ))
                                .size(12.5)
                                .color(p.muted),
                            );
                        });
                    });
                });

            ui.add_space(10.0);

            // Live metrics grid
            let pending_cnt = app.cache.pending_ops.len();
            let ics_enabled = app
                .config
                .ics_subscriptions
                .iter()
                .filter(|s| s.enabled)
                .count();
            let ics_events_cnt = app.cache.ics_events.len();

            ui.columns(3, |cols| {
                let metrics = [
                    (
                        i18n.pick("待同步队列", "Pending Queue"),
                        pending_cnt.to_string(),
                        if pending_cnt > 0 { p.warning } else { p.success },
                    ),
                    (
                        i18n.pick("活跃待办 / 日程", "Tasks / Events"),
                        format!(
                            "{} / {}",
                            app.cache.tasks.iter().filter(|t| t.is_active()).count(),
                            app.cache.events.len()
                        ),
                        p.accent,
                    ),
                    (
                        i18n.pick(".ics 订阅日程", ".ics Feeds"),
                        format!("{ics_enabled} ({ics_events_cnt})"),
                        p.text_secondary,
                    ),
                ];
                for (i, (label, value, col)) in metrics.iter().enumerate() {
                    egui::Frame::NONE
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(8, 7))
                        .show(&mut cols[i], |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(*label).size(10.5).color(p.muted));
                            ui.label(RichText::new(value).size(13.5).strong().color(*col));
                        });
                }
            });

            if let SyncStatus::Error(err) | SyncStatus::Offline(err) = &app.sync_status {
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(Palette::with_alpha(p.danger, 0.12))
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.danger, 0.45)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(err).size(12.5).color(p.danger)).wrap(),
                        );
                    });
            }

            if pending_cnt > 0 {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(i18n.pick(
                        "待上传本地更改将在网络恢复或点击「立即同步」后自动推送至 Google。",
                        "Queued local changes will push automatically on the next sync.",
                    ))
                    .size(11.0)
                    .color(p.muted),
                );
            }

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if has_tokens {
                    if accent_button(
                        ui,
                        Some(Icon::Sync),
                        i18n.pick("立即同步", "Sync Now"),
                        p,
                    )
                    .clicked()
                        && !busy
                    {
                        app.trigger_sync();
                    }
                } else if accent_button(
                    ui,
                    Some(Icon::Sync),
                    i18n.pick("连接 Google 账号", "Connect Google"),
                    p,
                )
                .clicked()
                    && !busy
                {
                    app.connect_google_one_click();
                }

                if !app.config.ics_subscriptions.is_empty()
                    && surface_button(
                        ui,
                        Some(Icon::Calendar),
                        i18n.pick("刷新 .ics 订阅", "Refresh .ics"),
                        true,
                        p,
                    )
                    .clicked()
                {
                    app.trigger_ics_sync();
                }

                if surface_button(
                    ui,
                    None,
                    i18n.pick("打开 deskdo.log", "Open Log"),
                    true,
                    p,
                )
                .clicked()
                {
                    let log_file = app.store.data_dir().join(crate::logging::LOG_FILE_NAME);
                    let _ = open::that(log_file);
                }

                if surface_button(
                    ui,
                    Some(Icon::Settings),
                    i18n.pick("账号与设置", "Settings"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.show_settings = true;
                    app.settings_tab = crate::ui::SettingsTab::Account;
                    should_close = true;
                }
            });
                });
        });

    if should_close {
        open = false;
    }
    app.show_sync_panel = open;
}

fn render_pomodoro_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let today = Local::now().date_naive();
    let mode = app.pomodoro_modal;
    let mut open = mode != PomodoroModalMode::Closed;
    let mut close_now = false;

    let win_title = match mode {
        PomodoroModalMode::PickTask => i18n.pick("番茄专注 · 选择清单任务", "Pomodoro · Pick a Task"),
        PomodoroModalMode::CompleteSession => {
            i18n.pick("番茄专注完成 · 记录完成任务", "Focus Complete · Log Task")
        }
        PomodoroModalMode::Closed => return,
    };

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(380.0, 520.0);
    let max_h = (screen.y - 44.0).clamp(320.0, 490.0);

    egui::Window::new(win_title)
        .open(&mut open)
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
            egui::ScrollArea::vertical()
                .id_salt(("pomodoro_modal_outer_scroll", mode as u8))
                .auto_shrink([false, true])
                .max_height((max_h - 48.0).max(260.0))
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
                                        RichText::new(ts.to_string()).size(10.5).color(p.muted),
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

    if !open || close_now {
        app.pomodoro_modal = PomodoroModalMode::Closed;
    }
}

fn filtered_tasks(app: &DeskDoApp, today: NaiveDate) -> Vec<&TaskItem> {
    let tomorrow = today + Duration::days(1);
    let q = app.search_query.trim().to_lowercase();
    let show_completed = app.config.show_completed_tasks;
    let filter = &app.sidebar_filter;

    app.cache.sorted_tasks_by(app.task_sort_mode, |t| {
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

    let all_items: Vec<TaskItem> = filtered_tasks(app, today).into_iter().cloned().collect();
    let all_overdue_in_today: Vec<TaskItem> = if app.sidebar_filter == SidebarFilter::Today {
        let q = app.search_query.trim().to_lowercase();
        app.cache
            .sorted_tasks_by(app.task_sort_mode, |t| {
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

    // Auto-extract unique `#tags` from visible tasks in this view
    let mut tag_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for t in all_items.iter().chain(all_overdue_in_today.iter()) {
        for tag in t.extract_tags() {
            *tag_counts.entry(tag).or_insert(0) += 1;
        }
    }
    if let Some(ref active_tag) = app.selected_tag_filter {
        if !tag_counts.contains_key(active_tag) {
            app.selected_tag_filter = None;
        }
    }
    let tag_filter = app.selected_tag_filter.clone();
    let matches_tag = |t: &TaskItem| -> bool {
        match tag_filter.as_deref() {
            None => true,
            Some(tf) => t.extract_tags().iter().any(|tg| tg == tf),
        }
    };
    let items: Vec<TaskItem> = all_items.into_iter().filter(&matches_tag).collect();
    let overdue_in_today: Vec<TaskItem> = all_overdue_in_today
        .into_iter()
        .filter(&matches_tag)
        .collect();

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

    // Precompute summary metrics (including total estimate & focused minutes)
    let total_est_mins: u32 = top_overdue
        .iter()
        .chain(top_items.iter())
        .filter(|t| t.is_active())
        .filter_map(|t| t.estimate_minutes)
        .sum();
    let total_spent_mins: u32 = top_overdue
        .iter()
        .chain(top_items.iter())
        .map(|t| t.focused_minutes)
        .sum();

    // Pure keyboard flow when no text box or modal has focus (↑/↓ move, Space done, Enter open, P pin, F focus, Delete undoable)
    let modal_open = app.quick_add.open
        || app.show_settings
        || app.command_palette_open
        || app.pomodoro_modal != PomodoroModalMode::Closed;
    if !modal_open && !ui.ctx().wants_keyboard_input() && total_visible > 0 {
        let ordered: Vec<&TaskItem> = top_overdue.iter().chain(top_items.iter()).collect();
        let cur_idx = app
            .list_focused_task_id
            .as_deref()
            .and_then(|fid| ordered.iter().position(|t| t.id == fid));
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
            let next_i = match cur_idx {
                Some(i) => (i + 1).min(ordered.len() - 1),
                None => 0,
            };
            app.list_focused_task_id = Some(ordered[next_i].id.clone());
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
            let next_i = match cur_idx {
                Some(i) => i.saturating_sub(1),
                None => ordered.len().saturating_sub(1),
            };
            app.list_focused_task_id = Some(ordered[next_i].id.clone());
        } else if let Some(idx) = cur_idx {
            let focused_task = ordered[idx].clone();
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                app.toggle_task_complete(&focused_task.id, 5);
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                app.open_task_detail(&focused_task);
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::P)) {
                app.cache
                    .toggle_task_pin(&focused_task.id, platform::has_saved_tokens());
                app.save_cache();
                app.trigger_all_syncs();
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F)) {
                app.pomodoro
                    .focus_on_task_with_id(Some(focused_task.id.clone()), focused_task.title.clone());
                app.sync_tray_tooltip();
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)) {
                app.delete_task_with_undo(&focused_task.id, 8);
            }
        }
    }

    let completed_in_view = app
        .cache
        .tasks
        .iter()
        .filter(|t| {
            !t.deleted
                && t.is_completed()
                && match &app.sidebar_filter {
                    SidebarFilter::Today => t.due_date == Some(today),
                    SidebarFilter::Tomorrow => t.due_date == Some(today + Duration::days(1)),
                    SidebarFilter::Overdue => false,
                    SidebarFilter::AllTasks => true,
                    SidebarFilter::Archive => true,
                    SidebarFilter::List(id) => &t.list_id == id,
                }
        })
        .count();
    let active_in_view = top_items.iter().filter(|t| t.is_active()).count()
        + top_overdue.iter().filter(|t| t.is_active()).count();
    let today_active_count = app
        .cache
        .tasks
        .iter()
        .filter(|t| t.is_active() && t.due_date == Some(today))
        .count();
    let today_events_count = app
        .cache
        .all_events()
        .filter(|e| {
            e.occurs_on(today) && !app.config.hidden_calendar_ids.contains(&e.calendar_id)
        })
        .count();
    let weekday_zh = match today.weekday() {
        chrono::Weekday::Mon => "星期一",
        chrono::Weekday::Tue => "星期二",
        chrono::Weekday::Wed => "星期三",
        chrono::Weekday::Thu => "星期四",
        chrono::Weekday::Fri => "星期五",
        chrono::Weekday::Sat => "星期六",
        chrono::Weekday::Sun => "星期日",
    };

    // Editorial Header: Date Eyebrow + Title + Summary Counters + Completed Pill
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let eyebrow = if i18n.is_zh() {
                format!("{}月{}日 {}", today.month(), today.day(), weekday_zh)
            } else {
                today.format("%a, %b %d").to_string()
            };
            ui.label(RichText::new(eyebrow).size(12.5).color(p.muted));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(&heading).font(semibold_font(22.0)).color(p.text));
                let mut summary = if i18n.is_zh() {
                    format!(
                        "{active_in_view} 未完成 · {today_active_count} 今天 · {today_events_count} 日程"
                    )
                } else {
                    format!(
                        "{active_in_view} active · {today_active_count} today · {today_events_count} events"
                    )
                };
                if total_est_mins > 0 || total_spent_mins > 0 {
                    if i18n.is_zh() {
                        summary.push_str(&format!(" · 预估 {total_est_mins}m / 实耗 {total_spent_mins}m"));
                    } else {
                        summary.push_str(&format!(" · Est {total_est_mins}m / Spent {total_spent_mins}m"));
                    }
                }
                ui.label(RichText::new(summary).size(12.0).color(p.muted));
            });
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if app.sidebar_filter != SidebarFilter::Archive
                && app.sidebar_filter != SidebarFilter::Overdue
            {
                let active_pill = app.config.show_completed_tasks;
                let pill_label = if i18n.is_zh() {
                    format!("已完成 ({completed_in_view})")
                } else {
                    format!("Completed ({completed_in_view})")
                };
                let pill_btn = egui::Button::new(
                    RichText::new(pill_label)
                        .size(12.5)
                        .color(if active_pill { p.accent } else { p.text_secondary }),
                )
                .fill(if active_pill {
                    p.accent_soft
                } else {
                    p.card_bg
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if active_pill {
                        Palette::with_alpha(p.accent, 0.55)
                    } else {
                        p.hairline
                    },
                ))
                .corner_radius(CornerRadius::same(14));
                if ui.add(pill_btn).clicked() {
                    app.config.show_completed_tasks = !app.config.show_completed_tasks;
                    app.save_config();
                }
            }

            // Multi-select batch mode toggle pill
            if app.sidebar_filter != SidebarFilter::Archive {
                let batch_active = app.batch_select_mode || !app.selected_task_ids.is_empty();
                let batch_lbl = if !app.selected_task_ids.is_empty() {
                    if i18n.is_zh() {
                        format!("多选 ({})", app.selected_task_ids.len())
                    } else {
                        format!("Select ({})", app.selected_task_ids.len())
                    }
                } else {
                    i18n.pick("多选", "Select").to_string()
                };
                if pill_chip(ui, &batch_lbl, batch_active, p)
                    .on_hover_text(i18n.pick(
                        "开启多选模式（也支持 Ctrl+点击卡片快速多选）",
                        "Toggle multi-select batch actions (or Ctrl+Click cards)",
                    ))
                    .clicked()
                {
                    if batch_active {
                        app.batch_select_mode = false;
                        app.selected_task_ids.clear();
                    } else {
                        app.batch_select_mode = true;
                    }
                }
            }

            // Lightweight Task Sort Toggle Pill (Smart / DueDate / Priority / Quadrant)
            if app.sidebar_filter != SidebarFilter::Archive {
                let sort_lbl = format!(
                    "{}: {}",
                    i18n.pick("排序", "Sort"),
                    app.task_sort_mode.label(i18n.is_zh())
                );
                let sort_btn = egui::Button::new(
                    RichText::new(sort_lbl).size(12.5).color(p.text_secondary),
                )
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(14));
                if ui
                    .add(sort_btn)
                    .on_hover_text(i18n.pick(
                        "点击切换排序方式：智能 / 截止日期 / 优先级 / 四象限",
                        "Click to cycle sort: Smart / Due Date / Priority / Quadrant",
                    ))
                    .clicked()
                {
                    let all = crate::model::TaskSortMode::ALL;
                    let idx = all
                        .iter()
                        .position(|m| *m == app.task_sort_mode)
                        .unwrap_or(0);
                    app.task_sort_mode = all[(idx + 1) % all.len()];
                }
            }

            // Overdue view direct batch-reschedule buttons
            if app.sidebar_filter == SidebarFilter::Overdue && !top_items.is_empty() {
                if surface_button(
                    ui,
                    None,
                    i18n.pick("全部顺延到明天", "Move All → Tomorrow"),
                    true,
                    p,
                )
                .clicked()
                {
                    let n = app.cache.reschedule_overdue_tasks(
                        today,
                        today + Duration::days(1),
                        platform::has_saved_tokens(),
                    );
                    if n > 0 {
                        app.save_cache();
                        app.trigger_sync();
                        app.set_banner(if i18n.is_zh() {
                            format!("已将 {n} 项过期任务顺延至明天")
                        } else {
                            format!("Moved {n} overdue tasks to tomorrow")
                        });
                    }
                }
                if accent_button(
                    ui,
                    Some(Icon::Calendar),
                    i18n.pick("全部顺延到今天", "Move All → Today"),
                    p,
                )
                .clicked()
                {
                    let n = app.cache.reschedule_overdue_tasks(
                        today,
                        today,
                        platform::has_saved_tokens(),
                    );
                    if n > 0 {
                        app.save_cache();
                        app.trigger_sync();
                        app.set_banner(if i18n.is_zh() {
                            format!("已将 {n} 项过期任务顺延至今天")
                        } else {
                            format!("Moved {n} overdue tasks to today")
                        });
                    }
                }
            }
        });
    });

    ui.add_space(10.0);

    // Inline Quick-Add Bar inside List View (NLP + manual Date / Time / Repeat / Priority pickers)
    if app.sidebar_filter != SidebarFilter::Archive {
        let has_manual_overrides = app.inline_list_date.is_some()
            || app.inline_list_time.is_some()
            || app.inline_list_recurrence != TaskRecurrence::None
            || app.inline_list_priority.is_some();
        let is_zh = i18n.is_zh();
        let tomorrow = today + Duration::days(1);

        egui::Frame::NONE
            .fill(p.card_bg)
            .stroke(Stroke::new(
                1.0_f32,
                if app.inline_list_manual_open || has_manual_overrides {
                    Palette::with_alpha(p.accent, 0.45)
                } else {
                    p.hairline
                },
            ))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                let mut submit_inline = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (pr, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(ui.painter(), pr, Icon::Plus, p.accent);
                    let toggle_lbl = if has_manual_overrides {
                        i18n.pick("已设选项", "Options ●")
                    } else if app.inline_list_manual_open {
                        i18n.pick("收起选项", "Hide")
                    } else {
                        i18n.pick("日期/时间/重复", "Date / Time")
                    };
                    let right_reserved = if is_zh { 166.0 } else { 154.0 };
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut app.inline_list_quick_add)
                            .frame(false)
                            .font(egui::FontId::proportional(12.5))
                            .desired_width((ui.available_width() - right_reserved).max(120.0))
                            .hint_text(soft_hint(
                                i18n.pick(
                                    "添加任务（支持 14:30+开会、2027年3月15日、每周一，或右侧手动选）...",
                                    "Add a task (e.g. 14:30+Standup, 2027-03-15, every Mon)...",
                                ),
                                12.5,
                                p,
                            )),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit_inline = true;
                    }
                    if compact_chip_button(
                        ui,
                        Some(Icon::Calendar),
                        toggle_lbl,
                        24.0,
                        11.0,
                        if app.inline_list_manual_open || has_manual_overrides {
                            p.accent_soft
                        } else {
                            p.sidebar_bg
                        },
                        p.card_hover,
                        if app.inline_list_manual_open || has_manual_overrides {
                            p.accent
                        } else {
                            p.text_secondary
                        },
                        Stroke::new(
                            1.0_f32,
                            if app.inline_list_manual_open || has_manual_overrides {
                                Palette::with_alpha(p.accent, 0.38)
                            } else {
                                p.hairline
                            },
                        ),
                    )
                    .clicked()
                    {
                        app.inline_list_manual_open = !app.inline_list_manual_open;
                    }
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.pick("添加", "Add"),
                        24.0,
                        12.0,
                        p.accent_soft,
                        Palette::with_alpha(p.accent, 0.24),
                        p.accent,
                        Stroke::NONE,
                    )
                    .clicked()
                    {
                        submit_inline = true;
                    }
                });

                if app.inline_list_manual_open || has_manual_overrides {
                    ui.add_space(7.0);
                    paint_hairline(ui, p.hairline);
                    ui.add_space(7.0);

                    // Row 1: Date (Today / Tomorrow / Date Picker / No Date) + Time (Now / Time Picker / No Time)
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(i18n.pick("日期", "Date"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        let is_today = app.inline_list_date == Some(today);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.today(),
                            24.0,
                            11.5,
                            if is_today { p.accent_soft } else { p.sidebar_bg },
                            p.card_hover,
                            if is_today { p.accent } else { p.text_secondary },
                            Stroke::new(
                                1.0_f32,
                                if is_today {
                                    Palette::with_alpha(p.accent, 0.42)
                                } else {
                                    p.hairline
                                },
                            ),
                        )
                        .clicked()
                        {
                            app.inline_list_date = if is_today { None } else { Some(today) };
                        }
                        let is_tmrw = app.inline_list_date == Some(tomorrow);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.tomorrow(),
                            24.0,
                            11.5,
                            if is_tmrw { p.accent_soft } else { p.sidebar_bg },
                            p.card_hover,
                            if is_tmrw { p.accent } else { p.text_secondary },
                            Stroke::new(
                                1.0_f32,
                                if is_tmrw {
                                    Palette::with_alpha(p.accent, 0.42)
                                } else {
                                    p.hairline
                                },
                            ),
                        )
                        .clicked()
                        {
                            app.inline_list_date = if is_tmrw { None } else { Some(tomorrow) };
                        }
                        date_picker_popup_button(
                            ui,
                            "list_inline_date",
                            &mut app.inline_list_date,
                            true,
                            is_zh,
                            p,
                        );
                        if app.inline_list_date.is_some()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("无日期", "Clear"),
                                24.0,
                                11.0,
                                Color32::TRANSPARENT,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.hairline),
                            )
                            .clicked()
                        {
                            app.inline_list_date = None;
                        }

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(i18n.pick("时间", "Time"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("当前时间", "Now"),
                            24.0,
                            11.5,
                            p.sidebar_bg,
                            p.card_hover,
                            p.text_secondary,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            let now = Local::now().time();
                            app.inline_list_time =
                                NaiveTime::from_hms_opt(now.hour(), now.minute(), 0);
                        }
                        time_picker_popup_button(
                            ui,
                            "list_inline_time",
                            &mut app.inline_list_time,
                            i18n.pick("不设时间", "No time"),
                            is_zh,
                            p,
                        );
                        if app.inline_list_time.is_some()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("不设时间", "Clear"),
                                24.0,
                                11.0,
                                Color32::TRANSPARENT,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.hairline),
                            )
                            .clicked()
                        {
                            app.inline_list_time = None;
                        }
                    });

                    ui.add_space(5.0);
                    // Row 2: Repeat + Priority
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(
                            RichText::new(i18n.pick("重复", "Repeat"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        for rec in TaskRecurrence::ALL.iter().copied() {
                            let active = app.inline_list_recurrence == rec;
                            if compact_chip_button(
                                ui,
                                if rec != TaskRecurrence::None {
                                    Some(Icon::Repeat)
                                } else {
                                    None
                                },
                                rec.label(is_zh),
                                22.0,
                                11.0,
                                if active { p.accent_soft } else { p.sidebar_bg },
                                p.card_hover,
                                if active { p.accent } else { p.text_secondary },
                                Stroke::new(
                                    1.0_f32,
                                    if active {
                                        Palette::with_alpha(p.accent, 0.42)
                                    } else {
                                        p.hairline
                                    },
                                ),
                            )
                            .clicked()
                            {
                                app.inline_list_recurrence = rec;
                            }
                        }

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(i18n.pick("优先级", "Priority"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        for prio in TaskPriority::ALL.iter().copied() {
                            let active = app.inline_list_priority == Some(prio);
                            let pc = priority_color(prio, p);
                            if compact_chip_button(
                                ui,
                                None,
                                i18n.priority_label(prio),
                                22.0,
                                11.0,
                                if active {
                                    Palette::with_alpha(pc, 0.16)
                                } else {
                                    p.sidebar_bg
                                },
                                p.card_hover,
                                if active { pc } else { p.text_secondary },
                                Stroke::new(
                                    1.0_f32,
                                    if active {
                                        Palette::with_alpha(pc, 0.45)
                                    } else {
                                        p.hairline
                                    },
                                ),
                            )
                            .clicked()
                            {
                                app.inline_list_priority =
                                    if active { None } else { Some(prio) };
                            }
                        }
                    });
                }

                if submit_inline && !app.inline_list_quick_add.trim().is_empty() {
                    let raw = app.inline_list_quick_add.trim().to_string();
                    app.inline_list_quick_add.clear();
                    let default_date = match &app.sidebar_filter {
                        SidebarFilter::Today => Some(today),
                        SidebarFilter::Tomorrow => Some(today + Duration::days(1)),
                        _ => None,
                    };
                    let fallback_list = match &app.sidebar_filter {
                        SidebarFilter::List(id) => Some(id.clone()),
                        _ => None,
                    };
                    let manual_rec = if app.inline_list_recurrence != TaskRecurrence::None {
                        Some(app.inline_list_recurrence)
                    } else {
                        None
                    };
                    if app
                        .cache
                        .add_task_from_quick_text_with_overrides(
                            &raw,
                            today,
                            fallback_list,
                            default_date,
                            None,
                            app.inline_list_date,
                            app.inline_list_time,
                            manual_rec,
                            app.inline_list_priority,
                            platform::has_saved_tokens(),
                        )
                        .is_some()
                    {
                        app.inline_list_date = None;
                        app.inline_list_time = None;
                        app.inline_list_recurrence = TaskRecurrence::None;
                        app.inline_list_priority = None;
                        app.save_cache();
                        app.trigger_sync();
                    }
                }
            });
        ui.add_space(6.0);
    }

    // Auto-extracted `#tag` filter bar (zero extra setup — type `#tag` in any task title or note!)
    if !tag_counts.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
            if pill_chip(
                ui,
                i18n.pick("全部标签", "All Tags"),
                app.selected_tag_filter.is_none(),
                p,
            )
            .clicked()
            {
                app.selected_tag_filter = None;
            }
            for (tag, cnt) in &tag_counts {
                let active = app.selected_tag_filter.as_deref() == Some(tag.as_str());
                let lbl = format!("{tag} ({cnt})");
                if pill_chip(ui, &lbl, active, p).clicked() {
                    app.selected_tag_filter = if active { None } else { Some(tag.clone()) };
                }
            }
            ui.label(
                RichText::new(i18n.pick(
                    "↑↓ 选择 · Space 完成 · Enter 详情 · P 置顶 · F 专注",
                    "↑↓ Nav · Space Done · Enter Edit · P Pin · F Focus",
                ))
                .size(10.5)
                .color(p.muted),
            );
        });
        ui.add_space(6.0);
    }

    if total_visible == 0 {
        render_vector_empty_state(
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

    if !is_archive && (app.batch_select_mode || !app.selected_task_ids.is_empty()) {
        let sel_ids: Vec<String> = app.selected_task_ids.iter().cloned().collect();
        let sel_cnt = sel_ids.len();
        egui::Frame::NONE
            .fill(p.accent_soft)
            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.45)))
            .corner_radius(CornerRadius::same(11))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    ui.label(
                        RichText::new(if i18n.is_zh() {
                            format!("已选 {sel_cnt} 项")
                        } else {
                            format!("{sel_cnt} selected")
                        })
                        .size(12.0)
                        .strong()
                        .color(p.accent),
                    );
                    if compact_chip_button(
                        ui,
                        None,
                        i18n.pick("全选", "All"),
                        22.0,
                        11.0,
                        p.card_bg,
                        p.card_hover,
                        p.text,
                        Stroke::new(1.0_f32, p.hairline),
                    )
                    .clicked()
                    {
                        for t in top_overdue.iter().chain(top_items.iter()) {
                            app.selected_task_ids.insert(t.id.clone());
                        }
                    }
                    if sel_cnt > 0 {
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("→ 今天", "→ Today"),
                            22.0,
                            11.0,
                            p.card_bg,
                            p.card_hover,
                            p.text,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            let n = app.cache.batch_set_due_date(
                                &sel_ids,
                                Some(today),
                                platform::has_saved_tokens(),
                            );
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已将 {n} 项任务移至今天")
                            } else {
                                format!("Moved {n} tasks to Today")
                            });
                        }
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("→ 明天", "→ Tmrw"),
                            22.0,
                            11.0,
                            p.card_bg,
                            p.card_hover,
                            p.text,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            let n = app.cache.batch_set_due_date(
                                &sel_ids,
                                Some(today + Duration::days(1)),
                                platform::has_saved_tokens(),
                            );
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已将 {n} 项任务移至明天")
                            } else {
                                format!("Moved {n} tasks to Tomorrow")
                            });
                        }
                        let list_opts: Vec<(String, String, Option<Color32>)> = app
                            .cache
                            .task_lists
                            .iter()
                            .enumerate()
                            .map(|(idx, l)| {
                                (l.id.clone(), l.title.clone(), Some(list_dot_color(idx, p)))
                            })
                            .collect();
                        if let Some(target_list_id) = crate::ui::components::modern_dropdown(
                            ui,
                            "batch_move_list_dd",
                            "",
                            i18n.pick("移动到清单", "Move List"),
                            None,
                            &list_opts,
                            110.0,
                            p,
                        ) {
                            let n = app.cache.batch_move_to_list(
                                &sel_ids,
                                &target_list_id,
                                platform::has_saved_tokens(),
                            );
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已将 {n} 项任务移动到目标清单")
                            } else {
                                format!("Moved {n} tasks to list")
                            });
                        }
                        if compact_chip_button(
                            ui,
                            Some(Icon::Check),
                            i18n.pick("完成", "Complete"),
                            22.0,
                            11.0,
                            Palette::with_alpha(p.success, 0.16),
                            Palette::with_alpha(p.success, 0.28),
                            p.success,
                            Stroke::NONE,
                        )
                        .clicked()
                        {
                            let n = app
                                .cache
                                .batch_complete_tasks(&sel_ids, platform::has_saved_tokens());
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已批量完成 {n} 项任务")
                            } else {
                                format!("Completed {n} tasks")
                            });
                        }
                        if compact_chip_button(
                            ui,
                            Some(Icon::Trash),
                            i18n.pick("删除", "Delete"),
                            22.0,
                            11.0,
                            Palette::with_alpha(p.danger, 0.16),
                            Palette::with_alpha(p.danger, 0.28),
                            p.danger,
                            Stroke::NONE,
                        )
                        .clicked()
                        {
                            let n = app
                                .cache
                                .batch_delete_tasks(&sel_ids, platform::has_saved_tokens());
                            app.selected_task_ids.clear();
                            app.batch_select_mode = false;
                            app.save_cache();
                            app.trigger_sync();
                            app.set_banner(if i18n.is_zh() {
                                format!("已批量删除 {n} 项任务（可在归档中恢复）")
                            } else {
                                format!("Deleted {n} tasks (restorable from Archive)")
                            });
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if compact_chip_button(
                            ui,
                            Some(Icon::Close),
                            i18n.pick("退出多选", "Done"),
                            22.0,
                            11.0,
                            p.card_bg,
                            p.card_hover,
                            p.muted,
                            Stroke::new(1.0_f32, p.hairline),
                        )
                        .clicked()
                        {
                            app.batch_select_mode = false;
                            app.selected_task_ids.clear();
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    egui::ScrollArea::vertical()
        .id_salt("main_task_list_scroll")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            if !top_overdue.is_empty() {
                ui.horizontal(|ui| {
                    section_group_header(ui, i18n.overdue(), top_overdue.len(), p.danger, p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let btn_tmrw = egui::Button::new(
                            RichText::new(i18n.pick("顺延到明天", "→ Tomorrow"))
                                .size(11.0)
                                .color(p.text_secondary),
                        )
                        .fill(p.card_bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(btn_tmrw).clicked() {
                            let n = app.cache.reschedule_overdue_tasks(
                                today,
                                today + Duration::days(1),
                                platform::has_saved_tokens(),
                            );
                            if n > 0 {
                                app.save_cache();
                                app.trigger_sync();
                                app.set_banner(if i18n.is_zh() {
                                    format!("已将 {n} 项过期任务顺延至明天")
                                } else {
                                    format!("Moved {n} overdue tasks to tomorrow")
                                });
                            }
                        }
                        let btn_today = egui::Button::new(
                            RichText::new(i18n.pick("顺延到今天", "→ Today"))
                                .size(11.0)
                                .color(p.danger),
                        )
                        .fill(Palette::with_alpha(p.danger, 0.12))
                        .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.danger, 0.35)))
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(btn_today).clicked() {
                            let n = app.cache.reschedule_overdue_tasks(
                                today,
                                today,
                                platform::has_saved_tokens(),
                            );
                            if n > 0 {
                                app.save_cache();
                                app.trigger_sync();
                                app.set_banner(if i18n.is_zh() {
                                    format!("已将 {n} 项过期任务顺延至今天")
                                } else {
                                    format!("Moved {n} overdue tasks to today")
                                });
                            }
                        }
                    });
                });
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
    let list_info = app
        .cache
        .task_lists
        .iter()
        .enumerate()
        .find(|(_, l)| l.id == task.list_id)
        .map(|(idx, l)| (l.title.clone(), list_dot_color(idx, p)));
    let (list_name, list_col) = list_info.unwrap_or_else(|| (String::new(), p.muted));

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

    let mut child_acted = false;
    let mut open_this_task = false;

    let batch_selected = app.selected_task_ids.contains(&task.id);
    let kb_focused = app.list_focused_task_id.as_deref() == Some(task.id.as_str());
    let ctrl_held = ui.input(|i| i.modifiers.ctrl);

    let frame_resp = egui::Frame::NONE
        .fill(if batch_selected {
            p.accent_soft
        } else if selected || kb_focused {
            p.card_hover
        } else {
            p.card_bg
        })
        .stroke(Stroke::new(
            if batch_selected || kb_focused { 1.4_f32 } else { 1.0_f32 },
            if batch_selected {
                p.accent
            } else if selected || kb_focused {
                Palette::with_alpha(p.accent, 0.72)
            } else if task.pinned && !is_archive {
                Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.45)
            } else {
                p.hairline
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let card_hovered = ui.ui_contains_pointer();

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if is_archive {
                    if surface_button(ui, None, i18n.pick("恢复", "Restore"), true, p).clicked() {
                        child_acted = true;
                        app.cache.restore_task(
                            &task.id,
                            platform::has_saved_tokens(),
                        );
                        app.save_cache();
                        app.trigger_all_syncs();
                    }
                } else if app.batch_select_mode || !app.selected_task_ids.is_empty() {
                    let (box_r, box_resp) =
                        ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    ui.painter().rect(
                        box_r,
                        CornerRadius::same(5),
                        if batch_selected { p.accent } else { p.sidebar_bg },
                        Stroke::new(
                            1.3_f32,
                            if batch_selected { p.accent } else { p.border },
                        ),
                        StrokeKind::Inside,
                    );
                    if batch_selected {
                        paint_icon(ui.painter(), box_r.shrink(3.0), Icon::Check, Color32::WHITE);
                    }
                    if box_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if box_resp.clicked() {
                        child_acted = true;
                        if batch_selected {
                            app.selected_task_ids.remove(&task.id);
                        } else {
                            app.selected_task_ids.insert(task.id.clone());
                        }
                    }
                } else {
                    let ring = priority_color(task.priority, p);
                    if circular_checkbox(ui, task.is_completed(), ring, p.accent, 18.0) {
                        child_acted = true;
                        app.toggle_task_complete(&task.id, 5);
                    }
                }

                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;

                    // Main compact row: Left = Title, Right = Time pill + List Category dot + Pin + Hover actions
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // Reserve compact right column for Time + Category (+ Pin + Hover actions)
                        let has_date = task.due_date.is_some();
                        let has_list = !list_name.is_empty();
                        let meta_w = (if has_date { 76.0 } else { 0.0 })
                            + (if has_list { 72.0 } else { 0.0 })
                            + (if task.pinned && !is_archive { 24.0 } else { 0.0 })
                            + (if !is_archive && (card_hovered || selected) {
                                122.0
                            } else {
                                0.0
                            });
                        let avail_w = ui.available_width();
                        let title_w = (avail_w - meta_w - 8.0).max(96.0);

                        ui.allocate_ui_with_layout(
                            Vec2::new(title_w, 0.0),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                let mut title_rt = if selected && !task.is_completed() {
                                    RichText::new(&task.title).font(semibold_font(13.5))
                                } else {
                                    RichText::new(&task.title).size(13.5)
                                };
                                if task.is_completed() {
                                    title_rt = title_rt.strikethrough().color(p.muted);
                                } else {
                                    title_rt = title_rt.color(p.text);
                                }
                                let title_resp = ui.add(
                                    egui::Label::new(title_rt).truncate().sense(Sense::click()),
                                );
                                if title_resp.clicked() {
                                    open_this_task = true;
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
                                            app.pomodoro.focus_on_task_with_id(
                                                Some(task.id.clone()),
                                                task.title.clone(),
                                            );
                                            app.sync_tray_tooltip();
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(i18n.pick("排期到今天", "Schedule Today"))
                                            .clicked()
                                        {
                                            app.cache.set_task_due_date(
                                                &task.id,
                                                Some(today),
                                                platform::has_saved_tokens()
                                                   ,
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(i18n.pick("推迟到明天", "Postpone to Tomorrow"))
                                            .clicked()
                                        {
                                            app.cache.set_task_due_date(
                                                &task.id,
                                                Some(today + Duration::days(1)),
                                                platform::has_saved_tokens()
                                                   ,
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(i18n.pick("推迟到下周 (+7天)", "Postpone +7d"))
                                            .clicked()
                                        {
                                            app.cache.set_task_due_date(
                                                &task.id,
                                                Some(today + Duration::days(7)),
                                                platform::has_saved_tokens()
                                                   ,
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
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
                                                            platform::has_saved_tokens()
                                                               ,
                                                        );
                                                        app.save_cache();
                                                        app.trigger_all_syncs();
                                                        ui.close_menu();
                                                    }
                                                }
                                            },
                                        );
                                        if ui
                                            .button(if task.pinned {
                                                i18n.pick("取消星标置顶", "Unpin task")
                                            } else {
                                                i18n.pick("★ 星标置顶", "★ Pin to top")
                                            })
                                            .clicked()
                                        {
                                            app.cache.toggle_task_pin(
                                                &task.id,
                                                platform::has_saved_tokens(),
                                            );
                                            app.save_cache();
                                            app.trigger_all_syncs();
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(i18n.pick("复制任务副本", "Duplicate Task"))
                                            .clicked()
                                        {
                                            if app
                                                .cache
                                                .duplicate_task(
                                                    &task.id,
                                                    platform::has_saved_tokens(),
                                                )
                                                .is_some()
                                            {
                                                app.save_cache();
                                                app.trigger_all_syncs();
                                                app.set_banner(
                                                    i18n.pick("已创建任务副本", "Task duplicated")
                                                        .to_string(),
                                                );
                                            }
                                            ui.close_menu();
                                        }
                                        if ui
                                            .button(
                                                RichText::new(i18n.pick("删除任务", "Delete"))
                                                    .color(p.danger),
                                            )
                                            .clicked()
                                        {
                                            app.delete_task_with_undo(&task.id, 8);
                                            ui.close_menu();
                                        }
                                    });
                                }
                            },
                        );

                        // Right-aligned Time pill + Estimate/Spent pill + List category + Star/Pin + Hover quick actions
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // 1. Due Date / Time pill (far right)
                            if let Some(d) = task.due_date {
                                let overdue = task.is_overdue(today);
                                let date_lbl = if d == today {
                                    if let Some(rt) = task.reminder_time {
                                        rt.format("%H:%M").to_string()
                                    } else {
                                        i18n.pick("今天", "Today").to_string()
                                    }
                                } else if d == today + Duration::days(1) {
                                    if let Some(rt) = task.reminder_time {
                                        format!("{} {}", i18n.pick("明", "Tmrw"), rt.format("%H:%M"))
                                    } else {
                                        i18n.pick("明天", "Tmrw").to_string()
                                    }
                                } else {
                                    let mut s = if d.year() != today.year() {
                                        d.format("%Y-%m-%d").to_string()
                                    } else {
                                        d.format("%m-%d").to_string()
                                    };
                                    if let Some(rt) = task.reminder_time {
                                        s.push_str(&format!(" {}", rt.format("%H:%M")));
                                    }
                                    s
                                };
                                soft_badge(
                                    ui,
                                    None,
                                    &date_lbl,
                                    if overdue { p.danger } else { p.accent },
                                );
                            } else if let Some(rt) = task.reminder_time {
                                soft_badge(
                                    ui,
                                    Some(Icon::Clock),
                                    &rt.format("%H:%M").to_string(),
                                    p.accent,
                                );
                            }

                            // 1a. Time Estimate / Focused Spent pill
                            if task.estimate_minutes.is_some() || task.focused_minutes > 0 {
                                let est_lbl = match (task.focused_minutes, task.estimate_minutes) {
                                    (s, Some(e)) if s > 0 => format!("{s}m/{e}m"),
                                    (0, Some(e)) => format!("{e}m"),
                                    (s, None) => format!("{s}m"),
                                    _ => String::new(),
                                };
                                if !est_lbl.is_empty() {
                                    let over = task
                                        .estimate_minutes
                                        .is_some_and(|e| task.focused_minutes > e);
                                    soft_badge(
                                        ui,
                                        Some(Icon::Clock),
                                        &est_lbl,
                                        if over { p.warning } else { p.success },
                                    );
                                }
                            }

                            // 1b. Prominent Recurrence pill right on the main row (never hidden behind notes!)
                            if task.recurrence != TaskRecurrence::None {
                                soft_badge(
                                    ui,
                                    Some(Icon::Repeat),
                                    task.recurrence.label(i18n.is_zh()),
                                    p.accent,
                                );
                            }

                            // 2. Clean dot + List Category (right-aligned beside Time)
                            if !list_name.is_empty() {
                                let short_list: String = list_name.chars().take(10).collect();
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.label(
                                        RichText::new(short_list).size(11.0).color(p.muted),
                                    );
                                    let (dr, _) =
                                        ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 3.0, list_col);
                                });
                            }

                            // 2b. Star/Pin button (always visible when pinned; appears on hover otherwise)
                            if !is_archive && (task.pinned || card_hovered || selected) {
                                let star_col = if task.pinned {
                                    Color32::from_rgb(245, 158, 11)
                                } else {
                                    p.muted
                                };
                                if icon_button(
                                    ui,
                                    if task.pinned {
                                        Icon::StarFilled
                                    } else {
                                        Icon::Star
                                    },
                                    20.0,
                                    star_col,
                                    Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.14),
                                    if task.pinned {
                                        i18n.pick("取消星标置顶", "Unpin task")
                                    } else {
                                        i18n.pick("星标置顶（同步 Google Tasks）", "Pin to top")
                                    },
                                )
                                .clicked()
                                {
                                    child_acted = true;
                                    app.cache.toggle_task_pin(
                                        &task.id,
                                        platform::has_saved_tokens(),
                                    );
                                    app.save_cache();
                                    app.trigger_all_syncs();
                                }
                            }

                            // 3. Hover quick actions (Delete / Focus / Postpone)
                            if !is_archive && (card_hovered || selected) {
                                if icon_button(
                                    ui,
                                    Icon::Trash,
                                    20.0,
                                    p.danger,
                                    Palette::with_alpha(p.danger, 0.14),
                                    i18n.pick("删除任务（支持 8 秒内撤销）", "Delete task (undoable)"),
                                )
                                .clicked()
                                {
                                    child_acted = true;
                                    app.delete_task_with_undo(&task.id, 8);
                                }
                                if icon_button(
                                    ui,
                                    Icon::Play,
                                    20.0,
                                    p.accent,
                                    p.accent_soft,
                                    i18n.pick(
                                        "原地开始 25m 专注（顶部胶囊显示计时）",
                                        "Start 25m Focus in-place",
                                    ),
                                )
                                .clicked()
                                {
                                    child_acted = true;
                                    app.pomodoro.focus_on_task_with_id(
                                        Some(task.id.clone()),
                                        task.title.clone(),
                                    );
                                    app.sync_tray_tooltip();
                                    app.set_banner(if i18n.is_zh() {
                                        format!("已开始专注「{}」", task.title)
                                    } else {
                                        format!("Focusing on \"{}\"", task.title)
                                    });
                                }
                                let target_d = if task.due_date == Some(today + Duration::days(1))
                                {
                                    today + Duration::days(7)
                                } else {
                                    today + Duration::days(1)
                                };
                                let post_lbl = if target_d == today + Duration::days(7) {
                                    i18n.pick("下周", "+7d")
                                } else {
                                    i18n.pick("明天", "Tmrw")
                                };
                                let post_btn = egui::Button::new(
                                    RichText::new(post_lbl).size(10.5).color(p.text_secondary),
                                )
                                .fill(p.sidebar_bg)
                                .stroke(Stroke::new(1.0_f32, p.hairline))
                                .corner_radius(CornerRadius::same(7));
                                if ui
                                    .add(post_btn)
                                    .on_hover_text(i18n.pick("一键快捷排期", "Quick reschedule"))
                                    .clicked()
                                {
                                    child_acted = true;
                                    app.cache.set_task_due_date(
                                        &task.id,
                                        Some(target_d),
                                        platform::has_saved_tokens(),
                                    );
                                    app.save_cache();
                                    app.trigger_all_syncs();
                                }
                            }
                        });
                    });

                    // Compact optional second line ONLY when note / source / subtasks exist
                    let note_excerpt = strip_metadata_from_notes(task.notes.as_deref())
                        .and_then(|s| s.lines().find(|l| !l.trim().is_empty()).map(str::to_string));
                    let has_secondary = note_excerpt.is_some()
                        || !subtasks.is_empty()
                        || task.assignment_source.is_some();
                    if has_secondary {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if let Some(excerpt) = note_excerpt {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(excerpt).size(11.0).color(p.muted),
                                    )
                                    .truncate(),
                                );
                            }
                            if !subtasks.is_empty() {
                                let done_cnt = subtasks.iter().filter(|s| s.is_completed()).count();
                                ui.label(
                                    RichText::new(format!(
                                        "{} {done_cnt}/{}",
                                        i18n.pick("子任务", "Sub"),
                                        subtasks.len()
                                    ))
                                    .size(10.5)
                                    .color(if done_cnt == subtasks.len() {
                                        p.success
                                    } else {
                                        p.muted
                                    }),
                                );
                            }
                            if let Some(src) = &task.assignment_source {
                                ui.label(
                                    RichText::new(src)
                                        .size(10.5)
                                        .color(Color32::from_rgb(56, 189, 248)),
                                );
                            }
                        });
                    }

                    // Nested subtasks directly underneath parent task
                    if !subtasks.is_empty() {
                        ui.add_space(2.0);
                        for sub in &subtasks {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                if circular_checkbox(
                                    ui,
                                    sub.is_completed(),
                                    p.muted,
                                    p.accent,
                                    14.0,
                                ) {
                                    child_acted = true;
                                    app.toggle_task_complete(&sub.id, 5);
                                }
                                let mut srt = RichText::new(&sub.title).size(12.5);
                                if sub.is_completed() {
                                    srt = srt.strikethrough().color(p.muted);
                                } else {
                                    srt = srt.color(p.text_secondary);
                                }
                                if ui
                                    .add(egui::Label::new(srt).wrap().sense(Sense::click()))
                                    .clicked()
                                {
                                    child_acted = true;
                                    app.open_task_detail(sub);
                                    app.subtask_input.clear();
                                }
                            });
                        }
                    }
                });
            });
        });

    // Clicking ANYWHERE on the task card surface (not handled by a child button) opens complete task details
    // (or toggles batch selection when in multi-select mode / holding Ctrl!).
    if open_this_task || (!child_acted && frame_resp.response.interact(Sense::click()).clicked()) {
        if !is_archive && (ctrl_held || app.batch_select_mode || !app.selected_task_ids.is_empty()) {
            if batch_selected {
                app.selected_task_ids.remove(&task.id);
            } else {
                app.selected_task_ids.insert(task.id.clone());
            }
        } else {
            app.open_task_detail(task);
            app.subtask_input.clear();
        }
    }
}

fn render_board_view(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, today: NaiveDate) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(i18n.tab_board()).font(semibold_font(21.0)).color(p.text));
            ui.label(
                RichText::new(i18n.pick(
                    "新任务默认「中」，支持 !高/!低、详情或拖拽修改（无标记时按四象限 Q1→高 / Q4→低推导）",
                    "New tasks default to Medium — drag cards, use arrows, or !high/!low (syncs across devices)",
                ))
                .size(12.5)
                .color(p.muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let scope_filtered = !app.board_show_all_active;
            if compact_chip_button(
                ui,
                None,
                i18n.pick("当前筛选", "Current Filter"),
                24.0,
                11.5,
                if scope_filtered { p.accent_soft } else { p.card_bg },
                p.card_hover,
                if scope_filtered { p.accent } else { p.text_secondary },
                Stroke::new(
                    1.0_f32,
                    if scope_filtered {
                        Palette::with_alpha(p.accent, 0.42)
                    } else {
                        p.hairline
                    },
                ),
            )
            .clicked()
            {
                app.board_show_all_active = false;
            }
            let scope_all = app.board_show_all_active;
            if compact_chip_button(
                ui,
                None,
                i18n.pick("全部活跃任务", "All Active"),
                24.0,
                11.5,
                if scope_all { p.accent_soft } else { p.card_bg },
                p.card_hover,
                if scope_all { p.accent } else { p.text_secondary },
                Stroke::new(
                    1.0_f32,
                    if scope_all {
                        Palette::with_alpha(p.accent, 0.42)
                    } else {
                        p.hairline
                    },
                ),
            )
            .clicked()
            {
                app.board_show_all_active = true;
            }
        });
    });
    ui.add_space(10.0);

    let all_items: Vec<TaskItem> = if app.board_show_all_active {
        let q = app.search_query.trim().to_lowercase();
        app.cache
            .tasks
            .iter()
            .filter(|t| {
                t.is_active()
                    && t.parent_id.is_none()
                    && (q.is_empty()
                        || t.title.to_lowercase().contains(&q)
                        || t.notes
                            .as_deref()
                            .is_some_and(|n| n.to_lowercase().contains(&q)))
            })
            .cloned()
            .collect()
    } else {
        filtered_tasks(app, today)
            .into_iter()
            .filter(|t| t.is_active() && t.parent_id.is_none())
            .cloned()
            .collect()
    };

    let col_h = (ui.available_height() - 6.0).max(240.0);
    let pointer_pos = ui
        .ctx()
        .pointer_latest_pos()
        .or_else(|| ui.ctx().pointer_interact_pos());
    let pointer_down = ui.input(|i| i.pointer.primary_down());
    let dragging_id = app.board_drag_task_id.clone();

    let mut col_rects: [Option<(TaskPriority, Rect)>; 3] = [None, None, None];
    let mut started_drag_id: Option<String> = None;

    ui.columns(3, |cols| {
        for (idx, priority) in TaskPriority::ALL.iter().copied().enumerate() {
            let col_ui = &mut cols[idx];
            let col_color = priority_color(priority, p);
            let col_items: Vec<&TaskItem> =
                all_items.iter().filter(|t| t.priority == priority).collect();

            // Check if pointer is currently hovering this column during an active drag
            let est_rect = Rect::from_min_size(
                col_ui.cursor().min,
                Vec2::new(col_ui.available_width(), col_h),
            );
            let is_drop_target = dragging_id.is_some()
                && pointer_pos.is_some_and(|pos| est_rect.contains(pos));

            let frame_resp = egui::Frame::NONE
                .fill(if is_drop_target {
                    Palette::with_alpha(col_color, 0.10)
                } else {
                    p.sidebar_bg
                })
                .stroke(Stroke::new(
                    if is_drop_target { 1.6_f32 } else { 1.0_f32 },
                    if is_drop_target { col_color } else { p.hairline },
                ))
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
                        .drag_to_scroll(false)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            if col_items.is_empty() && !is_drop_target {
                                ui.label(
                                    RichText::new(i18n.pick("拖拽任务到此列", "Drop tasks here"))
                                        .size(12.5)
                                        .color(p.muted),
                                );
                            }
                            for task in col_items {
                                let is_being_dragged =
                                    dragging_id.as_deref() == Some(task.id.as_str());
                                let list_info = app
                                    .cache
                                    .task_lists
                                    .iter()
                                    .enumerate()
                                    .find(|(_, l)| l.id == task.list_id)
                                    .map(|(li, l)| (l.title.clone(), list_dot_color(li, p)));
                                let mut child_acted = false;

                                let card_resp = egui::Frame::NONE
                                    .fill(if is_being_dragged {
                                        Palette::with_alpha(p.card_bg, 0.45)
                                    } else {
                                        p.card_bg
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_being_dragged {
                                            Palette::with_alpha(col_color, 0.70)
                                        } else {
                                            p.hairline
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(Margin::same(11))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            // 6-dot drag grip handle
                                            let (grip_rect, grip_resp) = ui.allocate_exact_size(
                                                Vec2::new(14.0, 18.0),
                                                Sense::drag(),
                                            );
                                            paint_icon(
                                                ui.painter(),
                                                grip_rect,
                                                Icon::Grip,
                                                if grip_resp.hovered() || is_being_dragged {
                                                    p.text_secondary
                                                } else {
                                                    p.muted
                                                },
                                            );
                                            if grip_resp.drag_started() {
                                                started_drag_id = Some(task.id.clone());
                                                child_acted = true;
                                            }
                                            if grip_resp.hovered() {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                            }

                                            if circular_checkbox(
                                                ui,
                                                false,
                                                col_color,
                                                p.accent,
                                                18.0,
                                            ) {
                                                child_acted = true;
                                                app.toggle_task_complete(&task.id, 5);
                                            }
                                            let title_resp = ui.add(
                                                egui::Label::new(
                                                    RichText::new(&task.title)
                                                        .size(13.0)
                                                        .color(if is_being_dragged {
                                                            p.muted
                                                        } else {
                                                            p.text
                                                        }),
                                                )
                                                .wrap()
                                                .sense(Sense::click_and_drag()),
                                            );
                                            if title_resp.drag_started() {
                                                started_drag_id = Some(task.id.clone());
                                                child_acted = true;
                                            } else if title_resp.clicked() {
                                                child_acted = true;
                                                app.edit_draft =
                                                    Some(TaskEditDraft::from_task(task));
                                                app.event_edit_draft = None;
                                                app.readonly_event_detail = None;
                                                app.subtask_input.clear();
                                            }
                                        });

                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            if let Some((ref lname, lcol)) = list_info {
                                                soft_badge(ui, None, lname, lcol);
                                            }
                                            if let Some(d) = task.due_date {
                                                let dlbl = if d.year() != today.year() {
                                                    d.format("%Y-%m-%d").to_string()
                                                } else {
                                                    d.format("%m-%d").to_string()
                                                };
                                                soft_badge(
                                                    ui,
                                                    Some(Icon::Calendar),
                                                    &dlbl,
                                                    if task.is_overdue(today) {
                                                        p.danger
                                                    } else {
                                                        p.accent
                                                    },
                                                );
                                            }
                                            if task.recurrence != TaskRecurrence::None {
                                                soft_badge(
                                                    ui,
                                                    Some(Icon::Repeat),
                                                    task.recurrence.label(is_zh),
                                                    p.accent,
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
                                                        child_acted = true;
                                                        app.cache.set_task_priority_synced(
                                                            &task.id,
                                                            TaskPriority::ALL[idx + 1],
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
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
                                                        child_acted = true;
                                                        app.cache.set_task_priority_synced(
                                                            &task.id,
                                                            TaskPriority::ALL[idx - 1],
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
                                                    }
                                                },
                                            );
                                        });
                                    });

                                if !child_acted {
                                    let surface =
                                        card_resp.response.interact(Sense::click_and_drag());
                                    if surface.drag_started() {
                                        started_drag_id = Some(task.id.clone());
                                    } else if surface.clicked() {
                                        app.edit_draft = Some(TaskEditDraft::from_task(task));
                                        app.event_edit_draft = None;
                                        app.readonly_event_detail = None;
                                        app.subtask_input.clear();
                                    }
                                }
                            }
                            if is_drop_target {
                                egui::Frame::NONE
                                    .fill(Palette::with_alpha(col_color, 0.14))
                                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(col_color, 0.60)))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(i18n.pick(
                                                "松开鼠标以移动到此列",
                                                "Release to move here",
                                            ))
                                            .size(12.5)
                                            .color(col_color),
                                        );
                                    });
                            }
                        });
                });
            col_rects[idx] = Some((priority, frame_resp.response.rect));
        }
    });

    if let Some(id) = started_drag_id {
        app.board_drag_task_id = Some(id);
    }

    // Active drag overlay + drop completion
    if let Some(drag_id) = app.board_drag_task_id.clone() {
        if pointer_down {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pos) = pointer_pos {
                let title = all_items
                    .iter()
                    .find(|t| t.id == drag_id)
                    .map(|t| t.title.clone())
                    .unwrap_or_default();
                egui::Area::new(egui::Id::new("board_drag_ghost"))
                    .order(Order::Tooltip)
                    .interactable(false)
                    .fixed_pos(pos + Vec2::new(10.0, 10.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.4_f32, p.accent))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_max_width(220.0);
                                ui.horizontal(|ui| {
                                    let (gr, _) =
                                        ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
                                    paint_icon(ui.painter(), gr, Icon::Grip, p.accent);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&title).size(12.5).strong().color(p.text),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                    });
            }
        } else {
            // Pointer released: apply drop if over a column
            if let Some(pos) = pointer_pos {
                for (target_prio, rect) in col_rects.into_iter().flatten() {
                    if rect.contains(pos) {
                        let current_prio = all_items
                            .iter()
                            .find(|t| t.id == drag_id)
                            .map(|t| t.priority);
                        if current_prio != Some(target_prio) {
                            app.cache.set_task_priority_synced(
                                &drag_id,
                                target_prio,
                                platform::has_saved_tokens(),
                            );
                            app.save_cache();
                            app.trigger_sync();
                        }
                        break;
                    }
                }
            }
            app.board_drag_task_id = None;
        }
    }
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
            let _ = pill_toggle_switch(ui, &mut app.matrix_show_all_active, p);
            ui.label(
                RichText::new(i18n.pick("全部活跃待办", "All active"))
                    .size(12.0)
                    .color(p.text_secondary),
            );
        });
    });
    ui.add_space(10.0);

    let avail_h = (ui.available_height() - 10.0).max(200.0);
    let row_h = ((avail_h - 8.0) * 0.5).max(96.0);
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
                                    .size(12.5)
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
                                        .font(egui::FontId::proportional(12.0))
                                        .desired_width(ui.available_width() - 24.0)
                                        .hint_text(soft_hint(
                                            i18n.pick(
                                                "在此象限快速添加待办，回车保存...",
                                                "Quick-add task here, press Enter...",
                                            ),
                                            12.0,
                                            p,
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
                                        if app
                                            .cache
                                            .add_task_from_quick_text(
                                                &raw,
                                                today,
                                                None,
                                                Some(today),
                                                Some(q),
                                                platform::has_saved_tokens(),
                                            )
                                            .is_some()
                                        {
                                            app.save_cache();
                                            app.trigger_sync();
                                        }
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
                                                                .focus_on_task_with_id(Some(task.id.clone()), task.title.clone());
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
                        match app.calendar_mode {
                            CalendarLayoutMode::Week => {
                                app.main_selected_date -= Duration::days(7);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                            }
                            CalendarLayoutMode::Day => {
                                app.main_selected_date -= Duration::days(1);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                            }
                            CalendarLayoutMode::Month => {
                                app.main_calendar_month = shift_month(month, -1);
                            }
                        }
                        app.trigger_sync();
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
                        match app.calendar_mode {
                            CalendarLayoutMode::Week => {
                                app.main_selected_date += Duration::days(7);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                            }
                            CalendarLayoutMode::Day => {
                                app.main_selected_date += Duration::days(1);
                                app.main_calendar_month = NaiveDate::from_ymd_opt(
                                    app.main_selected_date.year(),
                                    app.main_selected_date.month(),
                                    1,
                                )
                                .unwrap_or(month);
                            }
                            CalendarLayoutMode::Month => {
                                app.main_calendar_month = shift_month(month, 1);
                            }
                        }
                        app.trigger_sync();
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
                app.trigger_sync();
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
    if !app.cache.calendars.is_empty() || !app.config.ics_subscriptions.is_empty() {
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

            for (cal_id, label, hex, has_ov) in gcal_sources.into_iter().chain(ics_sources) {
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
                                            .size(11.0)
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
                                let drag_hover = app.calendar_drag_task_id.is_some()
                                    && pointer_pos.is_some_and(|pos| rect.contains(pos));
                                if drag_hover && pointer_released {
                                    if let Some(tid) = app.calendar_drag_task_id.clone() {
                                        dropped_schedule = Some((tid, day));
                                    }
                                }
                                if resp.double_clicked() {
                                    app.main_selected_date = day;
                                    app.quick_add.manual_date = Some(day);
                                    app.open_quick_add(true);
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
                                            Palette::with_alpha(Color32::from_rgb(16, 185, 129), if in_month { 0.20 } else { 0.10 }),
                                            if in_month { Color32::from_rgb(16, 185, 129) } else { Palette::with_alpha(Color32::from_rgb(16, 185, 129), 0.50) },
                                        ),
                                        crate::lunar::HolidayKind::Work => (
                                            Palette::with_alpha(Color32::from_rgb(245, 158, 11), if in_month { 0.22 } else { 0.10 }),
                                            if in_month { Color32::from_rgb(245, 158, 11) } else { Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.50) },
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
                            ui.label(RichText::new(sub).size(11.0).color(p.muted));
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
                                app.quick_add.manual_date = Some(sel);
                                app.open_quick_add(true);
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
                                                        .on_hover_text(if is_ics {
                                                            i18n.pick(
                                                                "点击查看 Outlook / ICS 日程详情与会议链接",
                                                                "Click to view Outlook / ICS details & meeting link",
                                                            )
                                                        } else {
                                                            i18n.pick(
                                                                "点击编辑或删除此日程",
                                                                "Click to edit or delete event",
                                                            )
                                                        });
                                                    if ev_resp.clicked() {
                                                        ev_clicked = true;
                                                    }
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
                                if ev_clicked || ev_frame.response.interact(Sense::click()).clicked() {
                                    app.edit_draft = None;
                                    if is_ics {
                                        app.event_edit_draft = None;
                                        app.readonly_event_detail = Some(ev.clone());
                                    } else {
                                        app.readonly_event_detail = None;
                                        app.event_edit_draft = Some(EventEditDraft::from_event(&ev));
                                    }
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
                                                            .size(10.5)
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

    ui.columns(7, |cols| {
        for i in 0..7 {
            let day = start + Duration::days(i as i64);
            let is_today = day == today;
            let is_sel = day == app.main_selected_date;
            let is_wk = matches!(day.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun);
            let col_rect = cols[i].max_rect();
            let drag_hover = app.calendar_drag_task_id.is_some()
                && pointer_pos.is_some_and(|pos| col_rect.contains(pos));
            if drag_hover && pointer_released {
                if let Some(tid) = app.calendar_drag_task_id.clone() {
                    dropped_week_task = Some((tid, day));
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
                                    .size(11.0)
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
                                            Palette::with_alpha(Color32::from_rgb(16, 185, 129), 0.20),
                                            Color32::from_rgb(16, 185, 129),
                                        ),
                                        crate::lunar::HolidayKind::Work => (
                                            Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.22),
                                            Color32::from_rgb(245, 158, 11),
                                        ),
                                    };
                                    let (br, _) = ui.allocate_exact_size(Vec2::new(15.0, 14.0), Sense::hover());
                                    ui.painter().rect_filled(br, CornerRadius::same(4), bg_c);
                                    ui.painter().text(
                                        br.center(),
                                        egui::Align2::CENTER_CENTER,
                                        hk.short_label(i18n.is_zh()),
                                        egui::FontId::proportional(8.5),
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
                                    app.quick_add.manual_date = Some(day);
                                    app.open_quick_add(true);
                                }
                            });
                        })
                        .response;
                    let hdr_click = hdr.interact(Sense::click());
                    if hdr_click.double_clicked() {
                        app.main_selected_date = day;
                        app.quick_add.manual_date = Some(day);
                        app.open_quick_add(true);
                    } else if hdr_click.clicked() {
                        app.main_selected_date = day;
                    }

                    if app.config.show_lunar_calendar {
                        if let Some((lunar_txt, is_fest)) = crate::lunar::lunar_cell_label(day) {
                            ui.label(
                                RichText::new(lunar_txt)
                                    .size(9.5)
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
                                        let ev_resp = ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(&ev.summary)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(p.text),
                                                )
                                                .wrap()
                                                .sense(Sense::click()),
                                            )
                                            .on_hover_text(if is_ics {
                                                i18n.pick(
                                                    "点击查看 Outlook / ICS 日程详情与会议链接",
                                                    "Click to view Outlook / ICS details & meeting link",
                                                )
                                            } else {
                                                i18n.pick(
                                                    "点击编辑或删除此日程",
                                                    "Click to edit or delete event",
                                                )
                                            });
                                        if ev_resp.clicked() {
                                            clicked = true;
                                        }
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(ev.time_label()).size(10.0).color(col),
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
                                if clicked || wf.response.interact(Sense::click()).clicked() {
                                    app.edit_draft = None;
                                    if is_ics {
                                        app.event_edit_draft = None;
                                        app.readonly_event_detail = Some(ev.clone());
                                    } else {
                                        app.readonly_event_detail = None;
                                        app.event_edit_draft = Some(EventEditDraft::from_event(&ev));
                                    }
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
                                        Palette::with_alpha(Color32::from_rgb(16, 185, 129), 0.18),
                                        Color32::from_rgb(16, 185, 129),
                                    ),
                                    crate::lunar::HolidayKind::Work => (
                                        Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.20),
                                        Color32::from_rgb(245, 158, 11),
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
                                        ui.label(RichText::new(label).size(10.5).strong().color(fg_c));
                                    });
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(i18n.pick(
                                    "拖拽右侧任务到时段即可时间块排期 · 点击空白新建日程",
                                    "Drag tasks from right onto any hour to timebox · Click slot to add event",
                                ))
                                .size(10.5)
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
                                    .size(10.5)
                                    .strong()
                                    .color(p.muted),
                            );
                            for ev in &all_day_events {
                                let col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
                                let is_ics = ev.id.starts_with("ics:") || ev.calendar_id.starts_with("ics:");
                                if compact_chip_button(
                                    ui,
                                    None,
                                    &ev.summary,
                                    22.0,
                                    11.0,
                                    Palette::with_alpha(col, 0.18),
                                    Palette::with_alpha(col, 0.28),
                                    p.text,
                                    Stroke::new(1.0_f32, Palette::with_alpha(col, 0.45)),
                                )
                                .clicked()
                                {
                                    app.edit_draft = None;
                                    if is_ics {
                                        app.event_edit_draft = None;
                                        app.readonly_event_detail = Some((*ev).clone());
                                    } else {
                                        app.readonly_event_detail = None;
                                        app.event_edit_draft = Some(EventEditDraft::from_event(ev));
                                    }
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
                                    egui::FontId::proportional(10.5),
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
                                let is_ics = ev.id.starts_with("ics:") || ev.calendar_id.starts_with("ics:");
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

                                // Countdown + title + time inside event block
                                let mut title_line = ev.summary.clone();
                                if let Some((cd, _)) = ev.countdown_badge(today, now_time, i18n.is_zh()) {
                                    if sel == today {
                                        title_line = format!("{title_line} · {cd}");
                                    }
                                }
                                let text_left = ev_rect.left() + 9.0;
                                painter.text(
                                    Pos2::new(text_left, ev_rect.top() + 11.0),
                                    egui::Align2::LEFT_CENTER,
                                    title_line,
                                    egui::FontId::proportional(11.5),
                                    p.text,
                                );
                                if h_px >= 36.0 {
                                    painter.text(
                                        Pos2::new(text_left, ev_rect.top() + 25.0),
                                        egui::Align2::LEFT_CENTER,
                                        ev.time_label(),
                                        egui::FontId::proportional(10.0),
                                        col,
                                    );
                                }
                                if let Some(url) = ev.meeting_url() {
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

                                if ev_resp.clicked() && !clicked_any_event {
                                    clicked_any_event = true;
                                    app.edit_draft = None;
                                    if is_ics {
                                        app.event_edit_draft = None;
                                        app.readonly_event_detail = Some(ev.clone());
                                    } else {
                                        app.readonly_event_detail = None;
                                        app.event_edit_draft = Some(EventEditDraft::from_event(ev));
                                    }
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
                                painter.text(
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
                                        app.quick_add.manual_date = Some(sel);
                                        app.quick_add.manual_time =
                                            NaiveTime::from_hms_opt(hour, 0, 0);
                                        app.open_quick_add(true);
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
                                app.quick_add.manual_date = Some(sel);
                                app.open_quick_add(true);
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
                                                        let cal_id = app
                                                            .cache
                                                            .calendars
                                                            .iter()
                                                            .find(|c| c.primary)
                                                            .or_else(|| app.cache.calendars.first())
                                                            .map(|c| c.id.clone())
                                                            .unwrap_or_else(|| "local_calendar".to_string());
                                                        let dur = i64::from(t.estimate_minutes.unwrap_or(45));
                                                        let end_t = rt + Duration::minutes(dur);
                                                        app.cache.add_calendar_event(
                                                            cal_id,
                                                            t.title.clone(),
                                                            strip_metadata_from_notes(t.notes.as_deref()),
                                                            sel,
                                                            Some(rt),
                                                            Some(end_t),
                                                            false,
                                                            platform::has_saved_tokens(),
                                                        );
                                                        app.save_cache();
                                                        app.trigger_sync();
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

/// Crisp pure-vector empty state illustration card for List, Board, and Calendar views.
fn render_vector_empty_state(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    subtitle: &str,
    p: Palette,
) {
    ui.add_space(22.0);
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 22.0, p.accent_soft);
        ui.painter().circle_stroke(
            r.center(),
            22.0,
            Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)),
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(r.center(), Vec2::splat(20.0)),
            icon,
            p.accent,
        );
        ui.add_space(8.0);
        ui.label(RichText::new(title).font(semibold_font(14.5)).color(p.text));
        ui.add_space(2.0);
        ui.label(RichText::new(subtitle).size(12.5).color(p.muted));
    });
    ui.add_space(16.0);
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
                        .font(egui::FontId::proportional(12.0))
                        .desired_width((width - 44.0).max(60.0))
                        .hint_text(soft_hint(
                            i18n.pick("搜索任务...", "Search tasks..."),
                            12.0,
                            p,
                        )),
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

    let is_pinned = app
        .cache
        .tasks
        .iter()
        .find(|t| t.id == draft.task_id)
        .is_some_and(|t| t.pinned);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(i18n.pick("任务详情", "Task Details"))
                .size(16.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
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
                app.pomodoro
                    .focus_on_task_with_id(Some(draft.task_id.clone()), draft.title.clone());
                app.sync_tray_tooltip();
            }
            if icon_button(
                ui,
                if is_pinned { Icon::StarFilled } else { Icon::Star },
                24.0,
                if is_pinned {
                    Color32::from_rgb(245, 158, 11)
                } else {
                    p.muted
                },
                Palette::with_alpha(Color32::from_rgb(245, 158, 11), 0.14),
                if is_pinned {
                    i18n.pick("取消星标置顶", "Unpin task")
                } else {
                    i18n.pick("星标置顶", "Pin to top")
                },
            )
            .clicked()
            {
                app.cache
                    .toggle_task_pin(&draft.task_id, platform::has_saved_tokens());
                app.save_cache();
                app.trigger_all_syncs();
            }
            if icon_button(
                ui,
                Icon::Copy,
                24.0,
                p.muted,
                p.card_hover,
                i18n.pick("复制任务标题", "Copy title"),
            )
            .clicked()
            {
                ui.ctx().copy_text(draft.title.clone());
                app.set_banner(i18n.pick("已复制任务标题", "Copied task title").to_string());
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

            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(i18n.pick("标题", "Title")).size(11.0).color(p.muted));
                    ui.add(egui::TextEdit::singleline(&mut draft.title).desired_width(f32::INFINITY));

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(i18n.pick("所属清单（支持跨清单移动）", "Task List"))
                                .size(11.0)
                                .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if compact_chip_button(
                                ui,
                                None,
                                i18n.pick("前往所属清单 →", "Open List →"),
                                20.0,
                                10.5,
                                p.accent_soft,
                                p.card_hover,
                                p.accent,
                                Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)),
                            )
                            .on_hover_text(i18n.pick(
                                "将左侧清单切换到此任务所属的清单（可在设置中设为打开任务时自动联动）",
                                "Switch sidebar to this task's parent list",
                            ))
                            .clicked()
                            {
                                app.set_sidebar_filter(SidebarFilter::List(draft.list_id.clone()));
                                app.active_tab = MainTab::List;
                            }
                        });
                    });
                    let list_opts: Vec<(String, String, Option<Color32>)> = app
                        .cache
                        .task_lists
                        .iter()
                        .enumerate()
                        .map(|(idx, l)| (l.id.clone(), l.title.clone(), Some(list_dot_color(idx, p))))
                        .collect();
                    let (current_list_title, current_list_dot) = list_opts
                        .iter()
                        .find(|(id, _, _)| id == &draft.list_id)
                        .map(|(_, title, dot)| (title.clone(), *dot))
                        .unwrap_or_else(|| {
                            (
                                i18n.pick("默认清单", "Default").to_string(),
                                Some(p.accent),
                            )
                        });
                    if let Some(next_id) = crate::ui::components::modern_dropdown(
                        ui,
                        "deskdo_detail_list_picker",
                        &draft.list_id,
                        &current_list_title,
                        current_list_dot,
                        &list_opts,
                        ui.available_width(),
                        p,
                    ) {
                        draft.list_id = next_id;
                    }
                });

            ui.add_space(8.0);
            // Micro-card 2: Schedule (Due Date + Reminder Time + Repeat + Time Estimate)
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(i18n.pick("截止日期 (YYYY-MM-DD)", "Due Date (YYYY-MM-DD)"))
                            .size(11.0)
                            .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.due_text)
                            .hint_text(soft_hint("YYYY-MM-DD", 12.5, p))
                            .desired_width(f32::INFINITY),
                    );
                    let today = Local::now().date_naive();
                    let tomorrow = today + Duration::days(1);
                    let is_zh = i18n.is_zh();
                    let mut cur_d =
                        NaiveDate::parse_from_str(draft.due_text.trim(), "%Y-%m-%d").ok();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let is_today = cur_d == Some(today);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.today(),
                            24.0,
                            11.5,
                            if is_today { p.accent_soft } else { p.card_bg },
                            p.card_hover,
                            if is_today { p.accent } else { p.text_secondary },
                            Stroke::new(1.0_f32, if is_today { p.accent } else { p.border }),
                        )
                        .clicked()
                        {
                            draft.due_text = today.format("%Y-%m-%d").to_string();
                        }
                        let is_tmrw = cur_d == Some(tomorrow);
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.tomorrow(),
                            24.0,
                            11.5,
                            if is_tmrw { p.accent_soft } else { p.card_bg },
                            p.card_hover,
                            if is_tmrw { p.accent } else { p.text_secondary },
                            Stroke::new(1.0_f32, if is_tmrw { p.accent } else { p.border }),
                        )
                        .clicked()
                        {
                            draft.due_text = tomorrow.format("%Y-%m-%d").to_string();
                        }
                        if date_picker_popup_button(
                            ui,
                            "task_detail_date",
                            &mut cur_d,
                            true,
                            is_zh,
                            p,
                        ) {
                            draft.due_text = cur_d
                                .map(|d| d.format("%Y-%m-%d").to_string())
                                .unwrap_or_default();
                        }
                        if !draft.due_text.trim().is_empty()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("无日期", "Clear"),
                                24.0,
                                11.5,
                                p.card_bg,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.border),
                            )
                            .clicked()
                        {
                            draft.due_text.clear();
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick(
                            "提醒时间 (HH:MM，可选，随备注同步)",
                            "Reminder Time (HH:MM, optional)",
                        ))
                        .size(11.0)
                        .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.time_text)
                            .hint_text(soft_hint("HH:MM", 12.5, p))
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if compact_chip_button(
                            ui,
                            None,
                            i18n.pick("当前时间", "Now"),
                            24.0,
                            11.5,
                            p.card_bg,
                            p.card_hover,
                            p.text_secondary,
                            Stroke::new(1.0_f32, p.border),
                        )
                        .clicked()
                        {
                            let now = Local::now().time();
                            draft.time_text = format!("{:02}:{:02}", now.hour(), now.minute());
                        }
                        let mut cur_t =
                            NaiveTime::parse_from_str(draft.time_text.trim(), "%H:%M").ok();
                        if time_picker_popup_button(
                            ui,
                            "task_detail_time",
                            &mut cur_t,
                            i18n.pick("不设时间", "No time"),
                            is_zh,
                            p,
                        ) {
                            draft.time_text = cur_t
                                .map(|t| t.format("%H:%M").to_string())
                                .unwrap_or_default();
                        }
                        if !draft.time_text.trim().is_empty()
                            && compact_chip_button(
                                ui,
                                None,
                                i18n.pick("不设时间", "Clear"),
                                24.0,
                                11.5,
                                p.card_bg,
                                p.card_hover,
                                p.muted,
                                Stroke::new(1.0_f32, p.border),
                            )
                            .clicked()
                        {
                            draft.time_text.clear();
                        }
                    });

                    ui.add_space(6.0);
                    let spent_mins = app
                        .cache
                        .tasks
                        .iter()
                        .find(|t| t.id == draft.task_id)
                        .map(|t| t.focused_minutes)
                        .unwrap_or(0);
                    let est_hdr = if spent_mins > 0 {
                        if is_zh {
                            format!("预估耗时（已专注 {spent_mins} 分钟）")
                        } else {
                            format!("Time Estimate ({spent_mins}m focused)")
                        }
                    } else {
                        i18n.pick("预估耗时（同步 [EST:XXm]）", "Time Estimate ([EST:XXm])")
                            .to_string()
                    };
                    ui.label(RichText::new(est_hdr).size(11.0).color(p.muted));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for mins in [15u32, 25, 30, 45, 60, 90] {
                            let active = draft.estimate_minutes == Some(mins);
                            if pill_chip(ui, &format!("{mins}m"), active, p).clicked() {
                                draft.estimate_minutes = if active { None } else { Some(mins) };
                            }
                        }
                        if draft.estimate_minutes.is_some()
                            && pill_chip(ui, i18n.pick("清除", "Clear"), false, p).clicked()
                        {
                            draft.estimate_minutes = None;
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick(
                            "重复规则（完成后自动生成下一次）",
                            "Repeat (auto-spawns next on done)",
                        ))
                        .size(11.0)
                        .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for rec in TaskRecurrence::ALL.iter().copied() {
                            if pill_chip(ui, rec.label(i18n.is_zh()), draft.recurrence == rec, p)
                                .clicked()
                            {
                                draft.recurrence = rec;
                            }
                        }
                    });
                });

            ui.add_space(8.0);
            // Micro-card 3: Classification (Quadrant + Priority + Notes)
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .stroke(Stroke::new(1.0_f32, p.hairline))
                .corner_radius(CornerRadius::same(11))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(i18n.pick(
                            "四象限（同步 Google Tasks）",
                            "Quadrant (Syncs to Google)",
                        ))
                        .size(11.0)
                        .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for q in TaskQuadrant::ALL.iter().copied() {
                            let qcol = quadrant_color(q, p);
                            if pill_chip_colored(ui, q.code(), draft.quadrant == q, Some(qcol), p)
                                .clicked()
                            {
                                draft.quadrant = q;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick("优先级", "Priority"))
                            .size(11.0)
                            .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        for prio in TaskPriority::ALL.iter().copied() {
                            let pcol = priority_color(prio, p);
                            if pill_chip_colored(
                                ui,
                                i18n.priority_label(prio),
                                draft.priority == prio,
                                Some(pcol),
                                p,
                            )
                            .clicked()
                            {
                                draft.priority = prio;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick("备注", "Notes"))
                            .size(11.0)
                            .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut draft.notes)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                });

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
                        .size(12.5)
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
                            i18n.pick("删除子任务（可撤销）", "Delete subtask (undoable)"),
                        )
                        .clicked()
                        {
                            app.delete_task_with_undo(&sub.id, 8);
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
                                .font(egui::FontId::proportional(12.0))
                                .desired_width((ui.available_width() - 24.0).max(80.0))
                                .hint_text(soft_hint(
                                    i18n.pick("添加子任务，回车保存...", "Add subtask, press Enter..."),
                                    12.0,
                                    p,
                                )),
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
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter)) {
                save_clicked = true;
            }
            ui.horizontal(|ui| {
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("保存更改 (Ctrl+Enter)", "Save (Ctrl+Enter)"),
                    p,
                )
                .clicked()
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

            // Auto-sync footer inside detail drawer
            ui.add_space(12.0);
            paint_hairline(ui, p.hairline);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let connected = platform::has_saved_tokens();
                let (cr, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                paint_icon(
                    ui.painter(),
                    cr,
                    Icon::Cloud,
                    if connected { p.success } else { p.muted },
                );
                let footer_lbl = if connected {
                    i18n.pick("已启用 Google Tasks 自动同步", "Auto-sync enabled with Google Tasks")
                } else {
                    i18n.pick("本地离线模式（变更即时保存本地）", "Local offline mode (saved locally)")
                };
                ui.label(RichText::new(footer_lbl).size(11.0).color(p.muted));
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
        let enqueue = platform::has_saved_tokens();
        app.cache.update_task(
            &draft.task_id,
            draft.title.trim().to_string(),
            notes,
            parsed_date,
            parsed_time,
            draft.priority,
            draft.quadrant,
            enqueue,
        );
        app.cache
            .set_task_recurrence(&draft.task_id, draft.recurrence, enqueue);
        app.cache
            .set_task_estimate(&draft.task_id, draft.estimate_minutes, enqueue);
        let current_list = app
            .cache
            .tasks
            .iter()
            .find(|t| t.id == draft.task_id)
            .map(|t| t.list_id.clone());
        if current_list.as_deref() != Some(draft.list_id.as_str()) {
            app.cache
                .move_task_to_list(&draft.task_id, draft.list_id.clone(), enqueue);
        }
        app.save_cache();
        app.trigger_all_syncs();
        keep_open = false;
    } else if delete_clicked {
        app.delete_task_with_undo(&draft.task_id, 8);
        keep_open = false;
    }

    if keep_open {
        app.edit_draft = Some(draft);
    }
}

/// Floating read-only Detail Drawer for Outlook / Google / subscribed `.ics` events,
/// with automatic Teams / Zoom / Google Meet / Webex link detection and 1-click browser launch!
fn render_readonly_event_detail_drawer(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let Some(ev) = app.readonly_event_detail.clone() else {
        return;
    };
    let mut keep_open = true;
    let ev_col = app.effective_calendar_color(&ev.calendar_id, &ev.color_hex);
    let source_name = app
        .config
        .ics_subscriptions
        .iter()
        .find(|s| format!("ics:{}", s.id) == ev.calendar_id)
        .map(|s| s.name.clone())
        .unwrap_or_else(|| i18n.pick("Outlook / ICS 订阅", "Outlook / ICS Feed").to_string());
    let meeting_url = crate::model::ics::extract_meeting_url(&ev);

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
        .id_salt("deskdo_readonly_ics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;

            soft_badge(ui, Some(Icon::Calendar), &source_name, ev_col);

            ui.add(
                egui::Label::new(
                    RichText::new(&ev.summary)
                        .size(16.5)
                        .strong()
                        .color(p.text),
                )
                .wrap(),
            );

            let date_str = if ev.start_date == ev.end_date {
                ev.start_date.format("%Y-%m-%d").to_string()
            } else {
                format!(
                    "{} ~ {}",
                    ev.start_date.format("%Y-%m-%d"),
                    ev.end_date.format("%Y-%m-%d")
                )
            };
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_icon(ui.painter(), ir, Icon::Clock, p.accent);
                ui.label(
                    RichText::new(format!("{date_str} · {}", ev.time_label()))
                        .size(12.5)
                        .color(p.text_secondary),
                );
            });

            if let Some(loc) = ev.location.as_deref().filter(|s| !s.trim().is_empty()) {
                ui.horizontal_top(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                    paint_icon(ui.painter(), ir, Icon::MapPin, p.warning);
                    ui.add(
                        egui::Label::new(
                            RichText::new(loc.trim()).size(12.5).color(p.text_secondary),
                        )
                        .wrap(),
                    );
                });
            }

            if let Some(url) = meeting_url {
                ui.add_space(4.0);
                if accent_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("一键加入会议 / 打开链接", "Join Meeting / Open Link"),
                    p,
                )
                .on_hover_text(&url)
                .clicked()
                {
                    let _ = open::that(&url);
                }
            }

            if let Some(desc) = ev.description.as_deref().filter(|s| !s.trim().is_empty()) {
                ui.add_space(4.0);
                paint_hairline(ui, p.hairline);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(i18n.pick("详细说明", "Description"))
                        .size(12.5)
                        .strong()
                        .color(p.muted),
                );
                egui::Frame::NONE
                    .fill(p.card_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(desc.trim()).size(12.0).color(p.text_secondary),
                            )
                            .wrap(),
                        );
                    });
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(i18n.pick(
                    "只读订阅日程（来自 Outlook / ICS 订阅源，随自动同步刷新）",
                    "Read-only subscribed event (synced automatically from Outlook / ICS feed)",
                ))
                .size(11.0)
                .color(p.muted),
            );
        });

    if !keep_open {
        app.readonly_event_detail = None;
    }
}

fn event_matches_source_filter(ev: &CalendarEvent, filter: Option<&str>) -> bool {
    let Some(key) = filter else {
        return true;
    };
    let is_ics = ev.id.starts_with("ics:") || ev.calendar_id.starts_with("ics:");
    match key {
        "google" => !is_ics,
        "ics" => is_ics,
        specific => ev.calendar_id == specific,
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

            ui.label(RichText::new(i18n.pick("日程主题", "Event Title")).size(12.5).color(p.muted));
            ui.add(egui::TextEdit::singleline(&mut draft.summary).desired_width(f32::INFINITY));

            ui.add_space(8.0);
            ui.label(
                RichText::new(i18n.pick("日期 (YYYY-MM-DD)", "Date (YYYY-MM-DD)"))
                    .size(12.5)
                    .color(p.muted),
            );
            ui.add(
                egui::TextEdit::singleline(&mut draft.date_text)
                    .hint_text(soft_hint("YYYY-MM-DD", 12.5, p))
                    .desired_width(f32::INFINITY),
            );
            let today = Local::now().date_naive();
            let tomorrow = today + Duration::days(1);
            let is_zh = i18n.is_zh();
            let mut cur_d = NaiveDate::parse_from_str(draft.date_text.trim(), "%Y-%m-%d").ok();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let is_today = cur_d == Some(today);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.today(),
                    24.0,
                    11.5,
                    if is_today { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_today { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_today { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.date_text = today.format("%Y-%m-%d").to_string();
                }
                let is_tmrw = cur_d == Some(tomorrow);
                if compact_chip_button(
                    ui,
                    None,
                    i18n.tomorrow(),
                    24.0,
                    11.5,
                    if is_tmrw { p.accent_soft } else { p.card_bg },
                    p.card_hover,
                    if is_tmrw { p.accent } else { p.text_secondary },
                    Stroke::new(1.0_f32, if is_tmrw { p.accent } else { p.border }),
                )
                .clicked()
                {
                    draft.date_text = tomorrow.format("%Y-%m-%d").to_string();
                }
                if date_picker_popup_button(
                    ui,
                    "event_detail_date",
                    &mut cur_d,
                    false,
                    is_zh,
                    p,
                ) {
                    if let Some(d) = cur_d {
                        draft.date_text = d.format("%Y-%m-%d").to_string();
                    }
                }
            });

            ui.add_space(8.0);
            let _ = toggle_switch_row(
                ui,
                &mut draft.all_day,
                i18n.pick("全天日程", "All-day event"),
                p,
            );

            if !draft.all_day {
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    cols[0].label(
                        RichText::new(i18n.pick("开始时间 (HH:MM)", "Start (HH:MM)"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    cols[0].add(
                        egui::TextEdit::singleline(&mut draft.start_time_text)
                            .desired_width(f32::INFINITY),
                    );
                    let mut st =
                        NaiveTime::parse_from_str(draft.start_time_text.trim(), "%H:%M").ok();
                    if time_picker_popup_button(
                        &mut cols[0],
                        "event_detail_start",
                        &mut st,
                        i18n.pick("清除", "Clear"),
                        is_zh,
                        p,
                    ) {
                        draft.start_time_text =
                            st.map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                    }
                    cols[1].label(
                        RichText::new(i18n.pick("结束时间 (HH:MM)", "End (HH:MM)"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    cols[1].add(
                        egui::TextEdit::singleline(&mut draft.end_time_text)
                            .desired_width(f32::INFINITY),
                    );
                    let mut et =
                        NaiveTime::parse_from_str(draft.end_time_text.trim(), "%H:%M").ok();
                    if time_picker_popup_button(
                        &mut cols[1],
                        "event_detail_end",
                        &mut et,
                        i18n.pick("清除", "Clear"),
                        is_zh,
                        p,
                    ) {
                        draft.end_time_text =
                            et.map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                    }
                });
            }

            ui.add_space(8.0);
            ui.label(RichText::new(i18n.pick("描述 / 备注", "Description")).size(12.5).color(p.muted));
            ui.add(
                egui::TextEdit::multiline(&mut draft.description)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(14.0);
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter)) {
                save_clicked = true;
            }
            ui.horizontal(|ui| {
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("保存更改 (Ctrl+Enter)", "Save (Ctrl+Enter)"),
                    p,
                )
                .clicked()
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
            list_id: t.list_id.clone(),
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
            recurrence: t.recurrence,
            estimate_minutes: t.estimate_minutes,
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
