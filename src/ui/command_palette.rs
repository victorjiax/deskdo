use crate::model::{MainTab, SidebarFilter};
use crate::theme::Palette;
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::DeskDoApp;
use chrono::{Duration, Local};
use eframe::egui::{
    self, Color32, CornerRadius, Key, Margin, Order, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};

struct CommandItem {
    id: String,
    icon: Icon,
    title: String,
    subtitle: String,
    shortcut: String,
    keywords: String,
}

/// Instant keyboard-first Command Palette (`Ctrl+K`) inspired by Linear & Super Productivity.
pub fn render_command_palette(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();
    let today = Local::now().date_naive();

    // Subtle dim backdrop click-to-dismiss
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("deskdo_cmd_palette_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(110));
            if resp.clicked() {
                app.command_palette_open = false;
            }
        });

    // Build dynamic command catalog
    let mut items: Vec<CommandItem> = vec![
        CommandItem {
            id: "act:new_task".into(),
            icon: Icon::Plus,
            title: i18n.pick("快速添加待办", "Quick Add Task").into(),
            subtitle: i18n.pick("打开自然语言快捷添加窗口", "Open NLP Quick Add modal").into(),
            shortcut: app.config.shortcuts.quick_add_in_app.clone(),
            keywords: "add new task create 新建 待办".into(),
        },
        CommandItem {
            id: "act:new_event".into(),
            icon: Icon::Calendar,
            title: i18n.pick("新建日历日程", "New Calendar Event").into(),
            subtitle: i18n.pick("快速添加 Google 日历日程", "Create a new calendar event").into(),
            shortcut: String::new(),
            keywords: "event calendar schedule 日程 会议".into(),
        },
        CommandItem {
            id: "act:sync".into(),
            icon: Icon::Sync,
            title: i18n.pick("立即同步 Google 与日历订阅", "Sync Google & ICS Feeds Now").into(),
            subtitle: i18n.pick("同步待办、日程与 .ics 订阅", "Sync tasks, calendar and ICS").into(),
            shortcut: "Ctrl+R".into(),
            keywords: "sync refresh cloud 同步 刷新".into(),
        },
        CommandItem {
            id: "act:sync_panel".into(),
            icon: Icon::Cloud,
            title: i18n.pick("查看同步状态与队列", "Inspect Sync Status & Queue").into(),
            subtitle: i18n.pick("打开同步状态详情与日志入口", "Open sync status panel & log").into(),
            shortcut: String::new(),
            keywords: "status queue log 同步状态 日志".into(),
        },
        CommandItem {
            id: "act:toggle_sidebar".into(),
            icon: Icon::Sidebar,
            title: if app.config.sidebar_collapsed {
                i18n.pick("展开左侧边栏", "Expand Sidebar").into()
            } else {
                i18n.pick("收起左侧边栏（仅显任务量）", "Collapse Sidebar (Compact Rail)").into()
            },
            subtitle: i18n.pick("切换完整侧边栏 / 极简任务量窄栏", "Toggle full / compact sidebar").into(),
            shortcut: "Ctrl+\\".into(),
            keywords: "sidebar collapse rail 侧边栏 收起 展开".into(),
        },
        CommandItem {
            id: "act:overdue_today".into(),
            icon: Icon::Alert,
            title: i18n.pick("一键将所有逾期任务顺延到今天", "Reschedule All Overdue Tasks to Today").into(),
            subtitle: i18n.pick("批量清理过期堆积待办", "Move every overdue task to today").into(),
            shortcut: String::new(),
            keywords: "overdue postpone reschedule 逾期 过期 顺延 今天".into(),
        },
        CommandItem {
            id: "act:pomodoro".into(),
            icon: if app.pomodoro.running { Icon::Pause } else { Icon::Play },
            title: if app.pomodoro.running {
                i18n.pick("暂停番茄专注时钟", "Pause Pomodoro Timer").into()
            } else {
                i18n.pick("开始番茄专注时钟", "Start Pomodoro Focus Timer").into()
            },
            subtitle: format!("{} ({})", i18n.pick("番茄专注", "Pomodoro"), app.pomodoro.formatted()),
            shortcut: String::new(),
            keywords: "pomodoro focus timer 番茄 专注 计时".into(),
        },
        CommandItem {
            id: "act:toggle_cal_widget".into(),
            icon: Icon::Pin,
            title: i18n.pick("显示 / 隐藏桌面日历插件", "Toggle Calendar Desktop Widget").into(),
            subtitle: i18n.pick("开关桌面透明日历待办小组件", "Show or hide calendar widget").into(),
            shortcut: String::new(),
            keywords: "widget desktop calendar 桌面插件 日历".into(),
        },
        CommandItem {
            id: "act:toggle_quad_widget".into(),
            icon: Icon::Matrix,
            title: i18n.pick("显示 / 隐藏桌面四象限插件", "Toggle Four-Quadrant Desktop Widget").into(),
            subtitle: i18n.pick("开关四象限矩阵桌面小组件", "Show or hide matrix widget").into(),
            shortcut: String::new(),
            keywords: "widget quadrant matrix 四象限 桌面插件".into(),
        },
        CommandItem {
            id: "view:list".into(),
            icon: Icon::List,
            title: i18n.pick("切换到「列表」视图", "Switch to List View").into(),
            subtitle: i18n.pick("按逾期/今日分组浏览待办", "Browse tasks in list view").into(),
            shortcut: String::new(),
            keywords: "view list 清单 列表".into(),
        },
        CommandItem {
            id: "view:board".into(),
            icon: Icon::Board,
            title: i18n.pick("切换到「优先级看板」视图", "Switch to Priority Board").into(),
            subtitle: i18n.pick("拖拽卡片调整高/中/低优先级", "Drag cards across priority columns").into(),
            shortcut: String::new(),
            keywords: "view board kanban 看板 优先级".into(),
        },
        CommandItem {
            id: "view:matrix".into(),
            icon: Icon::Matrix,
            title: i18n.pick("切换到「四象限矩阵」视图", "Switch to Eisenhower Matrix").into(),
            subtitle: i18n.pick("按重要紧急度聚焦核心任务", "Focus by urgency & importance").into(),
            shortcut: String::new(),
            keywords: "view matrix quadrant 四象限".into(),
        },
        CommandItem {
            id: "view:calendar".into(),
            icon: Icon::Calendar,
            title: i18n.pick("切换到「日历」视图", "Switch to Calendar View").into(),
            subtitle: i18n.pick("月/周视图同屏查看日程与未安排待办", "Month/Week calendar + unscheduled").into(),
            shortcut: String::new(),
            keywords: "view calendar 日历 月视图 周视图".into(),
        },
        CommandItem {
            id: "nav:today".into(),
            icon: Icon::Sun,
            title: i18n.pick("前往「今天」", "Go to Today").into(),
            subtitle: i18n.pick("查看今天到期及逾期任务", "Today & overdue tasks").into(),
            shortcut: String::new(),
            keywords: "today 今天".into(),
        },
        CommandItem {
            id: "nav:tomorrow".into(),
            icon: Icon::Tomorrow,
            title: i18n.pick("前往「明天」", "Go to Tomorrow").into(),
            subtitle: i18n.pick("提前查看明日安排", "Tomorrow's tasks").into(),
            shortcut: String::new(),
            keywords: "tomorrow 明天".into(),
        },
        CommandItem {
            id: "nav:overdue".into(),
            icon: Icon::Alert,
            title: i18n.pick("前往「已逾期」", "Go to Overdue").into(),
            subtitle: i18n.pick("集中处理逾期任务", "Review overdue tasks").into(),
            shortcut: String::new(),
            keywords: "overdue 逾期 过期".into(),
        },
        CommandItem {
            id: "nav:all".into(),
            icon: Icon::Inbox,
            title: i18n.pick("前往「全部任务」", "Go to All Tasks").into(),
            subtitle: i18n.pick("查看所有进行中的任务", "All active tasks").into(),
            shortcut: String::new(),
            keywords: "all inbox 全部".into(),
        },
        CommandItem {
            id: "nav:archive".into(),
            icon: Icon::Archive,
            title: i18n.pick("前往「归档 / 已完成」", "Go to Archive / Completed").into(),
            subtitle: i18n.pick("查看并恢复已完成任务", "Review and restore completed tasks").into(),
            shortcut: String::new(),
            keywords: "archive completed restore 归档 已完成 恢复".into(),
        },
        CommandItem {
            id: "act:settings".into(),
            icon: Icon::Settings,
            title: i18n.pick("打开设置", "Open Settings").into(),
            subtitle: i18n.pick("账号同步、外观主题、快捷键与 ICS 订阅", "Account, appearance, shortcuts & ICS").into(),
            shortcut: "Ctrl+,".into(),
            keywords: "settings preferences theme shortcut ics 设置 主题 快捷键".into(),
        },
    ];

    for list in &app.cache.task_lists {
        items.push(CommandItem {
            id: format!("list:{}", list.id),
            icon: Icon::List,
            title: format!("{} {}", i18n.pick("清单：", "List: "), list.title),
            subtitle: i18n.pick("跳转到该任务清单", "Jump to this task list").into(),
            shortcut: String::new(),
            keywords: format!("list 清单 {}", list.title.to_lowercase()),
        });
    }

    let q = app.command_palette_query.trim().to_lowercase();
    let filtered: Vec<&CommandItem> = items
        .iter()
        .filter(|it| {
            if q.is_empty() {
                return true;
            }
            it.title.to_lowercase().contains(&q)
                || it.subtitle.to_lowercase().contains(&q)
                || it.keywords.to_lowercase().contains(&q)
        })
        .collect();

    if !filtered.is_empty() && app.command_palette_index >= filtered.len() {
        app.command_palette_index = filtered.len() - 1;
    }

    let mut chosen_id: Option<String> = None;

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowDown)) && !filtered.is_empty()
    {
        app.command_palette_index = (app.command_palette_index + 1) % filtered.len();
    }
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::ArrowUp)) && !filtered.is_empty() {
        app.command_palette_index = if app.command_palette_index == 0 {
            filtered.len() - 1
        } else {
            app.command_palette_index - 1
        };
    }
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter)) {
        if let Some(it) = filtered.get(app.command_palette_index) {
            chosen_id = Some(it.id.clone());
        }
    }

    let palette_w = (screen.width() - 40.0).clamp(340.0, 520.0);
    let top_y = (screen.height() * 0.08).clamp(16.0, 64.0);
    let scroll_max_h = (screen.height() - top_y - 140.0).clamp(140.0, 330.0);

    egui::Area::new(egui::Id::new("deskdo_cmd_palette_window"))
        .order(Order::Foreground)
        .anchor(egui::Align2::CENTER_TOP, [0.0, top_y])
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(p.card_bg)
                .stroke(Stroke::new(1.2_f32, Palette::with_alpha(p.accent, 0.72)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(palette_w);

                    // Search bar
                    egui::Frame::NONE
                        .fill(p.input_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                                paint_icon(ui.painter(), ic_r, Icon::Command, p.accent);
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut app.command_palette_query)
                                        .frame(false)
                                        .desired_width(f32::INFINITY)
                                        .font(egui::FontId::proportional(13.5))
                                        .hint_text(crate::ui::components::soft_hint(
                                            i18n.pick(
                                                "输入命令或清单名，↑↓ 选择，Enter 执行...",
                                                "Type a command or list name, ↑↓ Enter...",
                                            ),
                                            13.0,
                                            p,
                                        )),
                                );
                                if app.command_palette_focus {
                                    resp.request_focus();
                                    app.command_palette_focus = false;
                                }
                            });
                        });

                    ui.add_space(8.0);

                    egui::ScrollArea::vertical()
                        .id_salt("cmd_palette_scroll")
                        .max_height(scroll_max_h)
                        .show(ui, |ui| {
                            if filtered.is_empty() {
                                ui.label(
                                    RichText::new(i18n.pick("没有匹配的命令", "No matching commands"))
                                        .size(12.5)
                                        .color(p.muted),
                                );
                            } else {
                                for (idx, item) in filtered.iter().enumerate() {
                                    let selected = idx == app.command_palette_index;
                                    let desired = Vec2::new(ui.available_width(), 42.0);
                                    let (rect, resp) =
                                        ui.allocate_exact_size(desired, Sense::click());
                                    if resp.hovered() {
                                        app.command_palette_index = idx;
                                    }
                                    if selected {
                                        ui.painter().rect(
                                            rect,
                                            CornerRadius::same(9),
                                            p.accent_soft,
                                            Stroke::new(
                                                1.0_f32,
                                                Palette::with_alpha(p.accent, 0.5),
                                            ),
                                            StrokeKind::Inside,
                                        );
                                    }
                                    let ir = Rect::from_center_size(
                                        Pos2::new(rect.left() + 18.0, rect.center().y),
                                        Vec2::splat(15.0),
                                    );
                                    paint_icon(
                                        ui.painter(),
                                        ir,
                                        item.icon,
                                        if selected { p.accent } else { p.muted },
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 36.0, rect.top() + 13.0),
                                        egui::Align2::LEFT_CENTER,
                                        &item.title,
                                        egui::FontId::proportional(13.0),
                                        p.text,
                                    );
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 36.0, rect.top() + 29.0),
                                        egui::Align2::LEFT_CENTER,
                                        &item.subtitle,
                                        egui::FontId::proportional(11.0),
                                        p.muted,
                                    );
                                    if !item.shortcut.is_empty() {
                                        ui.painter().text(
                                            Pos2::new(rect.right() - 10.0, rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            &item.shortcut,
                                            egui::FontId::monospace(11.0),
                                            p.muted,
                                        );
                                    }
                                    if resp.clicked() {
                                        chosen_id = Some(item.id.clone());
                                    }
                                }
                            }
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if is_zh {
                                "↑↓ 切换 · Enter 执行 · Esc 关闭"
                            } else {
                                "↑↓ Navigate · Enter Run · Esc Close"
                            })
                            .size(11.0)
                            .color(p.muted),
                        );
                    });
                });
        });

    if let Some(id) = chosen_id {
        app.command_palette_open = false;
        app.command_palette_query.clear();
        if let Some(list_id) = id.strip_prefix("list:") {
            app.sidebar_filter = SidebarFilter::List(list_id.to_string());
            app.active_tab = MainTab::List;
            return;
        }
        match id.as_str() {
            "act:new_task" => app.open_quick_add(false),
            "act:new_event" => app.open_quick_add(true),
            "act:sync" => {
                app.trigger_sync();
                app.trigger_ics_sync();
            }
            "act:sync_panel" => app.show_sync_panel = !app.show_sync_panel,
            "act:toggle_sidebar" => {
                app.config.sidebar_collapsed = !app.config.sidebar_collapsed;
                app.save_config();
            }
            "act:overdue_today" => {
                let n = app.cache.reschedule_overdue_tasks(
                    today,
                    today,
                    crate::platform::has_saved_tokens(),
                );
                app.save_cache();
                if n > 0 {
                    app.trigger_sync();
                    app.set_banner(if is_zh {
                        format!("已将 {n} 项逾期任务一键顺延到今天")
                    } else {
                        format!("Rescheduled {n} overdue tasks to Today")
                    });
                } else {
                    app.set_banner(if is_zh {
                        "当前没有逾期任务"
                    } else {
                        "No overdue tasks"
                    });
                }
            }
            "act:pomodoro" => {
                if !app.pomodoro.running
                    && !app.pomodoro.is_break
                    && app.pomodoro.is_at_full_duration()
                {
                    app.open_pomodoro_picker();
                } else {
                    app.pomodoro.toggle();
                    app.sync_tray_tooltip();
                }
            }
            "act:toggle_cal_widget" => {
                app.config.widget.enabled = !app.config.widget.enabled;
                app.widget_style_applied = false;
                app.save_config();
            }
            "act:toggle_quad_widget" => {
                app.config.quadrant_widget.enabled = !app.config.quadrant_widget.enabled;
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }
            "view:list" => app.active_tab = MainTab::List,
            "view:board" => app.active_tab = MainTab::Board,
            "view:matrix" => app.active_tab = MainTab::Matrix,
            "view:calendar" => app.active_tab = MainTab::Calendar,
            "nav:today" => app.sidebar_filter = SidebarFilter::Today,
            "nav:tomorrow" => app.sidebar_filter = SidebarFilter::Tomorrow,
            "nav:overdue" => app.sidebar_filter = SidebarFilter::Overdue,
            "nav:all" => app.sidebar_filter = SidebarFilter::AllTasks,
            "nav:archive" => app.sidebar_filter = SidebarFilter::Archive,
            "act:settings" => app.show_settings = true,
            _ => {}
        }
        let _ = Duration::days(1);
    }
}
