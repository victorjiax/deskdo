use crate::config::{AccentPreset, IcsSubscription, Language, ShortcutConfig, ThemePreset};
use crate::google::auth::{
    auto_detect_credentials_in_downloads, builtin_google_client_id, parse_google_credentials_json,
    GOOGLE_CALENDAR_API_URL, GOOGLE_CLOUD_CREDENTIALS_URL, GOOGLE_OAUTH_AUDIENCE_URL,
    GOOGLE_TASKS_API_URL,
};
use crate::model::SyncStatus;
use crate::platform;
use crate::theme::{parse_hex_color, Palette};
use crate::ui::components::{accent_button, sidebar_row, surface_button};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::{install_lightweight_fonts, DeskDoApp, SettingsTab};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

pub fn render_settings_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let mut open = app.show_settings;

    let screen = ctx.screen_rect().size();
    let max_w = (screen.x - 32.0).max(460.0);
    let max_h = (screen.y - 44.0).max(320.0);
    let win_w = 700.0_f32.min(max_w);
    let win_h = 520.0_f32.min(max_h);

    egui::Window::new(i18n.settings())
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_size([win_w, win_h])
        .min_size([460.0_f32.min(max_w), 320.0_f32.min(max_h)])
        .max_size([max_w, max_h])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            let total_h = ui.available_height().clamp(260.0, max_h);
            let rail_w = if ui.available_width() < 560.0 {
                138.0
            } else {
                164.0
            };
            let content_w = (ui.available_width() - rail_w - 1.0).max(280.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // ── Left Navigation Rail ──
                egui::Frame::NONE
                    .fill(p.sidebar_bg)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 16,
                        se: 0,
                    })
                    .inner_margin(Margin::symmetric(10, 14))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_min_size(Vec2::new(rail_w - 20.0, total_h - 28.0));
                            ui.set_max_size(Vec2::new(rail_w - 20.0, total_h - 28.0));

                            ui.spacing_mut().item_spacing.y = 3.0;
                            let tabs = [
                                (
                                    SettingsTab::Account,
                                    Icon::Sync,
                                    i18n.pick("账号与同步", "Account & Sync"),
                                ),
                                (
                                    SettingsTab::Appearance,
                                    Icon::Sun,
                                    i18n.pick("外观与主题", "Appearance"),
                                ),
                                (
                                    SettingsTab::Widgets,
                                    Icon::Matrix,
                                    i18n.pick("桌面插件", "Desktop Widgets"),
                                ),
                                (
                                    SettingsTab::Data,
                                    Icon::Settings,
                                    i18n.pick("数据与启动", "Data & Startup"),
                                ),
                            ];
                            for (tab, icon, label) in tabs {
                                if sidebar_row(
                                    ui,
                                    icon,
                                    label,
                                    0,
                                    app.settings_tab == tab,
                                    p.muted,
                                    p.accent,
                                    p,
                                ) {
                                    app.settings_tab = tab;
                                }
                            }

                            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                                ui.label(
                                    RichText::new(concat!(
                                        "DeskDo v",
                                        env!("CARGO_PKG_VERSION"),
                                        " · Rust"
                                    ))
                                    .size(10.5)
                                    .color(p.muted),
                                );
                            });
                        });
                    });

                // Vertical 1px divider
                let (div, _) = ui.allocate_exact_size(Vec2::new(1.0, total_h), Sense::hover());
                ui.painter().rect_filled(div, CornerRadius::ZERO, p.hairline);

                // ── Right Scrollable Detail Pane ──
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(20, 16))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_min_size(Vec2::new(content_w - 40.0, total_h - 32.0));
                            ui.set_max_size(Vec2::new(content_w - 40.0, total_h - 32.0));
                            egui::ScrollArea::vertical()
                                .id_salt(("settings_tab_scroll", app.settings_tab))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    match app.settings_tab {
                                        SettingsTab::Account => render_account_tab(app, ui, p),
                                        SettingsTab::Appearance => {
                                            render_appearance_tab(app, ctx, ui, p)
                                        }
                                        SettingsTab::Widgets => render_widgets_tab(app, ui, p),
                                        SettingsTab::Data => render_data_tab(app, ui, p),
                                    }
                                });
                        });
                    });
            });
        });

    app.show_settings = open;
}

