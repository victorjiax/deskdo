mod board_matrix;
mod calendar;
mod drawer;
mod focus;
mod list;

use board_matrix::{render_board_view, render_matrix_view};
use calendar::render_calendar_view;
use drawer::{
    render_event_detail_drawer, render_readonly_event_detail_drawer, render_task_detail_drawer,
};
use focus::{render_focus_view, render_pomodoro_modal};
use list::{filtered_tasks, render_list_view};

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
    // (skipped when maximized so full-screen edges sit flush like native Win11 windows)
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if !is_maximized {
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
    }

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

    let shell_fill = main_shell_bg(app, p);
    let island_fill = main_island_bg(app, p);

    // ── Left Sidebar (Floating 20px Rounded Glass Island: Expanded OR Compact Count Rail) ──
    if app.config.sidebar_collapsed {
        egui::SidePanel::left("deskdo_sidebar_rail")
            .resizable(false)
            .exact_width(68.0)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(shell_fill)
                    .inner_margin(Margin {
                        left: 10,
                        right: 2,
                        top: 8,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(island_fill)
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
                    .fill(shell_fill)
                    .inner_margin(Margin {
                        left: 10,
                        right: 2,
                        top: 8,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(island_fill)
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
                                        .size(12.0)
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
                                            ui.close();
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
                                                ui.close();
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
                                                app.trigger_all_syncs();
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
        let max_drawer_w = (ctx.screen_rect().width() * 0.42).clamp(260.0, 520.0);
        let drawer_w = app.config.detail_drawer_width.clamp(260.0, max_drawer_w);
        let drawer_resp = egui::SidePanel::right("deskdo_detail_drawer")
            .resizable(true)
            .default_width(drawer_w)
            .width_range(260.0..=max_drawer_w)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(shell_fill)
                    .inner_margin(Margin {
                        left: 2,
                        right: 10,
                        top: 8,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(island_fill)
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
        let actual_w = drawer_resp.response.rect.width().clamp(260.0, 520.0);
        if actual_w.is_finite() && (actual_w - app.config.detail_drawer_width).abs() >= 4.0 {
            app.config.detail_drawer_width = actual_w;
            app.widget_config_dirty_since = Some(std::time::Instant::now());
        }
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
                .fill(shell_fill)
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
                    crate::model::UndoKind::EventDeleted { .. } => {
                        (i18n.pick("已删除日程", "Deleted Event"), p.danger, Icon::Calendar)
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

            // Actionable In-App Reminder Card (Snooze 10m / Join Meeting / Start Focus / Mark Done)
            if let Some(rem) = app.active_reminder.clone() {
                let mut dismiss = false;
                let mut snooze = false;
                egui::Frame::NONE
                    .fill(Palette::with_alpha(p.accent, 0.11))
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.45)))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            paint_icon(ui.painter(), ir, Icon::Clock, p.accent);
                            ui.label(
                                RichText::new(format!("{} · {}", rem.title, rem.body))
                                    .size(12.5)
                                    .strong()
                                    .color(p.text),
                            );
                            match &rem.target {
                                crate::ui::ReminderTarget::Event {
                                    event_id,
                                    meeting_url,
                                } => {
                                    if let Some(url) = meeting_url {
                                        if pill_chip(
                                            ui,
                                            i18n.pick("一键入会", "Join"),
                                            true,
                                            p,
                                        )
                                        .clicked()
                                        {
                                            let _ = open::that(url);
                                            dismiss = true;
                                        }
                                    }
                                    if pill_chip(
                                        ui,
                                        i18n.pick("查看", "View"),
                                        false,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        let ev_opt = app
                                            .cache
                                            .all_events()
                                            .find(|e| e.id == *event_id)
                                            .cloned();
                                        if let Some(ev) = ev_opt {
                                            app.active_tab = MainTab::Calendar;
                                            app.main_selected_date = ev.start_date;
                                            app.main_calendar_month = NaiveDate::from_ymd_opt(
                                                ev.start_date.year(),
                                                ev.start_date.month(),
                                                1,
                                            )
                                            .unwrap_or(ev.start_date);
                                            app.open_event_detail(&ev);
                                        }
                                        dismiss = true;
                                    }
                                }
                                crate::ui::ReminderTarget::Task { task_id } => {
                                    if pill_chip(
                                        ui,
                                        i18n.pick("开始专注", "Focus"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        if let Some(t) = app
                                            .cache
                                            .tasks
                                            .iter()
                                            .find(|t| t.id == *task_id)
                                            .cloned()
                                        {
                                            app.pomodoro.focus_on_task_with_id(
                                                Some(t.id.clone()),
                                                t.title.clone(),
                                            );
                                            app.pomodoro.running = true;
                                            app.last_pomodoro_tick = std::time::Instant::now();
                                            app.sync_tray_tooltip();
                                        }
                                        dismiss = true;
                                    }
                                    if pill_chip(
                                        ui,
                                        i18n.pick("完成", "Done"),
                                        false,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        app.toggle_task_complete(task_id, 8);
                                        dismiss = true;
                                    }
                                }
                            }
                            if pill_chip(
                                ui,
                                i18n.pick("稍后 10m", "Snooze 10m"),
                                false,
                                p,
                            )
                            .clicked()
                            {
                                snooze = true;
                            }
                            if icon_button(
                                ui,
                                Icon::Close,
                                20.0,
                                p.muted,
                                p.card_hover,
                                i18n.pick("关闭提醒", "Dismiss"),
                            )
                            .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    });
                if snooze {
                    app.snoozed_reminders.push((
                        rem,
                        std::time::Instant::now() + std::time::Duration::from_secs(600),
                    ));
                    app.active_reminder = None;
                    app.set_banner(
                        i18n.pick("已延后 10 分钟再次提醒", "Snoozed reminder for 10 minutes")
                            .to_string(),
                    );
                } else if dismiss {
                    app.active_reminder = None;
                }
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


pub(super) fn paint_hairline(ui: &mut egui::Ui, color: Color32) {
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
fn main_shell_bg(app: &DeskDoApp, p: Palette) -> Color32 {
    if !app.dwm_backdrop_active {
        return p.bg;
    }
    match app.config.window_backdrop {
        crate::config::WindowBackdrop::Solid => p.bg,
        crate::config::WindowBackdrop::Mica => {
            Palette::with_alpha(p.bg, if p.is_dark { 0.72 } else { 0.78 })
        }
        crate::config::WindowBackdrop::Acrylic => {
            Palette::with_alpha(p.bg, if p.is_dark { 0.58 } else { 0.66 })
        }
    }
}

fn main_island_bg(app: &DeskDoApp, p: Palette) -> Color32 {
    if !app.dwm_backdrop_active {
        return p.sidebar_bg;
    }
    match app.config.window_backdrop {
        crate::config::WindowBackdrop::Solid => p.sidebar_bg,
        crate::config::WindowBackdrop::Mica => {
            Palette::with_alpha(p.sidebar_bg, if p.is_dark { 0.84 } else { 0.86 })
        }
        crate::config::WindowBackdrop::Acrylic => {
            Palette::with_alpha(p.sidebar_bg, if p.is_dark { 0.76 } else { 0.80 })
        }
    }
}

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
                .fill(main_shell_bg(app, p))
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

            let raw_mode_chip = if app.cache.account_email.is_some() {
                None
            } else if app.cache.is_demo_data {
                Some(i18n.pick("演示", "Demo"))
            } else {
                Some(i18n.pick("本地", "Local"))
            };
            let core_left = 96.0_f32;
            let chip_extra = 44.0_f32;
            let core_right = 212.0_f32;
            let weather_extra = 76.0_f32;
            let pomo_extra = 108.0_f32;
            let bar_w = bar_rect.width();

            let mut show_mode_chip = raw_mode_chip.is_some();
            let mut show_weather_pill = app.config.weather.enabled
                && app.config.weather.show_in_main_window
                && app.cache.weather.is_some();
            let mut show_pomo_pill = app.pomodoro.running
                || !app.pomodoro.is_at_full_duration()
                || app.pomodoro.task_title.is_some();

            let needed_w = |chip: bool, weather: bool, pomo: bool| -> f32 {
                core_left
                    + if chip { chip_extra } else { 0.0 }
                    + tabs_w
                    + core_right
                    + if weather { weather_extra } else { 0.0 }
                    + if pomo { pomo_extra } else { 0.0 }
                    + 16.0
            };
            if needed_w(show_mode_chip, show_weather_pill, show_pomo_pill) > bar_w {
                show_mode_chip = false;
            }
            if needed_w(show_mode_chip, show_weather_pill, show_pomo_pill) > bar_w {
                show_weather_pill = false;
            }
            if needed_w(show_mode_chip, show_weather_pill, show_pomo_pill) > bar_w {
                show_pomo_pill = false;
            }

            let mode_chip = if show_mode_chip { raw_mode_chip } else { None };
            let left_reserve = core_left + if show_mode_chip { chip_extra } else { 0.0 };
            let right_reserve = core_right
                + if show_weather_pill { weather_extra } else { 0.0 }
                + if show_pomo_pill { pomo_extra } else { 0.0 };

            let ideal_tabs_left = bar_rect.center().x - tabs_w * 0.5;
            let min_tabs_left = bar_rect.left() + left_reserve;
            let max_tabs_left = (bar_rect.right() - right_reserve - tabs_w).max(min_tabs_left);
            let tabs_left = ideal_tabs_left.clamp(min_tabs_left, max_tabs_left);

            // ── 1. Left Brand Zone (clean, anchored left, vertically centered) ──
            let left_rect = Rect::from_min_max(
                bar_rect.left_top(),
                Pos2::new((tabs_left - 8.0).max(bar_rect.left() + 88.0), bar_rect.bottom()),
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
                            egui::FontId::proportional(11.0),
                            p.muted,
                        );
                        let (cr, _) = ui.allocate_exact_size(
                            Vec2::new(cg.size().x + 10.0, 19.0),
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
            let right_zone_left = (tabs_left + tabs_w + 8.0).min((bar_rect.right() - core_right).max(min_tabs_left + 120.0));
            let center_rect = Rect::from_min_max(
                Pos2::new(tabs_left, bar_rect.top()),
                Pos2::new((tabs_left + tabs_w + 4.0).min(right_zone_left - 2.0), bar_rect.bottom()),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(center_rect)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.set_clip_rect(center_rect);
                    segmented_tabs(ui, &tab_items, &mut app.active_tab, p);
                },
            );

            // ── 3. Right Utility & Native Window Controls Zone (all exact 26px height!) ──
            let right_rect = Rect::from_min_max(
                Pos2::new(right_zone_left, bar_rect.top()),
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
                        egui::Popup::toggle_id(ui.ctx(), menu_id);
                    }
                    crate::ui::components::show_popup_below(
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
                                if platform::has_saved_tokens() || app.config.dav.enabled {
                                    app.trigger_full_sync();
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

    if crate::ui::components::modal_scrim(ctx, "deskdo_sync_modal_backdrop", p) {
        should_close = true;
    }

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(340.0, 440.0);
    let max_h = (screen.y - 48.0).clamp(260.0, 440.0);

    let win_resp = egui::Window::new("deskdo_sync_status_modal")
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
                .stroke(Stroke::new(1.1_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width((win_w - 36.0).max(300.0));
            if crate::ui::components::modal_header(
                ui,
                Icon::Cloud,
                i18n.pick("同步状态", "Sync Status"),
                i18n.pick("关闭 (Esc)", "Close (Esc)"),
                p,
            ) {
                should_close = true;
            }
            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .id_salt("sync_status_modal_scroll")
                .auto_shrink([false, true])
                .max_height((max_h - 80.0).max(180.0))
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
                            let route_suffix = if app.google_synced_via_mirror {
                                i18n.pick("（经个人反代）", " (via mirror)")
                            } else {
                                ""
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{short_status}{route_suffix} · {}: {last_sync}",
                                    i18n.pick("上次同步", "Last sync")
                                ))
                                .size(12.5)
                                .color(p.muted),
                            );
                        });
                    });
                });

            ui.add_space(10.0);

            // Live metrics grid
            let pending_cnt = app.cache.pending_ops.len()
                + app.cache.caldav_dirty_ids.len()
                + app.cache.caldav_pending_deletes.len();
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
                            ui.label(RichText::new(*label).size(11.5).color(p.muted));
                            ui.label(RichText::new(value).size(13.5).strong().color(*col));
                        });
                }
            });

            if app.config.dav.enabled {
                ui.add_space(8.0);
                let is_caldav = app.is_caldav_enabled();
                let (dav_dot, dav_text) = if app.dav_syncing {
                    (
                        p.accent,
                        i18n.pick("正在同步...", "Syncing...").to_string(),
                    )
                } else if let Some((msg, is_err)) = &app.dav_last_status {
                    (
                        if *is_err { p.danger } else { p.success },
                        msg.clone(),
                    )
                } else {
                    (
                        p.muted,
                        i18n.pick("已启用，等待首次同步", "Enabled, awaiting first sync")
                            .to_string(),
                    )
                };
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (dr, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.8, dav_dot);
                            ui.label(
                                RichText::new(if is_caldav {
                                    i18n.pick("CalDAV 双向日历", "CalDAV Calendar")
                                } else {
                                    i18n.pick("WebDAV 备份同步", "WebDAV Sync")
                                })
                                .size(12.0)
                                .strong()
                                .color(p.text),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if surface_button(
                                    ui,
                                    None,
                                    i18n.pick("同步", "Sync"),
                                    !app.dav_syncing,
                                    p,
                                )
                                .clicked()
                                {
                                    app.trigger_dav_sync();
                                }
                            });
                        });
                        ui.add(
                            egui::Label::new(
                                RichText::new(dav_text).size(11.5).color(
                                    if app.dav_last_status.as_ref().is_some_and(|(_, e)| *e) {
                                        p.danger
                                    } else {
                                        p.muted
                                    },
                                ),
                            )
                            .wrap(),
                        );
                    });
            }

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
                    .size(12.0)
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
                        app.trigger_full_sync();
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

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    if should_close {
        open = false;
    }
    app.show_sync_panel = open;
}


/// Crisp pure-vector empty state illustration card for List, Board, and Calendar views.
pub(super) fn render_vector_empty_state(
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

pub(super) fn render_toolbar_search(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette, width: f32) {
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


pub(super) fn event_matches_source_filter(ev: &CalendarEvent, filter: Option<&str>) -> bool {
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
