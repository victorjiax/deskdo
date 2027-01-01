use crate::config::{
    AccentPreset, DesktopCalendarViewMode, IcsSubscription, Language, ShortcutConfig,
    TaskbarCapsuleDock, ThemePreset,
};
use crate::google::auth::{
    auto_detect_credentials_in_downloads, builtin_google_client_id, parse_google_credentials_json,
    GOOGLE_CALENDAR_API_URL, GOOGLE_CLOUD_CREDENTIALS_URL, GOOGLE_OAUTH_AUDIENCE_URL,
    GOOGLE_TASKS_API_URL,
};
use crate::model::SyncStatus;
use crate::platform;
use crate::theme::{parse_hex_color, Palette};
use crate::ui::components::{
    accent_button, calendar_color_picker_dot, compact_chip_button, modal_header, modal_scrim,
    modern_slider, pill_chip, pill_selector, pill_toggle_switch, sidebar_row, soft_hint,
    surface_button, toggle_switch_row, CALENDAR_SOURCE_SWATCHES,
};
use crate::ui::icons::{paint_icon, Icon};
use crate::ui::{install_lightweight_fonts, DeskDoApp, SettingsTab};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

pub fn render_settings_modal(app: &mut DeskDoApp, ctx: &egui::Context, p: Palette) {
    let i18n = app.i18n();
    let mut open = app.show_settings;

    if modal_scrim(ctx, "deskdo_settings_backdrop", p) {
        open = false;
    }

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 40.0).clamp(480.0, 740.0).min((screen.x - 16.0).max(320.0));
    let win_h = (screen.y - 56.0).clamp(340.0, 560.0).min((screen.y - 20.0).max(260.0));
    let header_h = 42.0_f32;
    let body_h = (win_h - header_h - 1.0).max(220.0);

    let win_resp = egui::Window::new("deskdo_settings_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size([win_w, win_h])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;

            // ── Unified Custom Frameless Header Bar ──
            egui::Frame::NONE
                .fill(p.sidebar_bg)
                .corner_radius(CornerRadius {
                    nw: 16,
                    ne: 16,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(16, 9))
                .show(ui, |ui| {
                    ui.set_width((win_w - 32.0).max(200.0));
                    if modal_header(
                        ui,
                        Icon::Settings,
                        i18n.settings(),
                        i18n.pick("关闭 (Esc)", "Close (Esc)"),
                        p,
                    ) {
                        open = false;
                    }
                });

            let (hdiv, _) = ui.allocate_exact_size(Vec2::new(win_w, 1.0), Sense::hover());
            ui.painter()
                .rect_filled(hdiv, CornerRadius::ZERO, p.hairline);

            let rail_w = if win_w < 560.0 { 138.0 } else { 164.0 };
            let content_w = (win_w - rail_w - 1.0).max(240.0);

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
                            ui.set_min_size(Vec2::new(rail_w - 20.0, body_h - 28.0));
                            ui.set_max_size(Vec2::new(rail_w - 20.0, body_h - 28.0));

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
                                    i18n.pick("桌面与任务栏", "Widgets & Taskbar"),
                                ),
                                (
                                    SettingsTab::Data,
                                    Icon::Download,
                                    i18n.pick("更新与数据", "Update & Data"),
                                ),
                            ];
                            let update_badge = usize::from(app.update_state.has_actionable_update());
                            for (tab, icon, label) in tabs {
                                let count = if tab == SettingsTab::Data {
                                    update_badge
                                } else {
                                    0
                                };
                                if sidebar_row(
                                    ui,
                                    icon,
                                    label,
                                    count,
                                    app.settings_tab == tab,
                                    p.muted,
                                    p.accent,
                                    p,
                                ) {
                                    app.settings_tab = tab;
                                }
                            }

                            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                                let ver_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(concat!(
                                            "DeskDo v",
                                            env!("CARGO_PKG_VERSION")
                                        ))
                                        .size(12.0)
                                        .color(if app.update_state.has_actionable_update() {
                                            p.accent
                                        } else {
                                            p.muted
                                        }),
                                    )
                                    .sense(Sense::click()),
                                );
                                if ver_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if ver_resp
                                    .on_hover_text(i18n.pick("点击检查软件更新", "Check for updates"))
                                    .clicked()
                                {
                                    app.settings_tab = SettingsTab::Data;
                                }
                            });
                        });
                    });

                // Vertical 1px divider
                let (div, _) = ui.allocate_exact_size(Vec2::new(1.0, body_h), Sense::hover());
                ui.painter().rect_filled(div, CornerRadius::ZERO, p.hairline);

                // ── Right Scrollable Detail Pane ──
                egui::Frame::NONE
                    .fill(p.bg)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 0,
                        se: 16,
                    })
                    .inner_margin(Margin::symmetric(20, 16))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_min_size(Vec2::new(content_w - 40.0, body_h - 32.0));
                            ui.set_max_size(Vec2::new(content_w - 40.0, body_h - 32.0));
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
                                        SettingsTab::Widgets => render_widgets_tab(app, ctx, ui, p),
                                        SettingsTab::Data => render_data_tab(app, ui, p),
                                    }
                                });
                        });
                    });
            });
        });

    if let Some(ir) = win_resp {
        ctx.move_to_top(ir.response.layer_id);
    }

    app.show_settings = open;
}