fn render_account_tab(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    section_card(
        ui,
        p,
        i18n.pick("Google 账号与同步", "Google Account & Sync"),
        |ui| {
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

            ui.horizontal_wrapped(|ui| {
                if !has_tokens {
                    if accent_button(
                        ui,
                        Some(Icon::Sync),
                        if busy {
                            i18n.pick("等待网页授权中...", "Waiting for browser...")
                        } else {
                            i18n.pick("一键连接 Google 账号（网页登录）", "Connect Google Account (Browser)")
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
                            app.save_recovered_google_credentials(id, secret);
                            let fname = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("client_secret.json");
                            let msg = if i18n.is_zh() {
                                format!("已导入 {fname}，正在打开网页登录...")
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
                    if eff_id.is_empty()
                        && surface_button(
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
                            app.save_recovered_google_credentials(id, secret);
                            let fname = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("client_secret.json");
                            let msg = if i18n.is_zh() {
                                format!("已导入 {fname} 并写入凭据管理器，正在刷新同步...")
                            } else {
                                format!("Imported {fname}, refreshing sync...")
                            };
                            app.set_banner(msg);
                            app.show_oauth_wizard = false;
                            app.trigger_sync();
                        } else {
                            app.show_oauth_wizard = true;
                            let msg = i18n
                                .pick(
                                    "未在下载目录/桌面/exe 目录找到 client_secret_*.json，请在下方粘贴 JSON 或手动填入 Client ID。",
                                    "No client_secret_*.json found in Downloads/Desktop/exe folder. Paste JSON or enter Client ID below.",
                                )
                                .to_string();
                            app.set_banner(msg);
                        }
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

            // Guided Browser OAuth Setup Wizard (also shown if signed in but missing Client ID!)
            if eff_id.is_empty() || (!has_tokens && app.show_oauth_wizard) {
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            let wizard_title = if has_tokens {
                                i18n.pick(
                                    "补充 OAuth Client ID（检测到已登录令牌，缺少桌面应用凭据）",
                                    "Restore OAuth Client ID (tokens found, missing Client ID)",
                                )
                            } else {
                                i18n.pick(
                                    "首次使用快捷向导（Google OAuth 需要一个桌面应用凭据）",
                                    "Quick Setup Wizard (Google OAuth requires a Desktop App credential)",
                                )
                            };
                            ui.label(
                                RichText::new(wizard_title)
                                    .size(12.5)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(i18n.pick(
                                        "下载一次 client_secret_*.json 后点击「自动导入」，或在下方直接粘贴 JSON 内容，今后将加密随令牌保存不再丢失。",
                                        "Download client_secret_*.json once, click Auto-import, or paste JSON below — it will be saved securely alongside your tokens.",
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
                                    i18n.pick("1. 启用 Calendar API", "1. Enable Calendar API"),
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
                                    i18n.pick("2. 启用 Tasks API", "2. Enable Tasks API"),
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
                                    i18n.pick("3. 创建并下载桌面凭据", "3. Create Desktop OAuth"),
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
                                    i18n.pick("4. 添加测试用户(避免 403)", "4. Add Test User (Fix 403)"),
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
                                        "提示：如遇「错误 403: access_denied」，点第 4 步进入 Google Auth Platform → 目标对象(Audience) → 测试用户(Test users)，添加你的 Gmail 即可通过授权。",
                                        "Tip: If you see Error 403: access_denied, click 4 -> Audience -> Test users and add your Gmail address.",
                                    ))
                                    .size(11.0)
                                    .color(p.warning),
                                )
                                .wrap(),
                            );

                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(i18n.pick(
                                    "或直接粘贴 client_secret_*.json 内容（粘贴后自动保存并同步）：",
                                    "Or paste client_secret_*.json content (auto-saves and syncs):",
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
                                    app.save_recovered_google_credentials(id, secret);
                                    app.oauth_json_paste.clear();
                                    app.show_oauth_wizard = false;
                                    if has_tokens {
                                        app.trigger_sync();
                                    } else {
                                        app.trigger_sign_in();
                                    }
                                }
                            }
                        });
                    });
            } else if has_builtin && app.config.google_client_id.trim().is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(i18n.pick(
                        "已内置官方 OAuth 凭据，直接点击上方按钮即可打开网页登录。",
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
                                .desired_width(300.0)
                                .hint_text("xxxx.apps.googleusercontent.com"),
                        )
                        .changed()
                    {
                        let id = app.config.google_client_id.clone();
                        let sec = app.config.google_client_secret.clone();
                        app.save_recovered_google_credentials(id, sec);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Client Secret:").size(12.0));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut app.config.google_client_secret)
                                .password(true)
                                .desired_width(275.0)
                                .hint_text(i18n.pick("可选", "Optional")),
                        )
                        .changed()
                    {
                        let id = app.config.google_client_id.clone();
                        let sec = app.config.google_client_secret.clone();
                        app.save_recovered_google_credentials(id, sec);
                    }
                });
                if ui
                    .checkbox(
                        &mut app.config.calendar_read_only,
                        i18n.pick(
                            "仅请求只读日历权限 (calendar.events.readonly)",
                            "Read-only Calendar scope (calendar.events.readonly)",
                        ),
                    )
                    .changed()
                {
                    app.save_config();
                }
            });
        },
    );

    ui.add_space(10.0);

    // ── Network Proxy & Auto-Sync Interval ──
    section_card(
        ui,
        p,
        i18n.pick("网络代理与自动同步频率", "Network Proxy & Sync Interval"),
        |ui| {
            let detected_proxy = platform::detect_system_proxy();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(i18n.pick("HTTP 代理（留空自动读取系统代理）：", "HTTP Proxy (blank = auto system):"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut app.config.proxy_url)
                            .desired_width(210.0)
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
                        "当前未检测到系统代理（直连 Google API；如用 Clash/v2ray 请开启系统代理或在此填入端口）",
                        "No system proxy detected (direct connection).",
                    )
                    .to_string(),
                _ => format!(
                    "{}: {}",
                    i18n.pick("当前使用手动代理", "Using manual proxy"),
                    app.config.proxy_url.trim()
                ),
            };
            ui.add(egui::Label::new(RichText::new(proxy_hint).size(11.0).color(p.muted)).wrap());

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("后台同步间隔：", "Auto-sync interval:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                let mut mins = (app.config.auto_sync_interval_secs / 60).clamp(1, 30);
                if ui
                    .add(
                        egui::Slider::new(&mut mins, 1..=30).custom_formatter(|v, _| {
                            if i18n.is_zh() {
                                format!("{:.0} 分钟", v)
                            } else {
                                format!("{:.0} min", v)
                            }
                        }),
                    )
                    .changed()
                {
                    app.config.auto_sync_interval_secs = mins * 60;
                    app.save_config();
                }
            });
        },
    );

    if !app.cache.calendars.is_empty() {
        ui.add_space(10.0);
        section_card(
            ui,
            p,
            i18n.pick("显示的 Google 日历", "Visible Calendars"),
            |ui| {
                let cals = app.cache.calendars.clone();
                for cal in cals {
                    let mut visible = !app.config.hidden_calendar_ids.contains(&cal.id);
                    ui.horizontal(|ui| {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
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
            },
        );
    }

    ui.add_space(10.0);
    section_card(
        ui,
        p,
        i18n.pick(
            "Outlook / Google 日历融合（.ics 订阅，支持重复会议与会议链接）",
            "Outlook / Google Calendar Fusion (.ics Feeds with RRULE & Meeting Links)",
        ),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.pick(
                        "零门槛融合 Outlook.com、Microsoft 365、Google 日历或本地 .ics 文件：自动展开 RRULE 重复会议、自动转换 webcal:// 链接，点击日程即可一键加入 Teams / Zoom / Meet 会议。",
                        "Fuse Outlook.com, Microsoft 365, Google Calendar, or local .ics feeds: expands RRULE recurring meetings, normalizes webcal://, and opens Teams / Zoom / Meet links in one click.",
                    ))
                    .size(11.5)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            // 1-Click Browser Launchers to Outlook & Google ICS publishing pages
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                if surface_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("打开 Outlook.com 日历发布页", "Outlook.com ICS"),
                    true,
                    p,
                )
                .clicked()
                {
                    let _ = open::that(
                        "https://outlook.live.com/calendar/0/options/calendar/SharedCalendars",
                    );
                }
                if surface_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("打开 Microsoft 365 工作日历", "Microsoft 365 ICS"),
                    true,
                    p,
                )
                .clicked()
                {
                    let _ = open::that(
                        "https://outlook.office.com/calendar/options/calendar/SharedCalendars",
                    );
                }
                if surface_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("打开 Google 日历 ICS 设置", "Google ICS"),
                    true,
                    p,
                )
                .clicked()
                {
                    let _ = open::that("https://calendar.google.com/calendar/u/0/r/settings");
                }
            });
            ui.label(
                RichText::new(i18n.pick(
                    "3步上手：① 点上方按钮打开日历设置 → ② 在「发布日历」选择日历并复制 ICS 链接 → ③ 粘贴到下方点击添加即可融合显示",
                    "3 steps: ① Open calendar settings above → ② Publish calendar & copy the ICS link → ③ Paste below and click Add Feed",
                ))
                .size(10.5)
                .color(p.muted),
            );
            ui.add_space(6.0);

            // Existing subscriptions list
            let mut remove_idx: Option<usize> = None;
            let mut changed_any = false;
            for (idx, sub) in app.config.ics_subscriptions.iter_mut().enumerate() {
                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(
                                dot.center(),
                                4.5,
                                parse_hex_color(&sub.color_hex),
                            );
                            if ui.checkbox(&mut sub.enabled, "").changed() {
                                changed_any = true;
                            }
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(RichText::new(&sub.name).size(12.5).strong().color(p.text));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&sub.url).size(10.5).color(p.muted),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button(
                                            RichText::new(i18n.pick("删除", "Remove"))
                                                .color(p.danger),
                                        )
                                        .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                },
                            );
                        });
                    });
            }
            if let Some(idx) = remove_idx {
                app.config.ics_subscriptions.remove(idx);
                changed_any = true;
            }
            if changed_any {
                app.save_config();
                app.trigger_ics_sync();
            }

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.ics_name_input)
                        .desired_width(120.0)
                        .hint_text(i18n.pick("名称（如：Outlook 工作）", "Name (e.g. Outlook)")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut app.ics_url_input)
                        .desired_width(240.0)
                        .hint_text(i18n.pick(
                            "https://... / webcal://... 或本地路径",
                            "https://... / webcal://... or local .ics",
                        )),
                );
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(i18n.pick("颜色：", "Color:")).size(11.5).color(p.muted));
                for hex in ["#0078D4", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6"] {
                    let col = parse_hex_color(hex);
                    let active = app.ics_color_input.eq_ignore_ascii_case(hex);
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    if active {
                        ui.painter().circle_stroke(r.center(), 8.5, Stroke::new(1.5_f32, p.text));
                    }
                    ui.painter().circle_filled(r.center(), 6.0, col);
                    if resp.clicked() {
                        app.ics_color_input = hex.to_string();
                    }
                }
                ui.add_space(6.0);
                let can_add = !app.ics_url_input.trim().is_empty();
                if accent_button(ui, Some(Icon::Plus), i18n.pick("添加订阅", "Add Feed"), p)
                    .clicked()
                    && can_add
                {
                    let url = app.ics_url_input.trim().to_string();
                    let name = if app.ics_name_input.trim().is_empty() {
                        if url.to_ascii_lowercase().contains("outlook") {
                            "Outlook".to_string()
                        } else {
                            i18n.pick("自定义 .ics 日历", "Custom .ics Feed").to_string()
                        }
                    } else {
                        app.ics_name_input.trim().to_string()
                    };
                    let color = if app.ics_color_input.trim().is_empty() {
                        "#0078D4".to_string()
                    } else {
                        app.ics_color_input.trim().to_string()
                    };
                    app.config.ics_subscriptions.push(IcsSubscription {
                        id: format!("ics-{}", uuid::Uuid::new_v4()),
                        name,
                        url,
                        color_hex: color,
                        enabled: true,
                    });
                    app.ics_name_input.clear();
                    app.ics_url_input.clear();
                    app.save_config();
                    app.trigger_ics_sync();
                }
                if surface_button(
                    ui,
                    Some(Icon::Sync),
                    i18n.pick("立即刷新 .ics", "Refresh .ics"),
                    !app.config.ics_subscriptions.is_empty(),
                    p,
                )
                .clicked()
                {
                    app.trigger_ics_sync();
                }
            });
            if !app.cache.ics_events.is_empty() {
                ui.label(
                    RichText::new(if i18n.is_zh() {
                        format!("✓ 已融合 {} 条 Outlook / .ics 订阅日程", app.cache.ics_events.len())
                    } else {
                        format!("✓ Fused {} Outlook / .ics calendar events", app.cache.ics_events.len())
                    })
                    .size(11.0)
                    .color(p.success),
                );
            }
        },
    );

    ui.add_space(10.0);

    // ── Microsoft To Do (Outlook 待办) Bidirectional OAuth PKCE Sync Card ──
    section_card(
        ui,
        p,
        i18n.pick(
            "Microsoft To Do (Outlook 待办) 双向同步",
            "Microsoft To Do (Outlook Tasks) Two-Way Sync",
        ),
        |ui| {
            let ms_connected = platform::has_ms_saved_tokens();
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.pick(
                        "通过 Microsoft Graph PKCE OAuth 双向读写 Outlook / Microsoft To Do 清单与待办，与 Google Tasks 无缝共存（无需客户端密钥，凭据加密存于系统凭据管理器）。",
                        "Two-way sync for Outlook / Microsoft To Do lists & tasks via Microsoft Graph PKCE OAuth, coexisting cleanly with Google Tasks.",
                    ))
                    .size(11.5)
                    .color(p.muted),
                )
                .wrap(),
            );

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("Azure 应用 ID (Client ID)：", "Azure Client ID:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut app.config.microsoft_client_id)
                            .desired_width(240.0)
                            .hint_text("xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"),
                    )
                    .changed()
                {
                    app.save_config();
                }
            });

            if ms_connected {
                let acct = app
                    .cache
                    .ms_account_email
                    .as_deref()
                    .unwrap_or_else(|| i18n.pick("已连接 Microsoft 账号", "Microsoft Account Connected"));
                ui.label(
                    RichText::new(format!("✓ {acct}"))
                        .size(12.0)
                        .strong()
                        .color(p.success),
                );
            }

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                if ms_connected {
                    if accent_button(
                        ui,
                        Some(Icon::Sync),
                        i18n.pick("立即同步 Microsoft To Do", "Sync MS To Do"),
                        p,
                    )
                    .clicked()
                    {
                        app.trigger_ms_sync();
                    }
                    if surface_button(
                        ui,
                        None,
                        i18n.pick("断开 Microsoft 账号", "Disconnect"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        app.trigger_ms_sign_out();
                    }
                } else if accent_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("连接 Microsoft To Do", "Connect Microsoft To Do"),
                    p,
                )
                .clicked()
                {
                    app.trigger_ms_sign_in();
                }

                if surface_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("打开 Azure 应用注册", "Open Azure Portal"),
                    true,
                    p,
                )
                .clicked()
                {
                    let _ = open::that(
                        "https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade",
                    );
                }
            });

            ui.label(
                RichText::new(i18n.pick(
                    "配置指引：Azure 新建注册 → 账户类型选「任何组织目录和个人 Microsoft 账户」→ 重定向 URI 选「移动和桌面应用」填 http://localhost → 复制「应用程序(客户端) ID」填入上方。",
                    "Setup: Azure App Registration → Any org + personal MS accounts → Mobile & desktop redirect URI: http://localhost → paste Application (client) ID above.",
                ))
                .size(10.5)
                .color(p.muted),
            );
        },
    );
}

