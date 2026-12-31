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
            subtitle: i18n.pick("月/周/日时间轴查看日程与未安排待办", "Month/Week/Day calendar + unscheduled").into(),
            shortcut: String::new(),
            keywords: "view calendar 日历 月视图 周视图".into(),
        },
        CommandItem {
            id: "view:calendar_day".into(),
            icon: Icon::CalendarDay,
            title: i18n.pick("打开日历「日时间轴」视图", "Open Calendar Day Timeline").into(),
            subtitle: i18n.pick("24 小时垂直时间轴、实时红线与点击时段新建", "24h timeline with current-time line").into(),
            shortcut: String::new(),
            keywords: "day timeline schedule 日视图 时间轴 日程".into(),
        },
        CommandItem {
            id: "view:focus".into(),
            icon: Icon::Focus,
            title: i18n.pick("切换到「番茄专注」视图", "Switch to Focus View").into(),
            subtitle: i18n.pick("打开发光专注钟、每日目标环与 7 日趋势", "Open Focus dial, daily goal & 7-day trend").into(),
            shortcut: "Ctrl+5".into(),
            keywords: "view focus pomodoro 番茄 专注 统计".into(),
        },
        CommandItem {
            id: "act:toggle_mini_pomo".into(),
            icon: Icon::Clock,
            title: i18n.pick("显示 / 隐藏悬浮迷你番茄条", "Toggle Floating Mini Pomodoro Bar").into(),
            subtitle: i18n.pick("在屏幕角落常驻极简倒计时圆环条", "Compact always-on-top focus bar").into(),
            shortcut: String::new(),
            keywords: "mini pomodoro float focus bar 悬浮 迷你 番茄".into(),
        },
        CommandItem {
            id: "act:check_update".into(),
            icon: Icon::Download,
            title: i18n.pick("检查软件更新", "Check for Updates").into(),
            subtitle: i18n.pick("从 GitHub Releases 检查并下载最新版本", "Check GitHub Releases for latest DeskDo").into(),
            shortcut: String::new(),
            keywords: "update upgrade version github 更新 升级 版本".into(),
        },
        CommandItem {
            id: "act:toggle_theme".into(),
            icon: Icon::Moon,
            title: i18n.pick("切换深色 / 浅色主题", "Toggle Dark / Light Theme").into(),
            subtitle: i18n.pick("在精致深色与清透浅色间快速切换", "Quickly switch dark/light appearance").into(),
            shortcut: String::new(),
            keywords: "theme dark light 主题 深色 浅色 暗黑".into(),
        },
        CommandItem {
            id: "act:export_backup".into(),
            icon: Icon::Archive,
            title: i18n.pick("导出本地 JSON 备份快照", "Export Local JSON Backup").into(),
            subtitle: i18n.pick("保存全部配置、待办与专注历史到本地快照", "Save config & tasks snapshot locally").into(),
            shortcut: String::new(),
            keywords: "backup export json 备份 导出 快照".into(),
        },
        CommandItem {
            id: "act:export_weekly_md".into(),
            icon: Icon::Download,
            title: i18n.pick("导出近 7 日周报 Markdown", "Export Weekly Focus Markdown").into(),
            subtitle: i18n.pick("生成专注工时、已完成任务与习惯周报", "Generate 7-day tasks, focus & habits report").into(),
            shortcut: String::new(),
            keywords: "weekly markdown report export 周报 工时 导出".into(),
        },
        CommandItem {
            id: "act:export_todo_txt".into(),
            icon: Icon::List,
            title: i18n.pick("导出标准 todo.txt 文件", "Export Standard todo.txt").into(),
            subtitle: i18n.pick("导出纯文本开放格式待办清单", "Export plain-text open todo.txt format").into(),
            shortcut: String::new(),
            keywords: "todotxt export interop 导出 纯文本".into(),
        },
        CommandItem {
            id: "act:sync_dav".into(),
            icon: Icon::Cloud,
            title: i18n.pick("立即同步 WebDAV / CalDAV", "Sync WebDAV / CalDAV Now").into(),
            subtitle: i18n.pick("同步坚果云 / Nextcloud 数据与日程", "Sync self-hosted WebDAV & CalDAV").into(),
            shortcut: String::new(),
            keywords: "webdav caldav nextcloud jianguoyun 坚果云 同步".into(),
        },
        CommandItem {
            id: "act:toggle_task_list_link".into(),
            icon: Icon::List,
            title: if app.config.link_task_open_to_list {
                i18n.pick("关闭「打开任务自动联动清单」", "Disable Task-to-List Auto Linkage").into()
            } else {
                i18n.pick("开启「打开任务自动联动清单」", "Enable Task-to-List Auto Linkage").into()
            },
            subtitle: i18n.pick("打开任务详情时是否自动切换左侧所属清单", "Auto-switch sidebar list when opening a task").into(),
            shortcut: String::new(),
            keywords: "link list sidebar 联动 清单 切换".into(),
        },
        CommandItem {
            id: "act:toggle_iso_week".into(),
            icon: Icon::Calendar,
            title: i18n.pick("切换月历 ISO 周次列 (W01–W53)", "Toggle ISO Week Numbers (W01–W53)").into(),
            subtitle: i18n.pick("在月视图左侧显示或隐藏周次编号", "Show/hide week numbers on month grid").into(),
            shortcut: String::new(),
            keywords: "iso week number calendar 周次 周数 日历".into(),
        },
        CommandItem {
            id: "act:toggle_eye_care".into(),
            icon: Icon::Sun,
            title: i18n.pick("开关护眼与久坐休息提醒", "Toggle Eye-Care Break Reminder").into(),
            subtitle: i18n.pick("按间隔柔和提醒远眺休息", "Periodic 20-20-20 eye-care break alerts").into(),
            shortcut: String::new(),
            keywords: "eye care break stretchly 护眼 休息 久坐".into(),
        },
        CommandItem {
            id: "act:reset_widgets".into(),
            icon: Icon::MapPin,
            title: i18n.pick("桌面插件一键归位到主屏", "Reset Desktop Widgets to Primary Screen").into(),
            subtitle: i18n.pick("将桌面日历与四象限插件拉回主屏可见区域", "Move desktop widgets back into view").into(),
            shortcut: String::new(),
            keywords: "reset widget monitor position 归位 插件 位置 显示器".into(),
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
            title: i18n.pick("前往「逾期」", "Go to Overdue").into(),
            subtitle: i18n.pick("集中处理逾期任务", "Review overdue tasks").into(),
            shortcut: String::new(),
            keywords: "overdue 逾期 过期".into(),
        },
        CommandItem {
            id: "nav:all".into(),
            icon: Icon::Inbox,
            title: i18n.pick("前往「全部」", "Go to All Tasks").into(),
            subtitle: i18n.pick("查看所有进行中的任务", "All active tasks").into(),
            shortcut: String::new(),
            keywords: "all inbox 全部".into(),
        },
        CommandItem {
            id: "nav:archive".into(),
            icon: Icon::Archive,
            title: i18n.pick("前往「已完成」", "Go to Completed").into(),
            subtitle: i18n.pick("查看并恢复已完成任务", "Review and restore completed tasks").into(),
            shortcut: String::new(),
            keywords: "archive completed restore 归档 已完成 恢复".into(),
        },
        CommandItem {
            id: "act:settings".into(),
            icon: Icon::Settings,
            title: i18n.pick("打开设置", "Open Settings").into(),
            subtitle: i18n.pick("账号同步、外观主题、更新与快捷键", "Account, appearance, updates & shortcuts").into(),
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
    if !q.is_empty() {
        // Live search across active tasks (up to 12 matches, zero persistent RAM)
        let mut task_hits = 0usize;
        for t in &app.cache.tasks {
            if !t.is_active() {
                continue;
            }
            let list_name = app
                .cache
                .task_lists
                .iter()
                .find(|l| l.id == t.list_id)
                .map(|l| l.title.as_str())
                .unwrap_or("");
            let notes_clean =
                crate::storage::strip_metadata_from_notes(t.notes.as_deref()).unwrap_or_default();
            let matches = t.title.to_lowercase().contains(&q)
                || notes_clean.to_lowercase().contains(&q)
                || list_name.to_lowercase().contains(&q);
            if matches {
                let mut meta_parts: Vec<String> = Vec::new();
                meta_parts.push(i18n.pick("待办", "Task").to_string());
                if !list_name.is_empty() {
                    meta_parts.push(list_name.to_string());
                }
                if let Some(d) = t.due_date {
                    meta_parts.push(d.format("%m-%d").to_string());
                }
                if let Some(tm) = t.reminder_time {
                    meta_parts.push(tm.format("%H:%M").to_string());
                }
                items.push(CommandItem {
                    id: format!("task:{}", t.id),
                    icon: Icon::Check,
                    title: t.title.clone(),
                    subtitle: meta_parts.join(" · "),
                    shortcut: t.quadrant.code().to_string(),
                    keywords: format!("{} {}", t.title.to_lowercase(), notes_clean.to_lowercase()),
                });
                task_hits += 1;
                if task_hits >= 12 {
                    break;
                }
            }
        }

        // Live search across visible calendar events (Google + Outlook/ICS + CalDAV, up to 8 matches)
        let mut event_hits = 0usize;
        for ev in app.cache.all_events() {
            if app.config.hidden_calendar_ids.contains(&ev.calendar_id) {
                continue;
            }
            let desc = ev.description.as_deref().unwrap_or("");
            let loc = ev.location.as_deref().unwrap_or("");
            let matches = ev.summary.to_lowercase().contains(&q)
                || desc.to_lowercase().contains(&q)
                || loc.to_lowercase().contains(&q);
            if matches {
                let date_part = if ev.start_date == ev.end_date {
                    ev.start_date.format("%Y-%m-%d").to_string()
                } else {
                    format!(
                        "{} ~ {}",
                        ev.start_date.format("%m-%d"),
                        ev.end_date.format("%m-%d")
                    )
                };
                items.push(CommandItem {
                    id: format!("event:{}", ev.id),
                    icon: Icon::Calendar,
                    title: ev.summary.clone(),
                    subtitle: format!(
                        "{} · {} · {}",
                        i18n.pick("日程", "Event"),
                        date_part,
                        ev.time_label()
                    ),
                    shortcut: String::new(),
                    keywords: format!(
                        "{} {} {}",
                        ev.summary.to_lowercase(),
                        desc.to_lowercase(),
                        loc.to_lowercase()
                    ),
                });
                event_hits += 1;
                if event_hits >= 8 {
                    break;
                }
            }
        }
    }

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
                                                "搜索命令、任务、日程或清单，↑↓ 选择，Enter 跳转...",
                                                "Search commands, tasks, events or lists, ↑↓ Enter...",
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
                                    RichText::new(i18n.pick("没有匹配的命令、任务或日程", "No matching commands, tasks, or events"))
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
                            .size(12.0)
                            .color(p.muted),
                        );
                    });
                });
        });

    if let Some(id) = chosen_id {
        app.command_palette_open = false;
        app.command_palette_query.clear();
        if let Some(list_id) = id.strip_prefix("list:") {
            app.set_sidebar_filter(SidebarFilter::List(list_id.to_string()));
            app.active_tab = MainTab::List;
            return;
        }
        if let Some(task_id) = id.strip_prefix("task:") {
            app.open_task_in_main(ctx, task_id);
            return;
        }
        if let Some(event_id) = id.strip_prefix("event:") {
            let found_ev = app.cache.all_events().find(|e| e.id == event_id).cloned();
            if let Some(ev) = found_ev {
                app.open_event_in_main(ctx, &ev);
            }
            return;
        }
        match id.as_str() {
            "act:new_task" => app.open_quick_add(false),
            "act:new_event" => app.open_quick_add(true),
            "act:sync" => {
                app.trigger_full_sync();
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
                let next = !app.config.widget.enabled;
                app.set_desktop_widget_enabled(next);
            }
            "act:toggle_quad_widget" => {
                let next = !app.config.quadrant_widget.enabled;
                app.set_quadrant_widget_enabled(next);
            }
            "view:list" => app.active_tab = MainTab::List,
            "view:board" => app.active_tab = MainTab::Board,
            "view:matrix" => app.active_tab = MainTab::Matrix,
            "view:calendar" => app.active_tab = MainTab::Calendar,
            "view:calendar_day" => {
                app.active_tab = MainTab::Calendar;
                app.calendar_mode = crate::model::CalendarLayoutMode::Day;
            }
            "view:focus" => app.active_tab = MainTab::Focus,
            "act:toggle_mini_pomo" => {
                let next = !app.config.show_mini_pomodoro_widget;
                app.set_mini_pomodoro_enabled(next);
            }
            "act:check_update" => {
                app.show_settings = true;
                app.settings_tab = crate::ui::SettingsTab::Data;
                app.trigger_check_for_update(true);
            }
            "act:toggle_theme" => {
                app.config.theme = if p.is_dark {
                    crate::config::ThemePreset::Light
                } else {
                    crate::config::ThemePreset::Dark
                };
                app.save_config();
            }
            "act:export_backup" => app.export_backup_json(),
            "act:export_weekly_md" => app.export_interop_file("weekly_md"),
            "act:export_todo_txt" => app.export_interop_file("todo_txt"),
            "act:sync_dav" => {
                if app.config.dav.enabled {
                    app.trigger_dav_sync();
                } else {
                    app.show_settings = true;
                    app.settings_tab = crate::ui::SettingsTab::Account;
                }
            }
            "act:toggle_task_list_link" => {
                app.config.link_task_open_to_list = !app.config.link_task_open_to_list;
                app.save_config();
                app.set_banner(if app.config.link_task_open_to_list {
                    i18n.pick("已开启：打开任务时自动联动到所属清单", "Enabled task-to-list linkage")
                } else {
                    i18n.pick("已关闭：打开任务保持当前视图不跳清单", "Disabled task-to-list linkage")
                });
            }
            "act:toggle_iso_week" => {
                app.config.show_iso_week_numbers = !app.config.show_iso_week_numbers;
                app.save_config();
            }
            "act:toggle_eye_care" => {
                app.config.eye_care_enabled = !app.config.eye_care_enabled;
                app.eye_care_since = std::time::Instant::now();
                app.save_config();
            }
            "act:reset_widgets" => {
                app.reset_widget_position(ctx);
                app.reset_quadrant_widget_position(ctx);
            }
            "nav:today" => {
                app.set_sidebar_filter(SidebarFilter::Today);
                app.active_tab = MainTab::List;
            }
            "nav:tomorrow" => {
                app.set_sidebar_filter(SidebarFilter::Tomorrow);
                app.active_tab = MainTab::List;
            }
            "nav:overdue" => {
                app.set_sidebar_filter(SidebarFilter::Overdue);
                app.active_tab = MainTab::List;
            }
            "nav:all" => {
                app.set_sidebar_filter(SidebarFilter::AllTasks);
                app.active_tab = MainTab::List;
            }
            "nav:archive" => {
                app.set_sidebar_filter(SidebarFilter::Archive);
                app.active_tab = MainTab::List;
            }
            "act:settings" => app.show_settings = true,
            _ => {}
        }
        let _ = Duration::days(1);
    }
}