fn render_account_tab(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    section_card(
        ui,
        p,
        i18n.pick("Google 同步", "Google Sync"),
        |ui| {
            let has_tokens = platform::has_saved_tokens();
            let (eff_id, _) = app.effective_google_credentials();
            let has_builtin = builtin_google_client_id().is_some();
            let busy = matches!(
                app.sync_status,
                SyncStatus::Authenticating | SyncStatus::Syncing
            );

            if let Some(email) = &app.cache.account_email {
                ui.label(
                    RichText::new(format!("✓ {email}"))
                        .size(12.0)
                        .strong()
                        .color(p.success),
                );
            }

            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                if !has_tokens {
                    if accent_button(
                        ui,
                        Some(Icon::Sync),
                        if busy {
                            i18n.pick("授权中...", "Authorizing...")
                        } else {
                            i18n.pick("连接 Google 账号", "Connect Google")
                        },
                        p,
                    )
                    .clicked()
                        && !busy
                    {
                        app.connect_google_one_click();
                    }

                    if !has_builtin
                        && surface_button(
                            ui,
                            None,
                            i18n.pick("导入凭据 JSON", "Import JSON"),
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
                                    "未找到 client_secret_*.json，可在下方粘贴或配置。",
                                    "No client_secret_*.json found. Paste JSON below.",
                                )
                                .to_string();
                            app.set_banner(msg);
                        }
                    }

                    if app.cache.is_demo_data
                        && surface_button(
                            ui,
                            None,
                            i18n.pick("清空示例数据", "Clear Demo"),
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
                        i18n.pick("立即同步", "Sync Now"),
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
                            i18n.pick("导入凭据 JSON", "Import JSON"),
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
                            app.set_banner(format!("已导入 {fname}，正在同步..."));
                            app.show_oauth_wizard = false;
                            app.trigger_sync();
                        } else {
                            app.show_oauth_wizard = true;
                        }
                    }
                    if surface_button(
                        ui,
                        None,
                        i18n.pick("退出账号", "Sign Out"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        app.trigger_sign_out();
                    }
                }
            });

            if let SyncStatus::Error(err) | SyncStatus::Offline(err) = &app.sync_status {
                ui.add_space(4.0);
                egui::Frame::NONE
                    .fill(Palette::with_alpha(p.danger, 0.12))
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.danger, 0.45)))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(err).size(12.0).color(p.danger),
                            )
                            .wrap(),
                        );
                    });
            }

            if eff_id.is_empty() || (!has_tokens && app.show_oauth_wizard) {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, Palette::with_alpha(p.accent, 0.35)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(i18n.pick("OAuth 凭据配置", "OAuth Setup"))
                                    .size(12.0)
                                    .strong()
                                    .color(p.text),
                            );
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                                if surface_button(ui, None, "Calendar API", true, p).clicked() {
                                    let _ = open::that(GOOGLE_CALENDAR_API_URL);
                                }
                                if surface_button(ui, None, "Tasks API", true, p).clicked() {
                                    let _ = open::that(GOOGLE_TASKS_API_URL);
                                }
                                if surface_button(
                                    ui,
                                    None,
                                    i18n.pick("创建凭据", "Credentials"),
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
                                    i18n.pick("测试用户", "Test Users"),
                                    true,
                                    p,
                                )
                                .clicked()
                                {
                                    let _ = open::that(GOOGLE_OAUTH_AUDIENCE_URL);
                                }
                            });
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::TextEdit::multiline(&mut app.oauth_json_paste)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text(soft_hint(
                                            i18n.pick(
                                                "粘贴 client_secret_*.json 内容自动保存...",
                                                "Paste client_secret_*.json content...",
                                            ),
                                            12.0,
                                            p,
                                        )),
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
            } else if has_builtin && app.config.google_client_id.trim().is_empty() && !has_tokens {
                ui.label(
                    RichText::new(i18n.pick("点击上方按钮即可直接网页授权", "Ready to connect"))
                        .size(12.0)
                        .color(p.muted),
                );
            }

            ui.add_space(2.0);
            crate::ui::components::modern_collapsing_header(
                ui,
                "custom_oauth_creds",
                i18n.pick("自定义 OAuth 凭据（高级）", "Custom OAuth Credentials (Advanced)"),
                false,
                p,
                |ui| {
                    setting_row(ui, "Client ID", p, |ui| {
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.google_client_id)
                                    .desired_width(270.0)
                                    .hint_text(soft_hint(
                                        "xxxx.apps.googleusercontent.com",
                                        12.0,
                                        p,
                                    )),
                            )
                            .changed()
                        {
                            let id = app.config.google_client_id.clone();
                            let sec = app.config.google_client_secret.clone();
                            app.save_recovered_google_credentials(id, sec);
                        }
                    });
                    setting_row(ui, "Client Secret", p, |ui| {
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.google_client_secret)
                                    .password(true)
                                    .desired_width(250.0)
                                    .hint_text(soft_hint(i18n.pick("可选", "Optional"), 12.0, p)),
                            )
                            .changed()
                        {
                            let id = app.config.google_client_id.clone();
                            let sec = app.config.google_client_secret.clone();
                            app.save_recovered_google_credentials(id, sec);
                        }
                    });
                    if toggle_switch_row(
                        ui,
                        &mut app.config.calendar_read_only,
                        i18n.pick("仅只读日历权限", "Read-only calendar scope"),
                        p,
                    ) {
                        app.save_config();
                    }
                },
            );
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("网络与同步", "Network & Sync"),
        |ui| {
            let detected_proxy = platform::detect_system_proxy();
            setting_row(ui, i18n.pick("代理地址", "Proxy"), p, |ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut app.config.proxy_url)
                            .desired_width(220.0)
                            .hint_text(soft_hint(
                                detected_proxy
                                    .as_deref()
                                    .unwrap_or("http://127.0.0.1:7890"),
                                12.0,
                                p,
                            )),
                    )
                    .on_hover_text(i18n.pick(
                        "留空自动跟随 Windows 系统 HTTP 代理（系统代理变化后 30 秒内自动恢复同步）",
                        "Leave blank to follow Windows system HTTP proxy",
                    ))
                    .changed()
                {
                    app.save_config();
                }
            });
            if crate::google::sync::is_unsupported_socks_proxy(&app.config.proxy_url) {
                ui.label(
                    RichText::new(i18n.pick(
                        "⚠ 为保持单文件极小体积，暂不支持 socks 代理，请改填本地 HTTP 代理端口（如 http://127.0.0.1:7890）",
                        "⚠ SOCKS proxies are not supported to keep the binary lean — please enter your HTTP proxy port (e.g. http://127.0.0.1:7890)",
                    ))
                    .size(11.5)
                    .color(p.warning),
                );
            }

            setting_row(ui, i18n.pick("Google 反代", "API Mirror"), p, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut app.config.google_api_mirror_url)
                                .desired_width(182.0)
                                .hint_text(soft_hint(
                                    i18n.pick(
                                        "可选：个人 Worker 域名",
                                        "Optional personal Worker URL",
                                    ),
                                    12.0,
                                    p,
                                )),
                        )
                        .on_hover_text(i18n.pick(
                            "可选：当直连与系统代理均失败时自动回退至此个人反代（转发 /oauth2/token、/tasks/v1、/calendar/v3）",
                            "Optional personal reverse proxy used automatically when direct/proxy Google sync fails",
                        ))
                        .changed()
                    {
                        app.save_config();
                    }
                    if surface_button(
                        ui,
                        None,
                        i18n.pick("复制脚本", "Copy Worker"),
                        true,
                        p,
                    )
                    .on_hover_text(i18n.pick(
                        "一键复制极简 Cloudflare Worker 个人反代脚本（免费部署，仅转发 Google OAuth/Tasks/Calendar API）",
                        "Copy minimal Cloudflare Worker reverse-proxy script for Google OAuth/Tasks/Calendar APIs",
                    ))
                    .clicked()
                    {
                        const WORKER_JS: &str = r#"export default {
  async fetch(request) {
    const url = new URL(request.url);
    let upstream;
    if (url.pathname === "/oauth2/token") {
      upstream = "https://oauth2.googleapis.com/token";
    } else if (url.pathname.startsWith("/tasks/v1/")) {
      upstream = "https://tasks.googleapis.com" + url.pathname + url.search;
    } else if (url.pathname.startsWith("/calendar/v3/")) {
      upstream = "https://www.googleapis.com" + url.pathname + url.search;
    } else {
      return new Response("DeskDo Google API Mirror OK", { status: 200 });
    }
    const headers = new Headers(request.headers);
    headers.delete("host");
    headers.delete("cf-connecting-ip");
    headers.delete("cf-ray");
    return fetch(upstream, {
      method: request.method,
      headers,
      body: ["GET", "HEAD"].includes(request.method) ? undefined : request.body,
    });
  },
};"#;
                        ui.ctx().copy_text(WORKER_JS.to_string());
                        app.set_banner(
                            i18n.pick(
                                "已复制 Cloudflare Worker 反代脚本，粘贴部署后把域名填入此处即可",
                                "Copied Cloudflare Worker mirror script to clipboard",
                            )
                            .to_string(),
                        );
                    }
                });
            });

            setting_row(ui, i18n.pick("同步间隔", "Sync Interval"), p, |ui| {
                let mut mins_f = ((app.config.auto_sync_interval_secs / 60).clamp(1, 60)) as f32;
                let lbl = if i18n.is_zh() {
                    format!("{:.0} 分钟", mins_f)
                } else {
                    format!("{:.0} min", mins_f)
                };
                if modern_slider(ui, &mut mins_f, 1.0..=60.0, Some(1.0), 200.0, &lbl, p) {
                    app.config.auto_sync_interval_secs = (mins_f.round() as u64).clamp(1, 60) * 60;
                    app.save_config();
                }
            });
            ui.label(
                RichText::new(i18n.pick(
                    "默认每 30 分钟后台同步一次；客户端新增或修改待办/日程会立即推送同步。",
                    "Defaults to every 30 min in background; new or edited items sync immediately.",
                ))
                .size(11.5)
                .color(p.muted),
            );
        },
    );

    if !app.cache.calendars.is_empty() {
        ui.add_space(10.0);
        section_card(
            ui,
            p,
            i18n.pick("显示的日历（点击色点可自定义颜色）", "Visible Calendars (Click dot to recolor)"),
            |ui| {
                let cals = app.cache.calendars.clone();
                let is_zh = i18n.is_zh();
                for cal in cals {
                    let mut visible = !app.config.hidden_calendar_ids.contains(&cal.id);
                    let cur_hex = app
                        .effective_calendar_hex(&cal.id, &cal.color_hex)
                        .to_string();
                    let has_override = app.config.calendar_color_overrides.contains_key(&cal.id);
                    ui.horizontal(|ui| {
                        ui.set_min_height(26.0);
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if let Some(new_hex) = calendar_color_picker_dot(
                            ui,
                            &format!("settings_gcal_{}", cal.id),
                            &cur_hex,
                            has_override,
                            is_zh,
                            p,
                        ) {
                            app.set_calendar_color_override(&cal.id, new_hex);
                        }
                        let lbl_col = if visible { p.text } else { p.muted };
                        ui.label(RichText::new(&cal.summary).size(12.5).color(lbl_col));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if pill_toggle_switch(ui, &mut visible, p) {
                                if visible {
                                    app.config.hidden_calendar_ids.remove(&cal.id);
                                } else {
                                    app.config.hidden_calendar_ids.insert(cal.id.clone());
                                }
                                app.save_config();
                            }
                        });
                    });
                }
            },
        );
    }

    ui.add_space(10.0);
    section_card(
        ui,
        p,
        i18n.pick("日历订阅 (.ics)", "Calendar Feeds (.ics)"),
        |ui| {
            let is_zh = i18n.is_zh();
            let mut remove_idx: Option<usize> = None;
            let mut changed_any = false;
            let mut color_updates: Vec<(String, Option<String>)> = Vec::new();
            for (idx, sub) in app.config.ics_subscriptions.iter_mut().enumerate() {
                let cal_key = format!("ics:{}", sub.id);
                let cur_hex = app
                    .config
                    .calendar_color_overrides
                    .get(&cal_key)
                    .cloned()
                    .unwrap_or_else(|| sub.color_hex.clone());
                let has_override = app.config.calendar_color_overrides.contains_key(&cal_key);
                egui::Frame::NONE
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, p.hairline))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_min_height(24.0);
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if let Some(new_hex) = calendar_color_picker_dot(
                                ui,
                                &format!("settings_ics_{}", sub.id),
                                &cur_hex,
                                has_override,
                                is_zh,
                                p,
                            ) {
                                color_updates.push((cal_key.clone(), new_hex));
                            }
                            ui.label(
                                RichText::new(&sub.name)
                                    .size(12.0)
                                    .strong()
                                    .color(if sub.enabled { p.text } else { p.muted }),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if compact_chip_button(
                                        ui,
                                        None,
                                        i18n.pick("删除", "Remove"),
                                        22.0,
                                        11.0,
                                        Palette::with_alpha(p.danger, 0.12),
                                        Palette::with_alpha(p.danger, 0.22),
                                        p.danger,
                                        Stroke::NONE,
                                    )
                                    .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                    if pill_toggle_switch(ui, &mut sub.enabled, p) {
                                        changed_any = true;
                                    }
                                },
                            );
                        });
                    });
            }
            for (cal_key, new_hex) in color_updates {
                app.set_calendar_color_override(&cal_key, new_hex);
            }
            if let Some(idx) = remove_idx {
                let removed_id = app.config.ics_subscriptions[idx].id.clone();
                app.config.ics_subscriptions.remove(idx);
                app.config
                    .calendar_color_overrides
                    .remove(&format!("ics:{removed_id}"));
                changed_any = true;
            }
            if changed_any {
                app.save_config();
                app.trigger_ics_sync();
            }

            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.ics_name_input)
                        .desired_width(115.0)
                        .hint_text(soft_hint(i18n.pick("名称", "Name"), 12.0, p)),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut app.ics_url_input)
                        .desired_width(245.0)
                        .hint_text(soft_hint("https://... / webcal://...", 12.0, p)),
                );
            });
            ui.horizontal_wrapped(|ui| {
                for &(hex, tip) in CALENDAR_SOURCE_SWATCHES {
                    let col = parse_hex_color(hex);
                    let active = app.ics_color_input.eq_ignore_ascii_case(hex);
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    if active {
                        ui.painter().circle_stroke(r.center(), 8.5, Stroke::new(1.5_f32, p.text));
                    }
                    ui.painter().circle_filled(r.center(), 6.0, col);
                    if resp.on_hover_text(tip).clicked() {
                        app.ics_color_input = hex.to_string();
                    }
                }
                ui.add_space(6.0);
                let can_add = !app.ics_url_input.trim().is_empty();
                if accent_button(ui, Some(Icon::Plus), i18n.pick("添加订阅", "Add"), p).clicked()
                    && can_add
                {
                    let url = app.ics_url_input.trim().to_string();
                    let name = if app.ics_name_input.trim().is_empty() {
                        i18n.pick("ICS 日历", "ICS Feed").to_string()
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
                    i18n.pick("刷新", "Refresh"),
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
                        format!("✓ 已同步 {} 条订阅日程", app.cache.ics_events.len())
                    } else {
                        format!("✓ {} subscribed events", app.cache.ics_events.len())
                    })
                    .size(12.0)
                    .color(p.success),
                );
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick(
            "WebDAV / CalDAV 双向同步（坚果云 / Nextcloud / 自建）",
            "WebDAV / CalDAV Two-Way Sync (Nextcloud / OwnCloud / Custom)",
        ),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.dav.enabled,
                i18n.pick("启用 WebDAV / CalDAV 双向同步（关闭时不占内存）", "Enable WebDAV / CalDAV sync"),
                p,
            ) {
                app.save_config();
            }

            if app.config.dav.enabled {
                setting_row(ui, i18n.pick("协议模式", "Protocol"), p, |ui| {
                    let is_caldav = app.config.dav.mode.eq_ignore_ascii_case("caldav");
                    if pill_chip(ui, "WebDAV (任务+日程+习惯)", !is_caldav, p).clicked() && is_caldav {
                        app.config.dav.mode = "webdav".to_string();
                        app.save_config();
                    }
                    if pill_chip(ui, i18n.pick("CalDAV (完整双向日历)", "CalDAV (2-Way Calendar)"), is_caldav, p).clicked() && !is_caldav {
                        app.config.dav.mode = "caldav".to_string();
                        app.save_config();
                    }
                });
                setting_row(ui, i18n.pick("快捷预设", "Presets"), p, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                        let presets = [
                            ("iCloud 日历", "caldav", "https://caldav.icloud.com/"),
                            ("Nextcloud", "caldav", "https://cloud.example.com/remote.php/dav/calendars/USER/personal/"),
                            ("群晖 NAS", "caldav", "https://nas.example.com:5006/caldav/USER/home/"),
                            ("坚果云 WebDAV", "webdav", "https://dav.jianguoyun.com/dav/DeskDo/"),
                        ];
                        for (lbl, mode, url) in presets {
                            if compact_chip_button(
                                ui,
                                None,
                                lbl,
                                22.0,
                                11.0,
                                p.card_bg,
                                p.card_hover,
                                p.text_secondary,
                                Stroke::new(1.0_f32, p.border),
                            )
                            .clicked()
                            {
                                app.config.dav.mode = mode.to_string();
                                app.config.dav.server_url = url.to_string();
                                app.save_config();
                            }
                        }
                    });
                });
                setting_row(ui, i18n.pick("服务器地址", "Server URL"), p, |ui| {
                    let is_caldav_mode = app.config.dav.mode.eq_ignore_ascii_case("caldav");
                    let hint = if is_caldav_mode {
                        "https://caldav.icloud.com/ 或 Nextcloud 日历地址"
                    } else {
                        "https://dav.jianguoyun.com/dav/DeskDo/"
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut app.config.dav.server_url)
                                    .desired_width(if is_caldav_mode { 206.0 } else { 276.0 })
                                    .hint_text(soft_hint(hint, 12.0, p)),
                            )
                            .changed()
                        {
                            app.save_config();
                        }
                        if is_caldav_mode {
                            let btn_lbl = if app.caldav_discovering {
                                i18n.pick("探测中...", "Scanning...")
                            } else {
                                i18n.pick("探测日历", "Discover")
                            };
                            if surface_button(ui, None, btn_lbl, !app.caldav_discovering, p)
                                .on_hover_text(i18n.pick(
                                    "自动列出该 CalDAV 账号下所有可写日历，点选即可切换同步目标",
                                    "Discover all writable VEVENT calendars under this CalDAV account",
                                ))
                                .clicked()
                            {
                                app.trigger_caldav_discover();
                            }
                        }
                    });
                });
                if app.config.dav.mode.eq_ignore_ascii_case("caldav") {
                    if let Some(err) = &app.caldav_discover_error {
                        ui.label(RichText::new(err).size(11.5).color(p.danger));
                    }
                    if !app.discovered_caldav_calendars.is_empty() {
                        let choices = app.discovered_caldav_calendars.clone();
                        setting_row(ui, i18n.pick("选择日历", "Pick Calendar"), p, |ui| {
                            let cur_url = app.config.dav.server_url.trim().to_string();
                            let opts: Vec<(String, String, Option<Color32>)> = choices
                                .iter()
                                .map(|c| {
                                    (
                                        c.url.clone(),
                                        c.display_name.clone(),
                                        Some(crate::theme::parse_hex_color(
                                            &app.config.dav.color_hex,
                                        )),
                                    )
                                })
                                .collect();
                            let cur_name = choices
                                .iter()
                                .find(|c| c.url.trim() == cur_url)
                                .map(|c| c.display_name.clone())
                                .unwrap_or_else(|| {
                                    i18n.pick("请选择探测到的日历...", "Select discovered calendar...")
                                        .to_string()
                                });
                            if let Some(next_url) = crate::ui::components::modern_dropdown(
                                ui,
                                "settings_caldav_discovered_combo",
                                &cur_url,
                                &cur_name,
                                Some(crate::theme::parse_hex_color(&app.config.dav.color_hex)),
                                &opts,
                                240.0,
                                p,
                            ) {
                                app.config.dav.server_url = next_url;
                                app.save_config();
                                if app.config.dav.enabled {
                                    app.trigger_dav_sync();
                                }
                            }
                        });
                    }
                }
                setting_row(ui, i18n.pick("账号 / 密码", "Credentials"), p, |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut app.config.dav.username)
                                .desired_width(126.0)
                                .hint_text(soft_hint(i18n.pick("用户名/邮箱", "Username"), 11.5, p)),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut app.config.dav.password)
                                .password(true)
                                .desired_width(136.0)
                                .hint_text(soft_hint(i18n.pick("应用专用密码（系统加密）", "App Password (encrypted)"), 12.0, p)),
                        )
                        .changed()
                    {
                        let _ = crate::platform::save_dav_password(&app.config.dav.password);
                        app.save_config();
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if accent_button(
                        ui,
                        Some(Icon::Sync),
                        if app.dav_syncing {
                            i18n.pick("正在同步...", "Syncing...")
                        } else {
                            i18n.pick("立即双向同步", "Sync DAV Now")
                        },
                        p,
                    )
                    .clicked()
                        && !app.dav_syncing
                    {
                        app.save_config();
                        app.trigger_dav_sync();
                    }
                    if let Some((msg, is_err)) = &app.dav_last_status {
                        ui.label(
                            RichText::new(msg)
                                .size(12.0)
                                .color(if *is_err { p.danger } else { p.success }),
                        );
                    }
                });
            }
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
        (AccentPreset::Wallpaper, true) => "壁纸跟随",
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
                    egui::FontId::proportional(11.5),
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
        i18n.pick("透明度与缩放", "Opacity & Zoom"),
        |ui| {
            let slider_w = (ui.available_width() - 120.0).clamp(180.0, 320.0);

            let backdrop_locks_opacity =
                app.config.window_backdrop != crate::config::WindowBackdrop::Solid;
            ui.add_enabled_ui(!backdrop_locks_opacity, |ui| {
                setting_row(ui, i18n.pick("主窗口", "Main Window"), p, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for (lbl, val) in [("100%", 1.0_f32), ("85%", 0.85_f32), ("65%", 0.65_f32)] {
                            let active = (app.config.main_window_opacity - val).abs() < 0.015;
                            if pill_chip(ui, lbl, active, p).clicked() {
                                app.config.main_window_opacity = val;
                                app.applied_main_opacity = None;
                                app.save_config();
                            }
                        }
                    });
                });
                let main_lbl = if backdrop_locks_opacity {
                    i18n.pick("材质接管", "DWM").to_string()
                } else {
                    format_opacity_pct(app.config.main_window_opacity as f64, is_zh)
                };
                if modern_slider(
                    ui,
                    &mut app.config.main_window_opacity,
                    crate::config::MAIN_WINDOW_OPACITY_MIN..=1.0,
                    Some(0.01),
                    slider_w,
                    &main_lbl,
                    p,
                ) {
                    app.applied_main_opacity = None;
                    app.save_config();
                }
            });
            if backdrop_locks_opacity {
                ui.label(
                    RichText::new(i18n.pick(
                        "云母/亚克力材质由系统接管透明度，切回「标准柔光」后可调节主窗口不透明度。",
                        "Win11 Mica/Acrylic manages window translucency automatically; switch back to Solid to adjust opacity.",
                    ))
                    .size(11.5)
                    .color(p.muted),
                );
            }

            setting_row(ui, i18n.pick("桌面日历", "Calendar Widget"), p, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for (lbl, val) in [("100%", 1.0_f32), ("75%", 0.75_f32), ("45%", 0.45_f32)] {
                        let active = (app.config.widget.opacity - val).abs() < 0.015;
                        if pill_chip(ui, lbl, active, p).clicked() {
                            app.config.widget.opacity = val;
                            app.widget_style_applied = false;
                            app.save_config();
                        }
                    }
                });
            });
            let cal_lbl = format_opacity_pct(app.config.widget.opacity as f64, is_zh);
            if modern_slider(
                ui,
                &mut app.config.widget.opacity,
                crate::config::WIDGET_OPACITY_MIN..=1.0,
                Some(0.01),
                slider_w,
                &cal_lbl,
                p,
            ) {
                app.widget_style_applied = false;
                app.save_config();
            }

            setting_row(ui, i18n.pick("桌面四象限", "Quadrant Widget"), p, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    for (lbl, val) in [("100%", 1.0_f32), ("75%", 0.75_f32), ("45%", 0.45_f32)] {
                        let active = (app.config.quadrant_widget.opacity - val).abs() < 0.015;
                        if pill_chip(ui, lbl, active, p).clicked() {
                            app.config.quadrant_widget.opacity = val;
                            app.quadrant_widget_style_applied = false;
                            app.save_config();
                        }
                    }
                });
            });
            let quad_lbl = format_opacity_pct(app.config.quadrant_widget.opacity as f64, is_zh);
            if modern_slider(
                ui,
                &mut app.config.quadrant_widget.opacity,
                crate::config::WIDGET_OPACITY_MIN..=1.0,
                Some(0.01),
                slider_w,
                &quad_lbl,
                p,
            ) {
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }

            setting_row(ui, i18n.pick("界面缩放", "UI Scale"), p, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let active = (app.config.ui_zoom - 1.0).abs() < 0.01;
                    if pill_chip(ui, "100%", active, p).clicked() {
                        app.config.ui_zoom = 1.0;
                        app.applied_ui_zoom = None;
                        app.save_config();
                    }
                });
            });
            let zoom_lbl = format!("{:.0}%", app.config.ui_zoom * 100.0);
            if modern_slider(
                ui,
                &mut app.config.ui_zoom,
                0.85..=1.30,
                Some(0.05),
                slider_w,
                &zoom_lbl,
                p,
            ) {
                app.applied_ui_zoom = None;
                app.save_config();
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("语言与显示", "Language & Display"),
        |ui| {
            setting_row(ui, i18n.pick("界面语言", "Language"), p, |ui| {
                if pill_selector(
                    ui,
                    &[(Language::ZhCn, "简体中文"), (Language::EnUs, "English")],
                    &mut app.config.language,
                    p,
                ) {
                    app.save_config();
                    app.sync_tray_tooltip();
                }
            });

            setting_row(ui, i18n.pick("窗口材质", "Backdrop"), p, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                    for mode in [
                        crate::config::WindowBackdrop::Solid,
                        crate::config::WindowBackdrop::Mica,
                        crate::config::WindowBackdrop::Acrylic,
                    ] {
                        if pill_chip(
                            ui,
                            mode.label(is_zh),
                            app.config.window_backdrop == mode,
                            p,
                        )
                        .on_hover_text(i18n.pick(
                            "Win11 22H2+ 支持原生云母/亚克力材质（Win10 自动保持标准柔光）",
                            "Native Win11 22H2+ DWM Mica/Acrylic (Win10 falls back to Solid)",
                        ))
                        .clicked()
                            && app.config.window_backdrop != mode
                        {
                            app.config.window_backdrop = mode;
                            app.applied_main_theme = None;
                            app.save_config();
                        }
                    }
                });
            });

            if toggle_switch_row(
                ui,
                &mut app.config.week_starts_monday,
                i18n.pick("每周从周一开始", "Week starts on Monday"),
                p,
            ) {
                app.save_config();
            }

            if toggle_switch_row(
                ui,
                &mut app.config.show_lunar_calendar,
                i18n.pick("日历显示农历与传统节日", "Show Chinese lunar dates & festivals"),
                p,
            ) {
                app.save_config();
            }

            if toggle_switch_row(
                ui,
                &mut app.config.show_holiday_badges,
                i18n.pick("日历显示中国法定节假日「休/班」微标", "Show statutory holiday Rest/Work badges"),
                p,
            ) {
                app.save_config();
            }

            if toggle_switch_row(
                ui,
                &mut app.config.show_iso_week_numbers,
                i18n.pick("月历左侧显示 ISO 周次列 (W01–W53)", "Show ISO week numbers (W01–W53) in Month Grid"),
                p,
            ) {
                app.save_config();
            }

            if toggle_switch_row(
                ui,
                &mut app.config.link_task_open_to_list,
                i18n.pick(
                    "打开任务时自动联动到所属清单（关闭则保持当前视图）",
                    "Auto-switch sidebar to parent list when opening a task",
                ),
                p,
            ) {
                app.save_config();
            }

            let mut mini_pomo = app.config.show_mini_pomodoro_widget;
            if toggle_switch_row(
                ui,
                &mut mini_pomo,
                i18n.pick("显示悬浮迷你番茄专注条（始终置顶）", "Show floating Mini Pomodoro Bar (always on top)"),
                p,
            ) {
                app.set_mini_pomodoro_enabled(mini_pomo);
            }

            if toggle_switch_row(
                ui,
                &mut app.config.show_sidebar_today_overview,
                i18n.pick("侧边栏显示「今日概览」", "Show sidebar Today Overview"),
                p,
            ) {
                app.save_config();
            }

            if toggle_switch_row(
                ui,
                &mut app.config.use_full_system_font,
                i18n.pick("使用系统原生清晰字体", "Use native OS TrueType fonts"),
                p,
            ) {
                install_lightweight_fonts(ctx, app.config.use_full_system_font);
                app.save_config();
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("实时天气", "Weather"),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.weather.enabled,
                i18n.pick("启用天气显示", "Enable weather"),
                p,
            ) {
                app.save_config();
                if app.config.weather.enabled {
                    app.trigger_weather_refresh();
                }
            }

            if app.config.weather.enabled {
                setting_row(ui, i18n.pick("定位方式", "Location"), p, |ui| {
                    if pill_selector(
                        ui,
                        &[
                            (true, i18n.pick("自动定位", "Auto")),
                            (false, i18n.pick("手动城市", "Manual")),
                        ],
                        &mut app.config.weather.auto_location,
                        p,
                    ) {
                        app.save_config();
                        if app.config.weather.auto_location {
                            app.trigger_weather_refresh();
                        }
                    }
                    ui.add_space(6.0);
                    if pill_selector(
                        ui,
                        &[(false, "°C"), (true, "°F")],
                        &mut app.config.weather.use_fahrenheit,
                        p,
                    ) {
                        app.save_config();
                    }
                });

                setting_row(ui, i18n.pick("搜索城市", "City"), p, |ui| {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut app.weather_city_query)
                            .desired_width(190.0)
                            .hint_text(soft_hint(
                                i18n.pick("输入城市名...", "City name..."),
                                12.0,
                                p,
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
                                i18n.pick("搜索", "Search")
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
                        i18n.pick("刷新", "Refresh"),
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
                                RichText::new(city.display_label()).size(12.0).color(p.text),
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
                        app.weather_status_msg = None;
                        app.save_config();
                        app.trigger_weather_refresh();
                    }
                }

                if let Some((msg, is_err)) = &app.weather_status_msg {
                    ui.label(
                        RichText::new(msg)
                            .size(12.0)
                            .color(if *is_err { p.danger } else { p.muted }),
                    );
                }

                if let Some(w) = &app.cache.weather {
                    ui.label(
                        RichText::new(format!(
                            "✓ {} · {} {}",
                            w.city_name,
                            w.format_temp(app.config.weather.use_fahrenheit),
                            w.condition_label(i18n.is_zh())
                        ))
                        .size(12.0)
                        .color(p.success),
                    );
                }

                if toggle_switch_row(
                    ui,
                    &mut app.config.weather.show_in_main_window,
                    i18n.pick("在主窗口顶栏显示天气", "Show weather in Main Bar"),
                    p,
                ) {
                    app.save_config();
                }
                if toggle_switch_row(
                    ui,
                    &mut app.config.weather.show_in_flyout,
                    i18n.pick("在任务栏日历面板显示天气", "Show weather in Flyout"),
                    p,
                ) {
                    app.save_config();
                }
                if toggle_switch_row(
                    ui,
                    &mut app.config.weather.show_in_desktop_widget,
                    i18n.pick("在桌面日历插件显示天气", "Show weather in Desktop Widget"),
                    p,
                ) {
                    app.save_config();
                }
            }
        },
    );
}