fn accent_display_name(acc: AccentPreset, is_zh: bool) -> &'static str {
    match (acc, is_zh) {
        (AccentPreset::Emerald, true) => "碧翠绿",
        (AccentPreset::Ocean, true) => "海蓝",
        (AccentPreset::Amber, true) => "暖橙金",
        (AccentPreset::Coral, true) => "珊瑚粉",
        (AccentPreset::Violet, true) => "紫罗兰",
        (AccentPreset::Slate, true) => "岩灰",
        (AccentPreset::Wallpaper, true) => "壁纸跟随 (0KB)",
        (AccentPreset::Emerald, false) => "Emerald",
        (AccentPreset::Ocean, false) => "Ocean",
        (AccentPreset::Amber, false) => "Amber",
        (AccentPreset::Coral, false) => "Coral",
        (AccentPreset::Violet, false) => "Violet",
        (AccentPreset::Slate, false) => "Slate",
        (AccentPreset::Wallpaper, false) => "Wallpaper",
    }
}

fn format_opacity_pct(v: f64, is_zh: bool) -> String {
    if v >= 0.995 {
        if is_zh {
            "100% (不透明)".to_string()
        } else {
            "100% (Opaque)".to_string()
        }
    } else {
        format!("{:.0}%", v * 100.0)
    }
}

