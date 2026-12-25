use crate::config::{AccentPreset, Language, ThemePreset};
use crate::model::SyncStatus;
use crate::platform;
use crate::theme::{parse_hex_color, Palette};
use crate::ui::components::{accent_button, surface_button};
use crate::ui::icons::Icon;
use crate::ui::{install_lightweight_fonts, DeskDoApp};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

pub fn render_settings_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let mut open = app.show_settings;

    egui::Window::new(i18n.settings())
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([600.0, 560.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::NONE
                .fill(p.card_bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(20)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // ── Section 1: Google Account & Sync ──
                section_card(ui, p, i18n.pick("Google 账号与同步", "Google Account & Sync"), |ui| {
                    ui.label(
                        RichText::new(i18n.pick(
                            "DeskDo 无任何中转服务器，直连 Google API，Token 加密存储在 Windows 凭据管理器。请填入 Google Cloud Console 桌面应用 Client ID（见 docs/GOOGLE_OAUTH_SETUP.md）。",
                            "Zero backend servers. Connects directly to Google APIs with tokens stored in Windows Credential Manager (see docs/GOOGLE_OAUTH_SETUP.md).",
                        ))
                        .size(12.0)
                        .color(p.muted),
                    );
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Client ID:").size(12.5));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.google_client_id)
                                    .desired_width(380.0)
                                    .hint_text("xxxx.apps.googleusercontent.com"),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Client Secret:").size(12.5));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.google_client_secret)
                                    .password(true)
                                    .desired_width(355.0)
                                    .hint_text(i18n.pick("可选（建议填写）", "Optional")),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                    });

                    if ui
                        .checkbox(
                            &mut app.config.calendar_read_only,
                            i18n.pick(
                                "仅请求只读日历权限 (calendar.events.readonly，最小权限)",
                                "Read-only Calendar scope (calendar.events.readonly)",
                            ),
                        )
                        .changed()
                    {
                        app.save_config();
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let busy = matches!(
                            app.sync_status,
                            SyncStatus::Authenticating | SyncStatus::Syncing
                        );
                        if !platform::has_saved_tokens() {
                            let ready = !busy && !app.config.google_client_id.trim().is_empty();
                            if ready {
                                if accent_button(
                                    ui,
                                    Some(Icon::Sync),
                                    i18n.pick("连接 Google 账号", "Connect Google Account"),
                                    p,
                                )
                                .clicked()
                                {
                                    app.trigger_sign_in();
                                }
                            } else {
                                surface_button(
                                    ui,
                                    Some(Icon::Sync),
                                    i18n.pick("请先填写 Client ID", "Enter Client ID first"),
                                    false,
                                    p,
                                );
                            }
                        } else {
                            if surface_button(
                                ui,
                                Some(Icon::Sync),
                                i18n.pick("立即刷新同步", "Refresh & Sync"),
                                !busy,
                                p,
                            )
                            .clicked()
                            {
                                app.trigger_sync();
                            }
                            if ui
                                .button(
                                    RichText::new(i18n.pick("退出并清除令牌", "Sign Out & Revoke"))
                                        .color(p.danger),
                                )
                                .clicked()
                            {
                                app.trigger_sign_out();
                            }
                        }
                    });

                    if !app.cache.calendars.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(i18n.pick("显示的 Google 日历：", "Visible Calendars:"))
                                .size(12.0)
                                .strong()
                                .color(p.text_secondary),
                        );
                        let cals = app.cache.calendars.clone();
                        for cal in cals {
                            let mut visible = !app.config.hidden_calendar_ids.contains(&cal.id);
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(
                                    dot.center(),
                                    4.5,
                                    parse_hex_color(&cal.color_hex),
                                );
                                if ui.checkbox(&mut visible, &cal.summary).changed() {
                                    if visible {
                                        app.config.hidden_calendar_ids.remove(&cal.id);
                                    } else {
                                        app.config.hidden_calendar_ids.insert(cal.id.clone());
                                    }
                                    app.save_config();
                                }
                            });
                        }
                    }
                });

                ui.add_space(10.0);

                // ── Section 2: Appearance & Themes ──
                section_card(ui, p, i18n.pick("外观、主题与字体", "Appearance & Themes"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(i18n.pick("界面语言：", "Language:"));
                        if ui
                            .selectable_value(&mut app.config.language, Language::ZhCn, "简体中文")
                            .changed()
                        {
                            app.save_config();
                        }
                        if ui
                            .selectable_value(&mut app.config.language, Language::EnUs, "English")
                            .changed()
                        {
                            app.save_config();
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.label(i18n.pick("主题：", "Theme:"));
                        for preset in ThemePreset::ALL.iter().copied() {
                            if ui
                                .selectable_value(
                                    &mut app.config.theme,
                                    preset,
                                    i18n.theme_label(preset),
                                )
                                .changed()
                            {
                                app.save_config();
                            }
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.label(i18n.pick("强调色：", "Accent:"));
                        for acc in AccentPreset::ALL.iter().copied() {
                            if ui
                                .selectable_value(&mut app.config.accent, acc, format!("{acc:?}"))
                                .changed()
                            {
                                app.save_config();
                            }
                        }
                    });

                    if ui
                        .checkbox(
                            &mut app.config.week_starts_monday,
                            i18n.pick("每周从周一开始", "Week starts on Monday"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }

                    if ui
                        .checkbox(
                            &mut app.config.use_full_system_font,
                            i18n.pick(
                                "加载完整系统字库（默认使用 824KB 精简 Noto Sans SC 极低内存；仅生僻汉字需开启，+24MB 内存）",
                                "Load full OS CJK font (default uses lightweight 824KB Noto Sans SC; +24MB RAM)",
                            ),
                        )
                        .changed()
                    {
                        install_lightweight_fonts(ctx, app.config.use_full_system_font);
                        app.save_config();
                    }
                });

                ui.add_space(10.0);

                // ── Section 3: Desktop Widget ──
                section_card(ui, p, i18n.pick("DeskCal 桌面插件", "Desktop Widget"), |ui| {
                    if ui
                        .checkbox(
                            &mut app.config.widget.enabled,
                            i18n.pick("启用桌面日历与待办插件", "Enable Desktop Widget"),
                        )
                        .changed()
                    {
                        app.widget_style_applied = false;
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.widget.pin_to_desktop,
                            i18n.pick(
                                "贴附在桌面底层（不遮挡窗口，Win+D 显示桌面时保持可见）",
                                "Pin behind windows on desktop (survives Win+D)",
                            ),
                        )
                        .changed()
                    {
                        app.widget_style_applied = false;
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.widget.locked,
                            i18n.pick("锁定插件位置与大小", "Lock position & size"),
                        )
                        .changed()
                    {
                        app.widget_style_applied = false;
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.widget.click_through_when_locked,
                            i18n.pick("锁定时启用鼠标穿透（Windows）", "Click-through when locked"),
                        )
                        .changed()
                    {
                        app.widget_style_applied = false;
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.widget.hide_top_bar,
                            i18n.pick("隐藏插件顶栏（极简纯日历）", "Hide top bar"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.widget.show_tasks,
                            i18n.pick("在插件中显示待办勾选清单", "Show inline tasks checklist"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }

                    ui.horizontal(|ui| {
                        ui.label(i18n.pick("背景不透明度：", "Opacity:"));
                        if ui
                            .add(
                                egui::Slider::new(&mut app.config.widget.opacity, 0.45..=1.0)
                                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(i18n.pick("字体缩放：", "Font Scale:"));
                        if ui
                            .add(
                                egui::Slider::new(&mut app.config.widget.font_scale, 0.85..=1.35)
                                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                    });
                });

                ui.add_space(10.0);

                // ── Section 4: System & Shortcuts ──
                section_card(ui, p, i18n.pick("系统与快捷键", "System & Shortcuts"), |ui| {
                    if ui
                        .checkbox(
                            &mut app.config.start_with_windows,
                            i18n.pick(
                                "Windows 开机自启动（HKCU Run 注册表，免管理员权限）",
                                "Start with Windows (HKCU Run, no admin required)",
                            ),
                        )
                        .changed()
                    {
                        match platform::set_autostart_enabled(app.config.start_with_windows) {
                            Ok(()) => app.save_config(),
                            Err(e) => {
                                app.config.start_with_windows = false;
                                app.set_banner(e);
                            }
                        }
                    }
                    if ui
                        .checkbox(
                            &mut app.config.minimize_to_tray_on_close,
                            i18n.pick(
                                "关闭主窗口时最小化到托盘并释放内存（桌面插件继续运行）",
                                "Minimize to tray on close & trim RAM (keep widget running)",
                            ),
                        )
                        .changed()
                    {
                        app.save_config();
                    }

                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "{}: {}  |  {}: {}  |  {}: Ctrl+N  |  {}: Ctrl+F",
                            i18n.pick("全局快速添加", "Global Quick Add"),
                            app.config.shortcuts.quick_add_global,
                            i18n.pick("显示/隐藏主窗", "Toggle Main"),
                            app.config.shortcuts.toggle_main_global,
                            i18n.pick("快速添加", "Quick Add"),
                            i18n.pick("搜索", "Search"),
                        ))
                        .size(11.5)
                        .color(p.muted),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            i18n.pick("本地数据目录", "Data Directory"),
                            app.store.data_dir().display()
                        ))
                        .size(11.5)
                        .color(p.muted),
                    );
                });
            });
        });

    app.show_settings = open;
}

fn section_card(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(p.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(13.5).strong().color(p.accent));
            ui.add_space(6.0);
            add_contents(ui);
        });
}