fn render_widgets_tab(app: &mut DeskDoApp, ctx: &egui::Context, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();

    section_card(
        ui,
        p,
        i18n.pick("任务栏日历面板", "Taskbar Calendar Flyout"),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.taskbar_calendar.enabled,
                i18n.pick("启用任务栏日历面板", "Enable Taskbar Calendar Flyout"),
                p,
            ) {
                app.save_config();
            }

            if app.config.taskbar_calendar.enabled {
                if toggle_switch_row(
                    ui,
                    &mut app.config.taskbar_calendar.intercept_windows_clock,
                    i18n.pick(
                        "替换 Windows 任务栏时钟点击（Shift+点击打开原版）",
                        "Replace Windows taskbar clock click (Shift+Click for native)",
                    ),
                    p,
                ) {
                    app.save_config();
                }

                if toggle_switch_row(
                    ui,
                    &mut app.config.taskbar_calendar.tray_click_opens_flyout,
                    i18n.pick("单击托盘图标弹出日历面板", "Single-click tray opens flyout"),
                    p,
                ) {
                    app.save_config();
                }

                setting_row(ui, i18n.pick("弹出快捷键", "Hotkey"), p, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.taskbar_calendar.toggle_hotkey)
                            .desired_width(110.0),
                    );
                    if surface_button(ui, Some(Icon::Check), i18n.pick("应用", "Apply"), true, p)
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
                        i18n.pick("预览面板", "Preview"),
                        p,
                    )
                    .clicked()
                    {
                        crate::ui::taskbar_flyout::toggle_flyout(app);
                    }
                    let (_, _, flyout_hk) = platform::global_hotkey_status();
                    render_hotkey_status_badge(ui, flyout_hk, &i18n, p);
                });
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("内嵌任务栏胶囊", "Embedded Taskbar Pill"),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.taskbar_capsule.enabled,
                i18n.pick("在 Windows 任务栏内嵌信息胶囊", "Embed info pill inside Windows taskbar"),
                p,
            ) {
                app.save_config();
            }

            if app.config.taskbar_capsule.enabled {
                setting_row(ui, i18n.pick("嵌入位置", "Dock Position"), p, |ui| {
                    if pill_selector(
                        ui,
                        &[
                            (TaskbarCapsuleDock::TrayLeft, i18n.pick("托盘左侧", "Left of Tray")),
                            (
                                TaskbarCapsuleDock::TaskbarLeft,
                                i18n.pick("任务栏左侧", "Taskbar Left"),
                            ),
                        ],
                        &mut app.config.taskbar_capsule.dock,
                        p,
                    ) {
                        app.save_config();
                    }
                });

                if toggle_switch_row(
                    ui,
                    &mut app.config.taskbar_capsule.show_weather,
                    i18n.pick("轮播天气信息", "Show weather in pill"),
                    p,
                ) {
                    app.save_config();
                }
                if toggle_switch_row(
                    ui,
                    &mut app.config.taskbar_capsule.show_tasks,
                    i18n.pick("轮播今日日程与待办", "Show today's tasks & events"),
                    p,
                ) {
                    app.save_config();
                }
                if toggle_switch_row(
                    ui,
                    &mut app.config.taskbar_capsule.show_focus,
                    i18n.pick("轮播专注倒计时", "Show focus timer"),
                    p,
                ) {
                    app.save_config();
                }

                setting_row(ui, i18n.pick("轮播 / 微调", "Interval / Offset"), p, |ui| {
                    if ui
                        .add(
                            egui::DragValue::new(&mut app.config.taskbar_capsule.rotate_secs)
                                .range(3..=60)
                                .suffix(i18n.pick(" 秒", "s")),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(i18n.pick("水平偏移", "X"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    if ui
                        .add(
                            egui::DragValue::new(&mut app.config.taskbar_capsule.offset_x)
                                .range(-240..=240)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        app.save_config();
                    }
                    if app.config.taskbar_capsule.offset_x != 0
                        && surface_button(ui, None, i18n.pick("重置", "Reset"), true, p).clicked()
                    {
                        app.config.taskbar_capsule.offset_x = 0;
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
        i18n.pick("桌面日历插件", "Calendar Desktop Widget"),
        |ui| {
            let mut widget_on = app.config.widget.enabled;
            if toggle_switch_row(
                ui,
                &mut widget_on,
                i18n.pick("启用桌面日历插件", "Enable Calendar Widget"),
                p,
            ) {
                app.set_desktop_widget_enabled(widget_on);
            }

            setting_row(ui, i18n.pick("默认视图", "Default View"), p, |ui| {
                if pill_selector(
                    ui,
                    &[
                        (DesktopCalendarViewMode::Month, i18n.pick("月视图", "Month")),
                        (DesktopCalendarViewMode::Week, i18n.pick("周视图", "Week")),
                        (DesktopCalendarViewMode::Day, i18n.pick("天视图", "Day")),
                    ],
                    &mut app.config.widget.view_mode,
                    p,
                ) {
                    app.save_config();
                }
            });

            if toggle_switch_row(
                ui,
                &mut app.config.widget.pin_to_desktop,
                i18n.pick("贴附桌面底层", "Pin to desktop layer"),
                p,
            ) {
                app.widget_style_applied = false;
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.widget.locked,
                i18n.pick("锁定位置与大小", "Lock position & size"),
                p,
            ) {
                app.widget_style_applied = false;
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.widget.click_through_when_locked,
                i18n.pick("锁定时鼠标穿透", "Click-through when locked"),
                p,
            ) {
                app.widget_style_applied = false;
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.widget.hover_reveal_top_bar,
                i18n.pick("悬停显示顶栏按钮", "Hover-reveal top bar"),
                p,
            ) {
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.widget.hide_top_bar,
                i18n.pick("隐藏顶栏", "Hide top bar"),
                p,
            ) {
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.widget.show_tasks,
                i18n.pick("显示待办清单", "Show tasks list"),
                p,
            ) {
                app.save_config();
            }

            let w_slider_w = (ui.available_width() - 180.0).clamp(140.0, 240.0);
            setting_row(ui, i18n.pick("不透明度", "Opacity"), p, |ui| {
                let lbl = format_opacity_pct(app.config.widget.opacity as f64, is_zh);
                if modern_slider(
                    ui,
                    &mut app.config.widget.opacity,
                    crate::config::WIDGET_OPACITY_MIN..=1.0,
                    Some(0.01),
                    w_slider_w,
                    &lbl,
                    p,
                ) {
                    app.widget_style_applied = false;
                    app.save_config();
                }
            });
            setting_row(ui, i18n.pick("字体缩放", "Font Scale"), p, |ui| {
                let lbl = format!("{:.0}%", app.config.widget.font_scale * 100.0);
                if modern_slider(
                    ui,
                    &mut app.config.widget.font_scale,
                    0.85..=1.35,
                    Some(0.05),
                    w_slider_w,
                    &lbl,
                    p,
                ) {
                    app.save_config();
                }
            });
            setting_row(ui, i18n.pick("窗口位置", "Position"), p, |ui| {
                if surface_button(
                    ui,
                    Some(Icon::MapPin),
                    i18n.pick("归位到主屏", "Reset to Primary"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.reset_widget_position(ctx);
                }
            });
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("桌面四象限插件", "Quadrant Desktop Widget"),
        |ui| {
            let mut quad_on = app.config.quadrant_widget.enabled;
            if toggle_switch_row(
                ui,
                &mut quad_on,
                i18n.pick("启用四象限插件", "Enable Quadrant Widget"),
                p,
            ) {
                app.set_quadrant_widget_enabled(quad_on);
            }
            if toggle_switch_row(
                ui,
                &mut app.config.quadrant_widget.pin_to_desktop,
                i18n.pick("贴附桌面底层", "Pin to desktop layer"),
                p,
            ) {
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.quadrant_widget.locked,
                i18n.pick("锁定位置与大小", "Lock position & size"),
                p,
            ) {
                app.quadrant_widget_style_applied = false;
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.quadrant_widget.hover_reveal_top_bar,
                i18n.pick("悬停显示顶栏按钮", "Hover-reveal top bar"),
                p,
            ) {
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.quadrant_widget.hide_top_bar,
                i18n.pick("隐藏顶栏", "Hide top bar"),
                p,
            ) {
                app.save_config();
            }
            let q_slider_w = (ui.available_width() - 180.0).clamp(140.0, 240.0);
            setting_row(ui, i18n.pick("不透明度", "Opacity"), p, |ui| {
                let lbl = format_opacity_pct(app.config.quadrant_widget.opacity as f64, is_zh);
                if modern_slider(
                    ui,
                    &mut app.config.quadrant_widget.opacity,
                    crate::config::WIDGET_OPACITY_MIN..=1.0,
                    Some(0.01),
                    q_slider_w,
                    &lbl,
                    p,
                ) {
                    app.quadrant_widget_style_applied = false;
                    app.save_config();
                }
            });
            setting_row(ui, i18n.pick("字体缩放", "Font Scale"), p, |ui| {
                let lbl = format!("{:.0}%", app.config.quadrant_widget.font_scale * 100.0);
                if modern_slider(
                    ui,
                    &mut app.config.quadrant_widget.font_scale,
                    0.85..=1.35,
                    Some(0.05),
                    q_slider_w,
                    &lbl,
                    p,
                ) {
                    app.save_config();
                }
            });
            setting_row(ui, i18n.pick("窗口位置", "Position"), p, |ui| {
                if surface_button(
                    ui,
                    Some(Icon::MapPin),
                    i18n.pick("归位到主屏", "Reset to Primary"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.reset_quadrant_widget_position(ctx);
                }
            });
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("护眼与久坐休息提醒", "Eye-Care & Posture Break"),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.eye_care_enabled,
                i18n.pick(
                    "开启 20-20-20 护眼与久坐提醒（顶部柔光横幅，0 额外窗口）",
                    "Enable 20-20-20 eye-care & posture break alerts (0 extra windows)",
                ),
                p,
            ) {
                app.eye_care_since = std::time::Instant::now();
                app.eye_care_prompt_open = false;
                app.save_config();
            }

            if app.config.eye_care_enabled {
                setting_row(ui, i18n.pick("提醒间隔", "Interval"), p, |ui| {
                    for mins in [20u32, 30, 45, 60] {
                        let active = app.config.eye_care_interval_mins == mins;
                        if pill_chip(ui, &format!("{mins}m"), active, p).clicked() {
                            app.config.eye_care_interval_mins = mins;
                            app.eye_care_since = std::time::Instant::now();
                            app.save_config();
                        }
                    }
                    if surface_button(ui, None, i18n.pick("立即测试", "Test Now"), true, p)
                        .clicked()
                    {
                        app.eye_care_prompt_open = true;
                        app.eye_care_paused_day = None;
                    }
                });
            }
        },
    );
}

fn render_data_tab(app: &mut DeskDoApp, ui: &mut egui::Ui, p: Palette) {
    let i18n = app.i18n();
    let is_zh = i18n.is_zh();

    section_card(
        ui,
        p,
        i18n.pick("软件更新", "Software Update"),
        |ui| {
            let state_snapshot = app.update_state.clone();
            let is_busy = state_snapshot.is_busy();

            // 1. Current version + live status badge
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                egui::Frame::NONE
                    .fill(p.accent_soft)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                .size(12.0)
                                .strong()
                                .color(p.accent),
                        );
                    });

                match &state_snapshot {
                    crate::updater::UpdateState::Idle => {
                        ui.label(
                            RichText::new(i18n.pick(
                                "从 GitHub Releases 自动获取最新版本",
                                "Download latest releases directly from GitHub",
                            ))
                            .size(12.0)
                            .color(p.text_secondary),
                        );
                    }
                    crate::updater::UpdateState::Checking => {
                        ui.label(
                            RichText::new(i18n.pick(
                                "正在检查 GitHub 最新版本...",
                                "Checking GitHub for updates...",
                            ))
                            .size(12.0)
                            .color(p.accent),
                        );
                    }
                    crate::updater::UpdateState::UpToDate { checked_at } => {
                        let txt = if is_zh {
                            format!("✓ 当前已是最新版本（{checked_at} 检查）")
                        } else {
                            format!("✓ Up to date (checked at {checked_at})")
                        };
                        ui.label(RichText::new(txt).size(12.0).color(p.success));
                    }
                    crate::updater::UpdateState::Available(info) => {
                        let size_str = info
                            .asset_size
                            .map(|b| format!(" · {:.1} MB", b as f64 / 1_048_576.0))
                            .unwrap_or_default();
                        let txt = if is_zh {
                            format!("发现新版本 {}{size_str}", info.tag_name)
                        } else {
                            format!("New version {} available{size_str}", info.tag_name)
                        };
                        ui.label(RichText::new(txt).size(12.0).strong().color(p.accent));
                    }
                    crate::updater::UpdateState::Downloading {
                        info,
                        downloaded,
                        total,
                        via_proxy,
                    } => {
                        let route = if *via_proxy {
                            i18n.pick("代理加速", "Proxy")
                        } else {
                            i18n.pick("GitHub 直连", "Direct")
                        };
                        let txt = match total {
                            Some(t) if *t > 0 => format!(
                                "{} {} · {:.1} / {:.1} MB ({:.0}%) · {}",
                                i18n.pick("正在下载", "Downloading"),
                                info.tag_name,
                                *downloaded as f64 / 1_048_576.0,
                                *t as f64 / 1_048_576.0,
                                (*downloaded as f64 / *t as f64 * 100.0).clamp(0.0, 100.0),
                                route
                            ),
                            _ => format!(
                                "{} {} · {:.1} MB · {}",
                                i18n.pick("正在下载", "Downloading"),
                                info.tag_name,
                                *downloaded as f64 / 1_048_576.0,
                                route
                            ),
                        };
                        ui.label(RichText::new(txt).size(12.0).color(p.accent));
                    }
                    crate::updater::UpdateState::ReadyToRestart { info, .. } => {
                        let txt = if is_zh {
                            format!(
                                "✓ {} 已下载就绪，重启后自动替换并删除旧版本",
                                info.tag_name
                            )
                        } else {
                            format!(
                                "✓ {} ready — restart to replace & delete old version",
                                info.tag_name
                            )
                        };
                        ui.label(RichText::new(txt).size(12.0).strong().color(p.success));
                    }
                    crate::updater::UpdateState::Error(err) => {
                        let prefix = i18n.pick("更新失败：", "Update failed: ");
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{prefix}{err}"))
                                    .size(12.0)
                                    .color(p.danger),
                            )
                            .wrap(),
                        );
                    }
                }
            });

            // 2. Smooth download progress bar
            if let crate::updater::UpdateState::Downloading {
                downloaded, total, ..
            } = &state_snapshot
            {
                let frac = match total {
                    Some(t) if *t > 0 => (*downloaded as f32 / *t as f32).clamp(0.02, 1.0),
                    _ => 0.35,
                };
                let (bar_rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 6.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(
                    bar_rect,
                    CornerRadius::same(3),
                    Palette::with_alpha(p.border, 0.55),
                );
                let fill_rect = Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new((bar_rect.width() * frac).max(6.0), bar_rect.height()),
                );
                ui.painter()
                    .rect_filled(fill_rect, CornerRadius::same(3), p.accent);
            }

            // 3. Action buttons (Check / Download / Restart to Update / Release page)
            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if let crate::updater::UpdateState::ReadyToRestart { info, staged_path } =
                    &state_snapshot
                {
                    let restart_label = if is_zh {
                        format!("重启更新至 {}", info.tag_name)
                    } else {
                        format!("Restart & Update to {}", info.tag_name)
                    };
                    if accent_button(ui, Some(Icon::Sync), &restart_label, p).clicked() {
                        app.restart_to_apply_update();
                    }
                    if !crate::updater::is_exe_dir_writable()
                        && surface_button(
                            ui,
                            Some(Icon::ExternalLink),
                            i18n.pick("打开下载目录", "Open Folder"),
                            true,
                            p,
                        )
                        .clicked()
                    {
                        if let Some(dir) = staged_path.parent() {
                            let _ = open::that(dir);
                        }
                    }
                } else if let crate::updater::UpdateState::Available(info) = &state_snapshot {
                    let dl_label = if is_zh {
                        format!("下载更新 {}", info.tag_name)
                    } else {
                        format!("Download {}", info.tag_name)
                    };
                    if accent_button(ui, Some(Icon::Download), &dl_label, p).clicked() {
                        app.trigger_download_update(info.clone());
                    }
                }

                if surface_button(
                    ui,
                    Some(Icon::Sync),
                    if matches!(state_snapshot, crate::updater::UpdateState::Checking) {
                        i18n.pick("检查中...", "Checking...")
                    } else {
                        i18n.pick("检查更新", "Check for Updates")
                    },
                    !is_busy,
                    p,
                )
                .clicked()
                {
                    app.trigger_check_for_update(true);
                }

                let release_url = match &state_snapshot {
                    crate::updater::UpdateState::Available(info)
                    | crate::updater::UpdateState::Downloading { info, .. }
                    | crate::updater::UpdateState::ReadyToRestart { info, .. } => {
                        info.html_url.clone()
                    }
                    _ => format!(
                        "https://github.com/{}/releases",
                        crate::updater::GITHUB_REPO
                    ),
                };
                if surface_button(
                    ui,
                    Some(Icon::ExternalLink),
                    i18n.pick("GitHub Releases", "GitHub Releases"),
                    true,
                    p,
                )
                .clicked()
                {
                    let _ = open::that(&release_url);
                }
            });

            // 4. Optional concise release notes preview when a new version is found
            if let crate::updater::UpdateState::Available(info)
            | crate::updater::UpdateState::ReadyToRestart { info, .. } = &state_snapshot
            {
                let trimmed_notes = info.notes.trim();
                if !trimmed_notes.is_empty() {
                    let preview: String = trimmed_notes
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .take(5)
                        .collect::<Vec<_>>()
                        .join("\n");
                    egui::Frame::NONE
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0_f32, p.hairline))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.add(
                                egui::Label::new(
                                    RichText::new(preview).size(12.0).color(p.text_secondary),
                                )
                                .wrap(),
                            );
                        });
                }
            }

            let (div, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter()
                .rect_filled(div, CornerRadius::ZERO, p.hairline);

            // 5. Auto-check & GitHub download proxy configuration
            if toggle_switch_row(
                ui,
                &mut app.config.update.auto_check_on_startup,
                i18n.pick("每次打开时自动检查新版本", "Check for updates every time DeskDo opens"),
                p,
            ) {
                app.save_config();
            }

            if toggle_switch_row(
                ui,
                &mut app.config.update.use_github_proxy,
                i18n.pick("使用 GitHub 下载加速代理", "Use GitHub download proxy mirror"),
                p,
            ) {
                app.save_config();
            }

            if app.config.update.use_github_proxy {
                setting_row(ui, i18n.pick("代理网址", "Proxy URL"), p, |ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut app.config.update.github_proxy_url)
                            .desired_width(240.0)
                            .hint_text(soft_hint(crate::updater::DEFAULT_GITHUB_PROXY, 12.0, p)),
                    );
                    if edit.changed() {
                        app.save_config();
                    }
                    if pill_chip(
                        ui,
                        "gh-proxy.com",
                        app.config.update.github_proxy_url.trim()
                            == crate::updater::DEFAULT_GITHUB_PROXY,
                        p,
                    )
                    .clicked()
                    {
                        app.config.update.github_proxy_url =
                            crate::updater::DEFAULT_GITHUB_PROXY.to_string();
                        app.save_config();
                    }
                    if pill_chip(
                        ui,
                        "ghfast.top",
                        app.config.update.github_proxy_url.trim() == "https://ghfast.top/",
                        p,
                    )
                    .clicked()
                    {
                        app.config.update.github_proxy_url = "https://ghfast.top/".to_string();
                        app.save_config();
                    }
                });
                ui.label(
                    RichText::new(i18n.pick(
                        "支持任意前缀镜像（如 https://gh-proxy.com/）或 {url} 模板；失败时自动切换备用镜像并回退直连 GitHub。",
                        "Supports any prefix mirror or {url} template; auto-fails over across backup mirrors and direct GitHub.",
                    ))
                    .size(12.0)
                    .color(p.muted),
                );
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("数据目录与备份", "Data Directory & Backup"),
        |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.data_dir_input)
                        .desired_width(270.0)
                        .hint_text(soft_hint(r"D:\DeskDo\data", 12.0, p)),
                );
                if surface_button(
                    ui,
                    None,
                    i18n.pick("应用并迁移", "Apply"),
                    !app.data_dir_input.trim().is_empty(),
                    p,
                )
                .clicked()
                {
                    let target = std::path::PathBuf::from(app.data_dir_input.trim());
                    app.apply_custom_data_dir(target, true);
                }
                if surface_button(ui, None, i18n.pick("默认目录", "Default"), true, p).clicked() {
                    if let Some(def_dir) = crate::storage::LocalStore::default_exe_data_dir() {
                        app.apply_custom_data_dir(def_dir, false);
                    }
                }
                if surface_button(ui, None, i18n.pick("打开目录", "Open"), true, p).clicked() {
                    let _ = open::that(app.store.data_dir());
                }
                if surface_button(ui, None, i18n.pick("查看日志", "Log"), true, p).clicked() {
                    let log_file = app.store.data_dir().join(crate::logging::LOG_FILE_NAME);
                    let _ = open::that(log_file);
                }
            });
            ui.add(
                egui::Label::new(
                    RichText::new(app.store.data_dir().display().to_string())
                        .size(12.0)
                        .color(p.muted),
                )
                .wrap(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if surface_button(
                    ui,
                    Some(Icon::Download),
                    i18n.pick("备份快照", "Export Backup"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.export_backup_json();
                }
                if surface_button(
                    ui,
                    Some(Icon::Sync),
                    i18n.pick("恢复最近备份", "Restore Latest"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.restore_latest_backup();
                }
                if surface_button(
                    ui,
                    Some(Icon::Trash),
                    i18n.pick("清理已完成任务", "Clear Completed"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.clear_completed_tasks();
                }
            });
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick(
            "开放格式导入 / 导出（todo.txt / CSV / .ics）",
            "Standard Format Interop (todo.txt / CSV / .ics)",
        ),
        |ui| {
            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if surface_button(
                    ui,
                    Some(Icon::Download),
                    i18n.pick("导出 todo.txt", "Export todo.txt"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.export_interop_file("todo_txt");
                }
                if surface_button(
                    ui,
                    Some(Icon::Download),
                    i18n.pick("导出工时 CSV", "Export CSV"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.export_interop_file("csv");
                }
                if surface_button(
                    ui,
                    Some(Icon::Download),
                    i18n.pick("导出日历 .ics", "Export .ics"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.export_interop_file("ics");
                }
                if surface_button(
                    ui,
                    Some(Icon::Download),
                    i18n.pick("导出周报 MD", "Export Weekly MD"),
                    true,
                    p,
                )
                .clicked()
                {
                    app.export_interop_file("weekly_md");
                }
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("导出完整快照 (.json)", "Export Full Backup (.json)"),
                    p,
                )
                .on_hover_text(i18n.pick(
                    "单文件完整备份配置、任务、日程、习惯与番茄统计（不含 OAuth/WebDAV 密文凭据）",
                    "Single-file portable backup of config, tasks, events, habits & focus stats (excludes secrets)",
                ))
                .clicked()
                {
                    app.export_interop_file("full_backup");
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add(
                    egui::TextEdit::singleline(&mut app.interop_import_path)
                        .desired_width(250.0)
                        .hint_text(soft_hint(
                            i18n.pick(
                                "选择或粘贴 .json / .txt / .csv / .ics 路径",
                                "Path to .json / .txt / .csv / .ics",
                            ),
                            12.0,
                            p,
                        )),
                );
                if surface_button(
                    ui,
                    Some(Icon::List),
                    i18n.pick("浏览", "Browse"),
                    true,
                    p,
                )
                .clicked()
                {
                    if let Some(path) = crate::platform::pick_open_file_path(
                        i18n.pick("选择要导入的任务、日程或完整备份文件", "Select file to import"),
                        "DeskDo Import (*.json;*.txt;*.csv;*.ics)",
                        "*.json;*.txt;*.csv;*.ics",
                    ) {
                        app.interop_import_path = path.to_string_lossy().to_string();
                    }
                }
                if accent_button(ui, Some(Icon::Plus), i18n.pick("导入", "Import"), p).clicked() {
                    let trimmed = app.interop_import_path.trim().trim_matches('"');
                    if trimmed.is_empty() {
                        app.set_banner(
                            i18n.pick("请先选择或填写要导入的文件路径", "Please select a file path first")
                                .to_string(),
                        );
                    } else {
                        let path = std::path::PathBuf::from(trimmed);
                        let ext = path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let fmt = match ext.as_str() {
                            "json" => "full_backup",
                            "csv" => "csv",
                            "ics" => "ics",
                            _ => "todo_txt",
                        };
                        app.import_interop_file(fmt, &path);
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if surface_button(
                    ui,
                    Some(Icon::Sync),
                    i18n.pick("恢复完整快照 (.json)", "Restore Full Backup (.json)"),
                    true,
                    p,
                )
                .on_hover_text(i18n.pick(
                    "从 deskdo_backup_*.json 一键恢复全部配置、任务、日程与习惯（自动保留本机密钥）",
                    "Restore config, tasks, events & habits from deskdo_backup_*.json (keeps local secrets)",
                ))
                .clicked()
                {
                    if let Some(path) = crate::platform::pick_open_file_path(
                        i18n.pick("选择 DeskDo 完整备份快照 (.json)", "Select DeskDo Full Backup (.json)"),
                        "DeskDo Backup (*.json)",
                        "*.json",
                    ) {
                        app.interop_import_path = path.to_string_lossy().to_string();
                        app.import_interop_file("full_backup", &path);
                    }
                }
                if surface_button(
                    ui,
                    Some(Icon::Plus),
                    i18n.pick("浏览导入 todo.txt", "Pick todo.txt"),
                    true,
                    p,
                )
                .clicked()
                {
                    if let Some(path) = crate::platform::pick_open_file_path(
                        i18n.pick("选择 todo.txt 文件", "Select todo.txt"),
                        "todo.txt (*.txt)",
                        "*.txt",
                    ) {
                        app.interop_import_path = path.to_string_lossy().to_string();
                        app.import_interop_file("todo_txt", &path);
                    }
                }
                if surface_button(
                    ui,
                    Some(Icon::Plus),
                    i18n.pick("浏览导入 CSV", "Pick CSV"),
                    true,
                    p,
                )
                .clicked()
                {
                    if let Some(path) = crate::platform::pick_open_file_path(
                        i18n.pick("选择 CSV 任务文件", "Select CSV"),
                        "CSV (*.csv)",
                        "*.csv",
                    ) {
                        app.interop_import_path = path.to_string_lossy().to_string();
                        app.import_interop_file("csv", &path);
                    }
                }
                if surface_button(
                    ui,
                    Some(Icon::Plus),
                    i18n.pick("浏览导入 .ics", "Pick .ics"),
                    true,
                    p,
                )
                .clicked()
                {
                    if let Some(path) = crate::platform::pick_open_file_path(
                        i18n.pick("选择 iCalendar (.ics) 文件", "Select .ics"),
                        "iCalendar (*.ics)",
                        "*.ics",
                    ) {
                        app.interop_import_path = path.to_string_lossy().to_string();
                        app.import_interop_file("ics", &path);
                    }
                }
            });
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick(
            "本机 REST API & AI MCP 服务（仅限 127.0.0.1）",
            "Localhost REST API & AI MCP Server (127.0.0.1 only)",
        ),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.local_api.enabled,
                i18n.pick(
                    "启用本机 REST + MCP 服务（默认关闭，关闭时 0 线程 / 0 KB 内存）",
                    "Enable Local REST + MCP Server (0 threads / 0 KB RAM when off)",
                ),
                p,
            ) {
                app.save_config();
                app.sync_local_api_lifecycle();
            }

            if app.config.local_api.enabled {
                setting_row(ui, i18n.pick("端口 / 令牌", "Port / Token"), p, |ui| {
                    let mut port_val = app.config.local_api.port;
                    if ui
                        .add(
                            egui::DragValue::new(&mut port_val)
                                .range(1024..=65535)
                                .speed(1.0),
                        )
                        .changed()
                    {
                        app.config.local_api.port = port_val;
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.local_api.auth_token)
                            .desired_width(155.0)
                            .hint_text(soft_hint(
                                i18n.pick("可选 Bearer Token", "Optional Bearer Token"),
                                12.0,
                                p,
                            )),
                    );
                    if accent_button(ui, Some(Icon::Check), i18n.pick("应用", "Apply"), p).clicked()
                    {
                        app.save_config();
                        app.sync_local_api_lifecycle();
                    }
                });

                let endpoint = format!("http://127.0.0.1:{}", app.config.local_api.port);
                if let Some(ref err) = app.local_api_error {
                    ui.label(RichText::new(err).size(12.0).color(p.danger));
                } else if app.local_api_server.is_some() {
                    ui.label(
                        RichText::new(if is_zh {
                            format!("✓ 已监听 {endpoint}  ·  REST: /api/v1/today  ·  MCP: /mcp")
                        } else {
                            format!("✓ Listening on {endpoint}  ·  REST: /api/v1/today  ·  MCP: /mcp")
                        })
                        .size(12.0)
                        .color(p.success),
                    );
                }

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if surface_button(
                        ui,
                        Some(Icon::Copy),
                        i18n.pick("复制 MCP 配置 JSON", "Copy MCP JSON"),
                        true,
                        p,
                    )
                    .clicked()
                    {
                        let mcp_json = serde_json::json!({
                            "mcpServers": {
                                "deskdo": {
                                    "url": format!("{endpoint}/mcp"),
                                    "headers": if app.config.local_api.auth_token.trim().is_empty() {
                                        serde_json::json!({})
                                    } else {
                                        serde_json::json!({
                                            "Authorization": format!("Bearer {}", app.config.local_api.auth_token.trim())
                                        })
                                    }
                                }
                            }
                        });
                        if let Ok(pretty) = serde_json::to_string_pretty(&mcp_json) {
                            ui.ctx().copy_text(pretty);
                            app.set_banner(
                                i18n.pick("已复制 MCP JSON 配置到剪贴板", "Copied MCP JSON config")
                                    .to_string(),
                            );
                        }
                    }
                });
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("启动与提醒", "Startup & Reminders"),
        |ui| {
            if toggle_switch_row(
                ui,
                &mut app.config.start_with_windows,
                i18n.pick("开机静默自启（隐藏到系统托盘）", "Start minimized with Windows"),
                p,
            ) {
                match platform::set_autostart_enabled(app.config.start_with_windows) {
                    Ok(()) => app.save_config(),
                    Err(e) => {
                        app.config.start_with_windows = false;
                        app.set_banner(e);
                    }
                }
            }
            if toggle_switch_row(
                ui,
                &mut app.config.minimize_to_tray_on_close,
                i18n.pick("关闭窗口时最小化到托盘", "Minimize to tray on close"),
                p,
            ) {
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.enable_desktop_reminders,
                i18n.pick("开启日程与任务提醒", "Enable desktop reminders"),
                p,
            ) {
                app.save_config();
            }
            if toggle_switch_row(
                ui,
                &mut app.config.enable_reminder_sound,
                i18n.pick("提醒与专注结束播放柔和提示音", "Play soft chime on reminders & Pomodoro"),
                p,
            ) {
                app.save_config();
                if app.config.enable_reminder_sound {
                    platform::play_notification_chime();
                }
            }
        },
    );

    ui.add_space(10.0);

    section_card(
        ui,
        p,
        i18n.pick("快捷键", "Shortcuts"),
        |ui| {
            let (qa_hk, tm_hk, _) = platform::global_hotkey_status();
            ui.spacing_mut().interact_size.y = 26.0;
            egui::Grid::new("deskdo_shortcuts_grid")
                .num_columns(2)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(i18n.pick("全局快速添加", "Global Quick Add"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add(
                            egui::TextEdit::singleline(&mut app.config.shortcuts.quick_add_global)
                                .desired_width(160.0),
                        );
                        render_hotkey_status_badge(ui, qa_hk, &i18n, p);
                    });
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("全局显示/隐藏", "Global Toggle"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add(
                            egui::TextEdit::singleline(&mut app.config.shortcuts.toggle_main_global)
                                .desired_width(160.0),
                        );
                        render_hotkey_status_badge(ui, tm_hk, &i18n, p);
                    });
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("快速添加", "Quick Add"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.shortcuts.quick_add_in_app)
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("搜索任务", "Search"))
                            .size(12.0)
                            .color(p.text_secondary),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut app.config.shortcuts.search_in_app)
                            .desired_width(160.0),
                    );
                    ui.end_row();

                    ui.label(
                        RichText::new(i18n.pick("命令面板", "Command Palette"))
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

            ui.add_space(4.0);
            ui.spacing_mut().interact_size.y = 28.0;
            ui.horizontal_wrapped(|ui| {
                if accent_button(
                    ui,
                    Some(Icon::Check),
                    i18n.pick("保存快捷键", "Apply"),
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
                    app.set_banner(i18n.pick("快捷键已生效", "Shortcuts applied"));
                }
                if surface_button(
                    ui,
                    None,
                    i18n.pick("恢复默认", "Reset"),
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
                    app.set_banner(i18n.pick("已恢复默认快捷键", "Restored defaults"));
                }
            });
        },
    );
}