fn render_appearance_tab(
    app: &mut DeskDoApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    p: Palette,
) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();
    section_card(
        ui,
        p,
        i18n.pick("视觉主题与强调色", "Theme & Accent Color"),
        |ui| {
            ui.label(
                RichText::new(i18n.pick("界面主题", "Theme Preset"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(4.0);

            // 1. Full-width "Follow System" card (zero awkward 7th orphan card!)
            {
                let active = app.config.theme == ThemePreset::System;
                let sys_is_dark = platform::detect_system_dark_mode();
                let light_p = Palette::from_config(ThemePreset::Light, app.config.accent);
                let dark_p = Palette::from_config(ThemePreset::Dark, app.config.accent);
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 44.0),
                    Sense::click(),
                );
                let bg = if active {
                    p.accent_soft
                } else if resp.hovered() {
                    p.card_hover
                } else {
                    p.bg
                };
                let border = if active { p.accent } else { p.border };
                ui.painter().rect(
                    rect,
                    CornerRadius::same(10),
                    bg,
                    Stroke::new(if active { 1.6_f32 } else { 1.0_f32 }, border),
                    StrokeKind::Inside,
                );

                // Clean split Light/Dark mini-window thumbnail on left
                let thumb = Rect::from_min_size(
                    Pos2::new(rect.left() + 10.0, rect.center().y - 12.0),
                    Vec2::new(34.0, 24.0),
                );
                let left_half = Rect::from_min_max(
                    thumb.left_top(),
                    Pos2::new(thumb.center().x, thumb.bottom()),
                );
                let right_half = Rect::from_min_max(
                    Pos2::new(thumb.center().x, thumb.top()),
                    thumb.right_bottom(),
                );
                ui.painter().rect_filled(
                    left_half,
                    CornerRadius {
                        nw: 5,
                        ne: 0,
                        sw: 5,
                        se: 0,
                    },
                    light_p.bg,
                );
                ui.painter().rect_filled(
                    right_half,
                    CornerRadius {
                        nw: 0,
                        ne: 5,
                        sw: 0,
                        se: 5,
                    },
                    dark_p.bg,
                );
                ui.painter().rect_stroke(
                    thumb,
                    CornerRadius::same(5),
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );

                let sys_state = if sys_is_dark {
                    i18n.pick("当前系统：深色", "System: Dark")
                } else {
                    i18n.pick("当前系统：浅色", "System: Light")
                };
                ui.painter().text(
                    Pos2::new(thumb.right() + 10.0, rect.center().y - 6.0),
                    egui::Align2::LEFT_CENTER,
                    i18n.theme_label(ThemePreset::System),
                    egui::FontId::proportional(12.5),
                    p.text,
                );
                ui.painter().text(
                    Pos2::new(thumb.right() + 10.0, rect.center().y + 8.5),
                    egui::Align2::LEFT_CENTER,
                    sys_state,
                    egui::FontId::proportional(10.5),
                    p.muted,
                );

                if active {
                    let badge = Rect::from_center_size(
                        Pos2::new(rect.right() - 18.0, rect.center().y),
                        Vec2::splat(18.0),
                    );
                    ui.painter().circle_filled(badge.center(), 9.0, p.accent);
                    paint_icon(ui.painter(), badge.shrink(3.0), Icon::Check, Color32::WHITE);
                }

                if resp.clicked() {
                    app.config.theme = ThemePreset::System;
                    app.save_config();
                }
            }

            ui.add_space(6.0);

            // 2. Balanced 3x2 Explicit Theme Swatch Grid (realistic mini UI preview + active-only checkmark)
            let explicit_themes = [
                ThemePreset::Dark,
                ThemePreset::Light,
                ThemePreset::Midnight,
                ThemePreset::Forest,
                ThemePreset::Rose,
                ThemePreset::Paper,
            ];
            for row in explicit_themes.chunks(3) {
                ui.columns(3, |cols| {
                    for (ci, &preset) in row.iter().enumerate() {
                        let preview = Palette::from_config(preset, app.config.accent);
                        let active = app.config.theme == preset;
                        let card_ui = &mut cols[ci];
                        let (rect, resp) = card_ui.allocate_exact_size(
                            Vec2::new(card_ui.available_width(), 64.0),
                            Sense::click(),
                        );
                        let border_col = if active {
                            p.accent
                        } else if resp.hovered() {
                            p.text_secondary
                        } else {
                            p.border
                        };

                        // Card outer surface using the theme's true background
                        card_ui.painter().rect(
                            rect,
                            CornerRadius::same(10),
                            preview.bg,
                            Stroke::new(if active { 2.0_f32 } else { 1.0_f32 }, border_col),
                            StrokeKind::Inside,
                        );

                        // Mini sidebar strip with crisp divider
                        let sb = Rect::from_min_size(
                            rect.left_top() + Vec2::new(2.0, 2.0),
                            Vec2::new(26.0, rect.height() - 4.0),
                        );
                        card_ui.painter().rect_filled(
                            sb,
                            CornerRadius {
                                nw: 8,
                                ne: 0,
                                sw: 8,
                                se: 0,
                            },
                            preview.sidebar_bg,
                        );
                        card_ui.painter().line_segment(
                            [sb.right_top(), sb.right_bottom()],
                            Stroke::new(1.0_f32, preview.border),
                        );
                        // Tiny decorative nav lines inside mini sidebar
                        card_ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sb.left() + 5.0, sb.top() + 10.0),
                                Vec2::new(16.0, 4.0),
                            ),
                            CornerRadius::same(2),
                            preview.accent,
                        );
                        card_ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sb.left() + 5.0, sb.top() + 18.0),
                                Vec2::new(13.0, 3.0),
                            ),
                            CornerRadius::same(1),
                            Palette::with_alpha(preview.muted, 0.55),
                        );
                        card_ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(sb.left() + 5.0, sb.top() + 25.0),
                                Vec2::new(11.0, 3.0),
                            ),
                            CornerRadius::same(1),
                            Palette::with_alpha(preview.muted, 0.40),
                        );

                        // Mini card surface inside right area
                        let mini_card = Rect::from_min_max(
                            Pos2::new(sb.right() + 7.0, rect.top() + 8.0),
                            Pos2::new(rect.right() - 8.0, rect.top() + 31.0),
                        );
                        card_ui.painter().rect(
                            mini_card,
                            CornerRadius::same(5),
                            preview.card_bg,
                            Stroke::new(1.0_f32, preview.border),
                            StrokeKind::Inside,
                        );
                        // Mini card accent bar
                        card_ui.painter().rect_filled(
                            Rect::from_min_size(
                                Pos2::new(mini_card.left() + 6.0, mini_card.center().y - 2.0),
                                Vec2::new(26.0, 4.0),
                            ),
                            CornerRadius::same(2),
                            preview.accent,
                        );

                        // Theme name clearly positioned below mini card
                        card_ui.painter().text(
                            Pos2::new(sb.right() + 8.0, rect.bottom() - 14.0),
                            egui::Align2::LEFT_CENTER,
                            i18n.theme_label(preset),
                            egui::FontId::proportional(11.5),
                            preview.text,
                        );

                        // Active checkmark badge ONLY on the currently selected theme!
                        if active {
                            let badge = Rect::from_center_size(
                                Pos2::new(rect.right() - 13.0, rect.top() + 13.0),
                                Vec2::splat(16.0),
                            );
                            card_ui.painter().circle_filled(badge.center(), 8.0, preview.accent);
                            paint_icon(
                                card_ui.painter(),
                                badge.shrink(3.0),
                                Icon::Check,
                                Color32::WHITE,
                            );
                        }

                        if resp.clicked() {
                            app.config.theme = preset;
                            app.save_config();
                        }
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(4.0);
            ui.label(
                RichText::new(i18n.pick("强调色", "Accent Color"))
                    .size(12.0)
                    .color(p.muted),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                for acc in AccentPreset::ALL.iter().copied() {
                    let preview = Palette::from_config(app.config.theme, acc);
                    let active = app.config.accent == acc;
                    let lbl = accent_display_name(acc, is_zh);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(72.0, 28.0), Sense::click());
                    let bg = if active {
                        Palette::with_alpha(preview.accent, 0.16)
                    } else if resp.hovered() {
                        p.card_hover
                    } else {
                        p.bg
                    };
                    let stroke = if active { preview.accent } else { p.border };
                    ui.painter().rect(
                        rect,
                        CornerRadius::same(14),
                        bg,
                        Stroke::new(if active { 1.5_f32 } else { 1.0_f32 }, stroke),
                        StrokeKind::Inside,
                    );
                    let dot_center = Pos2::new(rect.left() + 14.0, rect.center().y);
                    ui.painter().circle_filled(dot_center, 7.0, preview.accent);
                    if active {
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(dot_center, Vec2::splat(9.0)),
                            Icon::Check,
                            Color32::WHITE,
                        );
                    }
                    ui.painter().text(
                        Pos2::new(rect.left() + 26.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        lbl,
                        egui::FontId::proportional(11.5),
                        if active { p.text } else { p.text_secondary },
                    );
                    if resp.clicked() {
                        app.config.accent = acc;
                        app.save_config();
                    }
                }
            });
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("窗口不透明度与清晰度（半透明 ↔ 不透明）", "Window Opacity & Sharpness"),
        |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 120.0).clamp(180.0, 340.0);
            // Main window opacity (50% translucent -> 100% opaque; safe floor prevents invisibility)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("主窗口不透明度：", "Main Window Opacity:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (lbl, val) in [("100%", 1.0_f32), ("85%", 0.85_f32), ("65%", 0.65_f32)] {
                        if ui.small_button(lbl).clicked() {
                            app.config.main_window_opacity = val;
                            app.applied_main_opacity = None;
                            app.save_config();
                        }
                    }
                });
            });
            if ui
                .add(
                    egui::Slider::new(
                        &mut app.config.main_window_opacity,
                        crate::config::MAIN_WINDOW_OPACITY_MIN..=1.0,
                    )
                    .custom_formatter(|v, _| format_opacity_pct(v, is_zh)),
                )
                .changed()
            {
                app.applied_main_opacity = None;
                app.save_config();
            }

            ui.add_space(2.0);
            // Calendar Desktop Widget opacity (30% translucent -> 100% opaque)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("日历桌面插件：", "Calendar Widget:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (lbl, val) in [("100%", 1.0_f32), ("75%", 0.75_f32), ("45%", 0.45_f32)] {
                        if ui.small_button(lbl).clicked() {
                            app.config.widget.opacity = val;
                            app.widget_style_applied = false;
                            app.save_config();
                        }
                    }
                });
            });
            if ui
                .add(
                    egui::Slider::new(
                        &mut app.config.widget.opacity,
                        crate::config::WIDGET_OPACITY_MIN..=1.0,
                    )
                    .custom_formatter(|v, _| format_opacity_pct(v, is_zh)),
                )
                .changed()
            {
                app.widget_style_applied = false;
                app.save_config();
            }

            ui.add_space(2.0);
            // Quadrant Desktop Widget opacity (30% translucent -> 100% opaque)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("四象限桌面插件：", "Quadrant Widget:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (lbl, val) in [("100%", 1.0_f32), ("75%", 0.75_f32), ("45%", 0.45_f32)] {
                        if ui.small_button(lbl).clicked() {
                            app.config.quadrant_widget.opacity = val;
                            app.quadrant_widget_style_applied = false;
                            app.save_config();
                        }
                    }
                });
            });
            if ui
                .add(
                    egui::Slider::new(
                        &mut app.config.quadrant_widget.opacity,
                        crate::config::WIDGET_OPACITY_MIN..=1.0,
                    )
                    .custom_formatter(|v, _| format_opacity_pct(v, is_zh)),
                )
                .changed()
            {
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("界面清晰度缩放：", "UI Scale / Zoom:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("100%").clicked() {
                        app.config.ui_zoom = 1.0;
                        app.applied_ui_zoom = None;
                        app.save_config();
                    }
                });
            });
            if ui
                .add(
                    egui::Slider::new(&mut app.config.ui_zoom, 0.85..=1.30)
                        .step_by(0.05)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                )
                .changed()
            {
                app.applied_ui_zoom = None;
                app.save_config();
            }
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.pick(
                        "已启用 Windows Per-Monitor V2 高清 DPI 与像素对齐；不透明度设有安全下限（主窗 50% / 桌面插件 30%），确保文字始终清晰可见、不会隐身。",
                        "Per-Monitor V2 HiDPI & pixel-snapped text active; safe opacity floors (50% main / 30% widgets) guarantee text stays crisp and never disappears.",
                    ))
                    .size(11.0)
                    .color(p.muted),
                )
                .wrap(),
            );
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("语言、日历与字体", "Language, Calendar & Font"),
        |ui| {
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
                        "优先使用 Windows 原生清晰字体（Segoe UI + 微软雅黑 TrueType，推荐开启；关闭则使用轻量 824KB 内置字体）",
                        "Use crisp native OS TrueType fonts (Segoe UI + Microsoft YaHei, recommended)",
                    ),
                )
                .changed()
            {
                install_lightweight_fonts(ctx, app.config.use_full_system_font);
                app.save_config();
            }
        },
    );

    ui.add_space(10.0);

    // ── Weather Display Card (Open-Meteo Zero-API-Key, Auto-Location OR City Search) ──
    section_card(
        ui,
        p,
        i18n.pick("实时天气显示（免费免 Key · 内存 < 0.1 MB）", "Live Weather (Open-Meteo, Free)"),
        |ui| {
            if ui
                .checkbox(
                    &mut app.config.weather.enabled,
                    i18n.pick("启用实时天气显示（每 45 分钟后台静默刷新）", "Enable live weather"),
                )
                .changed()
            {
                app.save_config();
                if app.config.weather.enabled {
                    app.trigger_weather_refresh();
                }
            }

            if app.config.weather.enabled {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_value(
                            &mut app.config.weather.auto_location,
                            true,
                            i18n.pick("自动获取当前地点 (IP)", "Auto-Detect Location"),
                        )
                        .changed()
                    {
                        app.save_config();
                        app.trigger_weather_refresh();
                    }
                    if ui
                        .selectable_value(
                            &mut app.config.weather.auto_location,
                            false,
                            i18n.pick("手动选择城市", "Manual City"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    ui.add_space(8.0);
                    if ui
                        .selectable_value(&mut app.config.weather.use_fahrenheit, false, "°C")
                        .changed()
                        || ui
                            .selectable_value(&mut app.config.weather.use_fahrenheit, true, "°F")
                            .changed()
                    {
                        app.save_config();
                    }
                });

                // City search box (always accessible — selecting a city switches to Manual City)
                ui.horizontal(|ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut app.weather_city_query)
                            .desired_width(210.0)
                            .hint_text(i18n.pick(
                                "输入城市名（如：北京、上海、Tokyo）...",
                                "Search city (e.g. Beijing, Tokyo, Seattle)...",
                            )),
                    );
                    let enter = (r.lost_focus() || r.has_focus())
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (enter
                        || surface_button(
                            ui,
                            Some(Icon::Search),
                            if app.weather_searching {
                                i18n.pick("搜索中...", "Searching...")
                            } else {
                                i18n.pick("搜索城市", "Search")
                            },
                            !app.weather_searching,
                            p,
                        )
                        .clicked())
                        && !app.weather_city_query.trim().is_empty()
                    {
                        app.trigger_weather_city_search();
                    }
                    if surface_button(
                        ui,
                        Some(Icon::Sync),
                        i18n.pick("刷新天气", "Refresh"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        app.trigger_weather_refresh();
                    }
                });

                if !app.weather_city_results.is_empty() {
                    let results = app.weather_city_results.clone();
                    let mut chosen: Option<crate::weather::CitySearchResult> = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        for city in results {
                            let btn = egui::Button::new(
                                RichText::new(city.display_label()).size(11.5).color(p.text),
                            )
                            .fill(p.bg)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(10));
                            if ui.add(btn).clicked() {
                                chosen = Some(city);
                            }
                        }
                    });
                    if let Some(city) = chosen {
                        app.config.weather.auto_location = false;
                        app.config.weather.city_name = city.name.clone();
                        app.config.weather.latitude = Some(city.latitude);
                        app.config.weather.longitude = Some(city.longitude);
                        app.weather_city_query = city.display_label();
                        app.weather_city_results.clear();
                        app.save_config();
                        app.trigger_weather_refresh();
                    }
                }

                if let Some(w) = &app.cache.weather {
                    ui.label(
                        RichText::new(format!(
                            "✓ {} · {} {}",
                            w.city_name,
                            w.format_temp(app.config.weather.use_fahrenheit),
                            w.condition_label(i18n.is_zh())
                        ))
                        .size(11.5)
                        .color(p.success),
                    );
                }

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .checkbox(
                            &mut app.config.weather.show_in_main_window,
                            i18n.pick("主窗口顶栏", "Main Window"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.weather.show_in_flyout,
                            i18n.pick("任务栏日历面板", "Taskbar Calendar"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.weather.show_in_desktop_widget,
                            i18n.pick("桌面日历插件", "Desktop Widget"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                });
            }
        },
    );
}

