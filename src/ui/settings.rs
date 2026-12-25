use crate::config::{AccentPreset, Language, ThemePreset};
use crate::google::auth::{
    auto_detect_credentials_in_downloads, builtin_google_client_id, parse_google_credentials_json,
    GOOGLE_CALENDAR_API_URL, GOOGLE_CLOUD_CREDENTIALS_URL, GOOGLE_OAUTH_AUDIENCE_URL,
    GOOGLE_TASKS_API_URL,
};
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
        .default_size([620.0, 580.0])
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
                // ── Section 1: 1-Click Google Account & OAuth Browser Flow ──
                section_card(ui, p, i18n.pick("Google 账号与同步", "Google Account & Sync"), |ui| {
                    let has_tokens = platform::has_saved_tokens();
                    let (eff_id, _) = app.effective_google_credentials();
                    let has_builtin = builtin_google_client_id().is_some();
                    let busy = matches!(
                        app.sync_status,
                        SyncStatus::Authenticating | SyncStatus::Syncing
                    );

                    ui.add(
                        egui::Label::new(
                            RichText::new(i18n.pick(
                                "支持纯本地离线使用（无需登录），也可直连 Google API 双向同步（无任何中转服务器，令牌加密存于 Windows 凭据管理器）。",
                                "Works 100% locally without sign-in, or syncs directly with Google APIs (zero backend servers, encrypted in Windows Credential Manager).",
                            ))
                            .size(12.0)
                            .color(p.muted),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);

                    // Primary Action Row: Always-clickable 1-click Google Sign-in + Local Mode!
                    ui.horizontal_wrapped(|ui| {
                        if !has_tokens {
                            if accent_button(
                                ui,
                                Some(Icon::Sync),
                                if busy {
                                    i18n.pick("浏览器授权中...", "Waiting for browser...")
                                } else {
                                    i18n.pick("一键连接 Google 账号（拉起浏览器）", "Connect Google Account (Browser)")
                                },
                                p,
                            )
                            .clicked()
                                && !busy
                            {
                                app.connect_google_one_click();
                            }

                            if surface_button(
                                ui,
                                None,
                                i18n.pick("自动导入下载目录 JSON", "Auto-import Downloads JSON"),
                                !busy,
                                p,
                            )
                            .clicked()
                            {
                                if let Some((id, secret, path)) =
                                    auto_detect_credentials_in_downloads(Some(app.store.data_dir()))
                                {
                                    app.config.google_client_id = id;
                                    app.config.google_client_secret = secret;
                                    app.save_config();
                                    let fname = path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("client_secret.json");
                                    let msg = if i18n.is_zh() {
                                        format!("已导入 {fname}，正在拉起浏览器登录...")
                                    } else {
                                        format!("Imported {fname}, opening browser...")
                                    };
                                    app.set_banner(msg);
                                    app.show_oauth_wizard = false;
                                    app.trigger_sign_in();
                                } else {
                                    app.show_oauth_wizard = true;
                                    let msg = i18n
                                        .pick(
                                            "未在 Downloads 目录找到 client_secret_*.json，可点下方按钮一键打开 Google Cloud 下载或直接粘贴 JSON。",
                                            "No client_secret_*.json found in Downloads. Open Google Cloud below or paste JSON.",
                                        )
                                        .to_string();
                                    app.set_banner(msg);
                                }
                            }

                            if app.cache.is_demo_data
                                && surface_button(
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
                                    RichText::new(i18n.pick("退出并切换本地模式", "Sign Out (Keep Local)"))
                                        .color(p.danger),
                                )
                                .clicked()
                            {
                                app.trigger_sign_out();
                            }
                        }
                    });

                    // Show last sync error persistently inside Settings for easy debugging
                    if let SyncStatus::Error(err) | SyncStatus::Offline(err) = &app.sync_status {
                        ui.add_space(6.0);
                        egui::Frame::NONE
                            .fill(Palette::with_alpha(p.danger, 0.12))
                            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.danger, 0.45)))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{}: {err}",
                                            i18n.pick("最近同步异常", "Last Sync Error")
                                        ))
                                        .size(11.5)
                                        .color(p.danger),
                                    )
                                    .wrap(),
                                );
                            });
                    }

                    // HTTP Proxy configuration (auto-detects Windows System Proxy + optional manual override)
                    ui.add_space(8.0);
                    let detected_proxy = platform::detect_system_proxy();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(i18n.pick("网络代理（留空自动读取系统代理）：", "HTTP Proxy (blank = auto system proxy):"))
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.proxy_url)
                                    .desired_width(220.0)
                                    .hint_text("http://127.0.0.1:7890"),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                    });
                    let proxy_hint = match &detected_proxy {
                        Some(pr) if app.config.proxy_url.trim().is_empty() => {
                            if i18n.is_zh() {
                                format!("✓ 已自动检测到 Windows 系统代理：{pr}")
                            } else {
                                format!("✓ Auto-detected system proxy: {pr}")
                            }
                        }
                        None if app.config.proxy_url.trim().is_empty() => i18n
                            .pick(
                                "当前未检测到系统代理（将直连 Google API；如用 Clash/v2ray 请开启系统代理或在此填入端口）",
                                "No system proxy detected (direct connection).",
                            )
                            .to_string(),
                        _ => format!(
                            "{}: {}",
                            i18n.pick("当前使用手动代理", "Using manual proxy"),
                            app.config.proxy_url.trim()
                        ),
                    };
                    ui.label(RichText::new(proxy_hint).size(11.0).color(p.muted));

                    // Guided Browser OAuth Setup Wizard (shown when no Client ID is set yet or expanded)
                    if !has_tokens && (eff_id.is_empty() || app.show_oauth_wizard) {
                        ui.add_space(8.0);
                        egui::Frame::NONE
                            .fill(p.card_bg)
                            .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.40)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(i18n.pick(
                                        "首次使用快捷向导（Google OAuth 需要一个桌面应用凭据）",
                                        "Quick Setup Wizard (Google OAuth requires a Desktop App credential)",
                                    ))
                                    .size(12.5)
                                    .strong()
                                    .color(p.text),
                                );
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(i18n.pick(
                                            "说明：因本项目为纯开源免中转服务器架构，Google 规定拉起浏览器登录必须携带 OAuth Client ID。点击下方按钮直达控制台下载一次 client_secret_*.json 后，点击「自动导入」即可全自动拉起浏览器登录；正式发行版也可在编译时内置默认 Client ID 实现零配置一键登录。",
                                            "Because DeskDo is open-source with no backend server, Google requires an OAuth Client ID. Download client_secret_*.json once, then click Auto-import to launch browser sign-in automatically.",
                                        ))
                                        .size(11.5)
                                        .color(p.muted),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);

                                ui.horizontal_wrapped(|ui| {
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("① 启用 Calendar API", "1. Enable Calendar API"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        let _ = open::that(GOOGLE_CALENDAR_API_URL);
                                    }
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("② 启用 Tasks API", "2. Enable Tasks API"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        let _ = open::that(GOOGLE_TASKS_API_URL);
                                    }
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("③ 创建并下载桌面凭据", "3. Create Desktop OAuth"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        let _ = open::that(GOOGLE_CLOUD_CREDENTIALS_URL);
                                    }
                                    if surface_button(
                                        ui,
                                        None,
                                        i18n.pick("④ 添加测试用户(避免 403)", "4. Add Test User (Fix 403)"),
                                        true,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        let _ = open::that(GOOGLE_OAUTH_AUDIENCE_URL);
                                    }
                                });
                                ui.add_space(4.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(i18n.pick(
                                            "提示：如遇「错误 403: access_denied」，点 ④ 进入 Google Auth Platform → 目标对象(Audience) → 测试用户(Test users)，把你自己的 Gmail 加进去即可通过授权。",
                                            "Tip: If you see Error 403: access_denied, click 4 → Audience → Test users and add your Gmail address.",
                                        ))
                                        .size(11.0)
                                        .color(p.warning),
                                    )
                                    .wrap(),
                                );

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(i18n.pick(
                                        "或直接粘贴 client_secret_*.json 内容（粘贴后自动解析并拉起浏览器）：",
                                        "Or paste client_secret_*.json content (auto-parses and launches browser):",
                                    ))
                                    .size(11.5)
                                    .color(p.text_secondary),
                                );
                                if ui
                                    .add(
                                        egui::TextEdit::multiline(&mut app.oauth_json_paste)
                                            .desired_rows(2)
                                            .desired_width(f32::INFINITY)
                                            .hint_text(r#"{"installed":{"client_id":"...","client_secret":"..."}}"#),
                                    )
                                    .changed()
                                {
                                    if let Some((id, secret)) =
                                        parse_google_credentials_json(&app.oauth_json_paste)
                                    {
                                        app.config.google_client_id = id;
                                        app.config.google_client_secret = secret;
                                        app.oauth_json_paste.clear();
                                        app.save_config();
                                        app.show_oauth_wizard = false;
                                        app.trigger_sign_in();
                                    }
                                }
                            });
                    } else if has_builtin && app.config.google_client_id.trim().is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(i18n.pick(
                                "已内置官方 OAuth 凭据，直接点击上方按钮即可拉起浏览器登录。",
                                "Built-in OAuth credential ready — click Connect above to sign in.",
                            ))
                            .size(11.5)
                            .color(p.success),
                        );
                    }

                    ui.add_space(6.0);
                    egui::CollapsingHeader::new(
                        RichText::new(i18n.pick(
                            "高级：手动填写 / 覆盖 OAuth Client ID & Secret",
                            "Advanced: Manual OAuth Client ID & Secret",
                        ))
                        .size(12.0)
                        .color(p.muted),
                    )
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Client ID:").size(12.0));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut app.config.google_client_id)
                                        .desired_width(360.0)
                                        .hint_text("xxxx.apps.googleusercontent.com"),
                                )
                                .changed()
                            {
                                app.save_config();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Client Secret:").size(12.0));
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut app.config.google_client_secret)
                                        .password(true)
                                        .desired_width(335.0)
                                        .hint_text(i18n.pick("可选", "Optional")),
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
                                "加载完整系统字库（默认使用 824KB 精简 Noto Sans SC 极低内存；仅生僻字需开启）",
                                "Load full OS CJK font (default uses lightweight 824KB Noto Sans SC)",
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
                            app.widget_style_applied = false;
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

                // ── Section 3b: Four-Quadrant Desktop Widget ──
                ui.add_space(10.0);
                section_card(
                    ui,
                    p,
                    i18n.pick("四象限待办桌面插件（同步 Google Tasks）", "Quadrant Desktop Widget"),
                    |ui| {
                        if ui
                            .checkbox(
                                &mut app.config.quadrant_widget.enabled,
                                i18n.pick("启用四象限待办桌面插件", "Enable Quadrant Desktop Widget"),
                            )
                            .changed()
                        {
                            app.quadrant_widget_style_applied = false;
                            app.save_config();
                        }
                        if ui
                            .checkbox(
                                &mut app.config.quadrant_widget.pin_to_desktop,
                                i18n.pick(
                                    "贴附在桌面底层（Win+D 保持可见，点击输入框可直接打字添加）",
                                    "Pin to desktop layer (survives Win+D)",
                                ),
                            )
                            .changed()
                        {
                            app.quadrant_widget_style_applied = false;
                            app.save_config();
                        }
                        if ui
                            .checkbox(
                                &mut app.config.quadrant_widget.locked,
                                i18n.pick("锁定位置与大小", "Lock position & size"),
                            )
                            .changed()
                        {
                            app.quadrant_widget_style_applied = false;
                            app.save_config();
                        }
                        if ui
                            .checkbox(
                                &mut app.config.quadrant_widget.hide_top_bar,
                                i18n.pick("隐藏顶栏", "Hide top bar"),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                        ui.horizontal(|ui| {
                            ui.label(i18n.pick("背景不透明度：", "Opacity:"));
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut app.config.quadrant_widget.opacity,
                                        0.45..=1.0,
                                    )
                                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                                )
                                .changed()
                            {
                                app.quadrant_widget_style_applied = false;
                                app.save_config();
                            }
                        });
                    },
                );

                ui.add_space(10.0);

                // ── Section 4: System, Reminders & Shortcuts ──
                section_card(ui, p, i18n.pick("系统、提醒与快捷键", "System, Reminders & Shortcuts"), |ui| {
                    if ui
                        .checkbox(
                            &mut app.config.enable_desktop_reminders,
                            i18n.pick(
                                "开启 Windows 原生气泡提醒（日程开始前 10 分钟 & 任务提醒时间）",
                                "Enable native Windows desktop reminders (10m before events & task times)",
                            ),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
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
                                "点击关闭按钮时最小化到托盘而非直接退出（关闭此项则点击任务栏/窗口关闭立即退出）",
                                "Minimize to tray on close instead of quitting",
                            ),
                        )
                        .changed()
                    {
                        app.save_config();
                    }

                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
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
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick(
                            "便携数据目录（默认保存在 exe 同级 deskdo_data 目录，支持命令行 --data-dir 指定）：",
                            "Portable Data Directory (defaults to deskdo_data next to exe; supports --data-dir):",
                        ))
                        .size(12.0)
                        .strong()
                        .color(p.text),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.data_dir_input)
                                .desired_width(340.0)
                                .hint_text(r"D:\DeskDo\data"),
                        );
                        if surface_button(
                            ui,
                            None,
                            i18n.pick("应用并迁移", "Apply & Migrate"),
                            !app.data_dir_input.trim().is_empty(),
                            p,
                        )
                        .clicked()
                        {
                            let target = std::path::PathBuf::from(app.data_dir_input.trim());
                            app.apply_custom_data_dir(target, true);
                        }
                        if surface_button(
                            ui,
                            None,
                            i18n.pick("恢复 exe 目录", "Reset to Exe Dir"),
                            true,
                            p,
                        )
                        .clicked()
                        {
                            if let Some(def_dir) = crate::storage::LocalStore::default_exe_data_dir()
                            {
                                app.apply_custom_data_dir(def_dir, false);
                            }
                        }
                        if ui.button(i18n.pick("打开目录", "Open")).clicked() {
                            let _ = open::that(app.store.data_dir());
                        }
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{}: {}",
                                i18n.pick("当前生效目录", "Active Directory"),
                                app.store.data_dir().display()
                            ))
                            .size(11.0)
                            .color(p.muted),
                        )
                        .wrap(),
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