fn render_hotkey_status_badge(ui: &mut egui::Ui, status: u8, i18n: &crate::ui::I18n, p: Palette) {
    let (label, color) = match status {
        platform::HOTKEY_STATUS_OK => (i18n.pick("已生效", "Active"), p.accent),
        platform::HOTKEY_STATUS_CONFLICT => (
            i18n.pick("冲突：已被其他程序占用", "Conflict: in use by another app"),
            p.danger,
        ),
        platform::HOTKEY_STATUS_INVALID => (
            i18n.pick("格式无效", "Invalid format"),
            p.warning,
        ),
        _ => return,
    };
    egui::Frame::NONE
        .fill(Palette::with_alpha(color, 0.14))
        .stroke(Stroke::new(1.0_f32, Palette::with_alpha(color, 0.36)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.0).color(color));
        });
}

/// Vertically dead-centered setting row (fixed 28px baseline alignment between label and controls).
fn setting_row(
    ui: &mut egui::Ui,
    label: &str,
    p: Palette,
    add_controls: impl FnOnce(&mut egui::Ui),
) {
    ui.spacing_mut().interact_size.y = 28.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let g = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(12.0),
            p.text_secondary,
        );
        let (r, _) = ui.allocate_exact_size(Vec2::new(g.size().x.max(82.0), 28.0), Sense::hover());
        ui.painter().galley(
            Pos2::new(r.left(), r.center().y - g.size().y * 0.5),
            g,
            p.text_secondary,
        );
        add_controls(ui);
    });
}

fn section_card(
    ui: &mut egui::Ui,
    p: Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let resp = egui::Frame::NONE
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0_f32, p.hairline))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .font(crate::theme::semibold_font(14.0))
                    .color(p.text),
            );
            ui.add_space(7.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            add_contents(ui);
        })
        .response;
    // Win11 Fluent subtle 1px top-edge highlight rim
    let r = resp.rect;
    ui.painter().line_segment(
        [
            Pos2::new(r.left() + 12.0, r.top() + 0.5),
            Pos2::new(r.right() - 12.0, r.top() + 0.5),
        ],
        Stroke::new(1.0_f32, p.glass_rim),
    );
}