fn render_widgets_tab(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();

    // ── Taskbar Calendar Flyout (Replace / Enhance Windows Taskbar Clock Calendar) ──
    section_card(
        ui,
        p,
        i18n.pick(
            "任务栏日历面板（替换 Windows 原版日历 · 含当日任务、番茄专注与天气）",
            "Taskbar Calendar Flyout (Windows Clock Calendar Replacement)",
        ),
        |ui| {
            if ui
                .checkbox(
                    &mut app.config.taskbar_calendar.enabled,
                    i18n.pick(
                        "启用 DeskDo 任务栏日历面板（锚定屏幕右下角，集成月历 + 当日清单 + 番茄钟 + 天气）",
                        "Enable DeskDo Taskbar Calendar Flyout (Calendar + Tasks + Pomodoro + Weather)",
                    ),
                )
                .changed()
            {
                app.save_config();
            }

            if app.config.taskbar_calendar.enabled {
                if ui
                    .checkbox(
                        &mut app.config.taskbar_calendar.intercept_windows_clock,
                        i18n.pick(
                            "替换 Windows 任务栏右下角时钟点击（纯 Win32 轻量接管；按住 Shift+点击可临时打开系统原版通知中心）",
                            "Replace Windows taskbar clock click (Hold Shift+Click to open native Notification Center)",
                        ),
                    )
                    .changed()
                {
                    app.save_config();
                }

                if ui
                    .checkbox(
                        &mut app.config.taskbar_calendar.tray_click_opens_flyout,
                        i18n.pick(
                            "单击 DeskDo 托盘图标直接弹出日历面板（双击打开主窗口）",
                            "Single-click DeskDo tray icon opens Calendar Flyout (double-click opens main window)",
                        ),
                    )
                    .changed()
                {
                    app.save_config();
                }

                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(i18n.pick("全局弹出快捷键：", "Global Toggle Hotkey:"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.taskbar_calendar.toggle_hotkey)
                            .desired_width(110.0),
                    );
                    if surface_button(
                        ui,
                        Some(Icon::Check),
                        i18n.pick("保存快捷键", "Apply"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        app.save_config();
                        platform::update_global_hotkeys(
                            &app.config.shortcuts.quick_add_global,
                            &app.config.shortcuts.toggle_main_global,
                            &app.config.taskbar_calendar.toggle_hotkey,
                        );
                    }
                    if accent_button(
                        ui,
                        Some(Icon::CalendarDay),
                        i18n.pick("立即预览日历面板", "Preview Flyout"),
                        p,
                    )
                    .clicked()
                    {
                        crate::ui::taskbar_flyout::toggle_flyout(app);
                    }
                });
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick(
            "任务栏滚动胶囊条（可选 · 天气 / 待办 / 专注）",
            "Taskbar Rolling Capsule Pill (Optional)",
        ),
        |ui| {
            ui.label(
                RichText::new(i18n.pick(
                    "贴靠在 Windows 任务栏上的小巧圆角胶囊，自动轮播天气、下一条待办/日程或专注倒计时，点击直接呼出日历面板；关闭时 0 额外内存。",
                    "A sleek pill on the Windows taskbar cycling Weather, next Task/Event, or active Focus countdown. 0 extra RAM when disabled.",
                ))
                .size(11.5)
                .color(p.muted),
            );
            ui.add_space(6.0);
            if ui
                .checkbox(
                    &mut app.config.taskbar_capsule.enabled,
                    i18n.pick(
                        "开启任务栏滚动胶囊条（可鼠标拖动调整在任务栏的位置）",
                        "Enable Taskbar Rolling Capsule (draggable along taskbar)",
                    ),
                )
                .changed()
            {
                app.capsule_style_applied = false;
                app.save_config();
            }
            if app.config.taskbar_capsule.enabled {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if ui
                        .checkbox(
                            &mut app.config.taskbar_capsule.show_weather,
                            i18n.pick("轮播天气", "Weather"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.taskbar_capsule.show_tasks,
                            i18n.pick("轮播今日日程与待办", "Today's Tasks & Events"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut app.config.taskbar_capsule.show_focus,
                            i18n.pick("专注时优先显示倒计时", "Prioritize Active Focus"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(i18n.pick("轮播间隔（秒）：", "Rotate interval (s):"))
                            .size(11.5)
                            .color(p.text_secondary),
                    );
                    if ui
                        .add(
                            egui::DragValue::new(&mut app.config.taskbar_capsule.rotate_secs)
                                .range(3..=60),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if surface_button(
                        ui,
                        None,
                        i18n.pick("重置位置", "Reset Pos"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        app.config.taskbar_capsule.pos = None;
                        app.capsule_boot_pos = None;
                        app.capsule_style_applied = false;
                        app.save_config();
                    }
                });
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick(
            "日历 + 待办桌面插件（Win32 真圆角 · 支持月/周/天）",
            "Calendar & Tasks Desktop Widget (Month / Week / Day)",
        ),
        |ui| {
            if ui
                .checkbox(
                    &mut app.config.widget.enabled,
                    i18n.pick("启用桌面日历与待办插件", "Enable Calendar Desktop Widget"),
                )
                .changed()
            {
                app.widget_style_applied = false;
                app.save_config();
            }
            if ui
                .checkbox(
                    &mut app.config.show_sidebar_today_overview,
                    i18n.pick(
                        "在主窗口左侧边栏底部显示「今日概览」进度卡",
                        "Show compact Today Overview card in left sidebar",
                    ),
                )
                .changed()
            {
                app.save_config();
            }
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(i18n.pick("桌面日历默认视图：", "Default Calendar View:"))
                        .size(12.0)
                        .color(p.text_secondary),
                );
                for (m, lbl) in [
                    (
                        crate::config::DesktopCalendarViewMode::Month,
                        i18n.pick("月视图", "Month"),
                    ),
                    (
                        crate::config::DesktopCalendarViewMode::Week,
                        i18n.pick("周视图", "Week"),
                    ),
                    (
                        crate::config::DesktopCalendarViewMode::Day,
                        i18n.pick("天视图", "Day"),
                    ),
                ] {
                    if ui
                        .selectable_label(app.config.widget.view_mode == m, lbl)
                        .clicked()
                    {
                        app.config.widget.view_mode = m;
                        app.save_config();
                    }
                }
            });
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
                    i18n.pick(
                        "锁定位置与大小（解锁后可拖拽四周边缘自由缩放）",
                        "Lock position & size (unlock to resize edges)",
                    ),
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
                    &mut app.config.widget.hover_reveal_top_bar,
                    i18n.pick(
                        "悬停显隐顶栏工具按钮（平时极简无干扰，鼠标移入自动浮现）",
                        "Hover-reveal top action bar",
                    ),
                )
                .changed()
            {
                app.save_config();
            }
            if ui
                .checkbox(
                    &mut app.config.widget.hide_top_bar,
                    i18n.pick("完全隐藏插件顶栏（极简纯日历）", "Always hide top bar"),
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
                ui.label(i18n.pick("不透明度（30% ~ 100%）：", "Opacity (30%–100%):"));
                if ui
                    .add(
                        egui::Slider::new(
                            &mut app.config.widget.opacity,
                            crate::config::WIDGET_OPACITY_MIN..=1.0,
                        )
                        .custom_formatter(|v, _| format_opacity_pct(v, is_zh)),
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
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("四象限待办桌面插件（Win32 真圆角）", "Quadrant Desktop Widget"),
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
                        "贴附在桌面底层（Win+D 保持可见，点 + 弹窗快速添加待办）",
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
                    &mut app.config.quadrant_widget.hover_reveal_top_bar,
                    i18n.pick("悬停显隐顶栏工具按钮", "Hover-reveal top action bar"),
                )
                .changed()
            {
                app.save_config();
            }
            if ui
                .checkbox(
                    &mut app.config.quadrant_widget.hide_top_bar,
                    i18n.pick("完全隐藏顶栏", "Always hide top bar"),
                )
                .changed()
            {
                app.save_config();
            }
            ui.horizontal(|ui| {
                ui.label(i18n.pick("不透明度（30% ~ 100%）：", "Opacity (30%–100%):"));
                if ui
                    .add(
                        egui::Slider::new(
                            &mut app.config.quadrant_widget.opacity,
                            crate::config::WIDGET_OPACITY_MIN..=1.0,
                        )
                        .custom_formatter(|v, _| format_opacity_pct(v, is_zh)),
                    )
                    .changed()
                {
                    app.quadrant_widget_style_applied = false;
                    app.save_config();
                }
            });
            ui.horizontal(|ui| {
                ui.label(i18n.pick("字体缩放：", "Font Scale:"));
                if ui
                    .add(
                        egui::Slider::new(&mut app.config.quadrant_widget.font_scale, 0.85..=1.35)
                            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                    )
                    .changed()
                {
                    app.save_config();
                }
            });
        },
    );
}

fn render_data_tab(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    section_card(
        ui,
        p,
        i18n.pick("便携数据目录（单文件免安装）", "Portable Data Directory"),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.pick(
                        "默认保存在 exe 同级 deskdo_data 目录，支持命令行 --data-dir 指定，也可在此一键迁移。",
                        "Defaults to deskdo_data next to deskdo.exe; supports --data-dir CLI flag or 1-click migration below.",
                    ))
                    .size(12.0)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.data_dir_input)
                        .desired_width(290.0)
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
                    if let Some(def_dir) = crate::storage::LocalStore::default_exe_data_dir() {
                        app.apply_custom_data_dir(def_dir, false);
                    }
                }
                if ui.button(i18n.pick("打开目录", "Open")).clicked() {
                    let _ = open::that(app.store.data_dir());
                }
                if ui.button(i18n.pick("打开日志", "Open Log")).clicked() {
                    let log_file = app.store.data_dir().join(crate::logging::LOG_FILE_NAME);
                    let _ = open::that(log_file);
                }
            });
            ui.add(
                egui::Label::new(
                    RichText::new(format!(
                        "{}: {}  |  {}: {}",
                        i18n.pick("当前生效目录", "Active Directory"),
                        app.store.data_dir().display(),
                        i18n.pick("运行日志", "Log"),
                        crate::logging::LOG_FILE_NAME
                    ))
                    .size(11.0)
                    .color(p.muted),
                )
                .wrap(),
            );
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("启动、托盘与提醒", "Startup, Tray & Reminders"),
        |ui| {
            if ui
                .checkbox(
                    &mut app.config.start_with_windows,
                    i18n.pick(
                        "Windows 开机静默自启动（HKCU Run，免管理员权限，无闪窗）",
                        "Start silently with Windows (HKCU Run, no admin, zero flash)",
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
                        "点击关闭按钮时最小化到托盘而非直接退出",
                        "Minimize to tray on close instead of quitting",
                    ),
                )
                .changed()
            {
                app.save_config();
            }
            if ui
                .checkbox(
                    &mut app.config.enable_desktop_reminders,
                    i18n.pick(
                        "开启 Windows 原生气泡提醒（日程前 10 分钟 & 任务提醒时间）",
                        "Enable native Windows reminders (10m before events & task times)",
                    ),
                )
                .changed()
            {
                app.save_config();
            }

        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("自定义快捷键（全局 + 应用内）", "Custom Shortcuts (Global & In-App)"),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(i18n.pick(
                        "格式示例：Ctrl+Alt+N、Ctrl+Shift+K、Ctrl+N、Alt+Space。修改后点击「应用快捷键」立即生效。",
                        "Format examples: Ctrl+Alt+N, Ctrl+Shift+K, Ctrl+N, Alt+Space. Click Apply Shortcuts to activate immediately.",
                    ))
                    .size(11.5)
                    .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            egui::Grid::new("deskdo_shortcuts_grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(i18n.pick("全局快速添加：", "Global Quick Add:"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.shortcuts.quick_add_global)
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("全局显示/隐藏主窗：", "Global Toggle Window:"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.shortcuts.toggle_main_global)
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("应用内快速添加：", "In-App Quick Add:"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.shortcuts.quick_add_in_app)
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("应用内搜索任务：", "In-App Search:"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.shortcuts.search_in_app)
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("应用内命令面板：", "In-App Command Palette:"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(
                            &mut app.config.shortcuts.command_palette_in_app,
                        )
                        .desired_width(160.0),
                    );
                    ui.end_row();
                });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("应用快捷键", "Apply Shortcuts"),
                    p,
                )
                .clicked()
                {
                    app.save_config();
                    platform::update_global_hotkeys(
                        &app.config.shortcuts.quick_add_global,
                        &app.config.shortcuts.toggle_main_global,
                        &app.config.taskbar_calendar.toggle_hotkey,
                    );
                    app.set_banner(i18n.pick(
                        "已保存并重新注册自定义快捷键（含 Windows 全局热键）",
                        "Custom shortcuts saved and re-registered",
                    ));
                }
                if surface_button(
                    ui,
                    None,
                    i18n.pick("恢复默认快捷键", "Reset Defaults"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.config.shortcuts = ShortcutConfig::default();
                    app.save_config();
                    platform::update_global_hotkeys(
                        &app.config.shortcuts.quick_add_global,
                        &app.config.shortcuts.toggle_main_global,
                        &app.config.taskbar_calendar.toggle_hotkey,
                    );
                    app.set_banner(i18n.pick("已恢复默认快捷键", "Restored default shortcuts"));
                }
            });
            ui.label(
                RichText::new(i18n.pick(
                    "另支持内置快捷键：Ctrl+\\ 收起/展开侧边栏 · Ctrl+1~5 切换视图（含专注页）· Esc 关闭弹窗",
                    "Also built-in: Ctrl+\\ toggle sidebar · Ctrl+1~5 switch views (incl. Focus) · Esc close modal",
                ))
                .size(11.0)
                .color(p.muted),
            );
        },
    );
}

fn section_card(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(13.5).strong().color(p.text));
            ui.add_space(7.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            add_contents(ui);
        });
}
