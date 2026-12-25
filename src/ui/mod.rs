pub mod components;
pub mod desktop_widget;
pub mod icon;
pub mod icons;
pub mod main_window;
pub mod quick_add;
pub mod settings;

use crate::config::AppConfig;
use crate::google::sync::{spawn_sync_worker, SyncCommand, SyncEvent, SyncRequestContext};
use crate::i18n::I18n;
use crate::model::{
    sample_data, CachedData, MainTab, PendingUndo, SidebarFilter, SyncStatus, TaskPriority,
    TaskStatus,
};
use crate::platform::{self, PlatformEvent, WIDGET_WINDOW_TITLE};
use crate::storage::LocalStore;
use crate::theme::Palette;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Utc};
use eframe::egui;
use std::sync::Arc;
use std::time::{Duration as StdDuration, Instant};
use tokio::sync::mpsc::UnboundedSender;

/// Embedded 824 KB Noto Sans CJK SC subset (3,755 GB2312 Level-1 Hanzi + ASCII + Latin + Punctuation)
/// mapped directly from read-only static binary memory (zero heap allocation, replaces 24 MB msyh.ttc).
static NOTO_SC_SUBSET: &[u8] = include_bytes!("../../assets/noto_sc_subset.otf");

pub struct TaskEditDraft {
    pub task_id: String,
    pub title: String,
    pub notes: String,
    pub due_text: String,
    pub time_text: String,
    pub priority: TaskPriority,
}

#[derive(Default)]
pub struct QuickAddState {
    pub open: bool,
    pub focus_requested: bool,
    pub input: String,
    pub create_as_event: bool,
    pub selected_list_id: Option<String>,
    pub selected_calendar_id: Option<String>,
    pub manual_date: Option<NaiveDate>,
    pub manual_time: Option<NaiveTime>,
    pub manual_priority: Option<TaskPriority>,
    pub notes: String,
}

pub struct DeskDoApp {
    pub store: LocalStore,
    pub config: AppConfig,
    pub cache: CachedData,
    pub sync_status: SyncStatus,
    pub sync_tx: UnboundedSender<SyncCommand>,
    pub sync_rx: std::sync::mpsc::Receiver<SyncEvent>,
    pub platform_rx: std::sync::mpsc::Receiver<PlatformEvent>,

    // Navigation & UI state
    pub main_visible: bool,
    pub active_tab: MainTab,
    pub sidebar_filter: SidebarFilter,
    pub search_query: String,
    pub focus_search_requested: bool,
    pub show_settings: bool,
    pub show_oauth_wizard: bool,
    pub oauth_json_paste: String,
    pub new_list_name: String,
    pub inline_list_quick_add: String,

    // Calendar state
    pub main_calendar_month: NaiveDate,
    pub main_selected_date: NaiveDate,
    pub widget_calendar_month: NaiveDate,
    pub widget_selected_date: NaiveDate,
    pub widget_quick_task_input: String,

    // Editing & modals
    pub quick_add: QuickAddState,
    pub edit_draft: Option<TaskEditDraft>,
    pub pending_undo: Option<PendingUndo>,
    pub status_banner: Option<(String, Instant)>,

    // Timers & lightweight housekeeping
    pub last_auto_sync: Instant,
    pub widget_style_applied: bool,
    pub initial_ram_trimmed: bool,
    pub frame_count: u32,
    pub should_quit: bool,
}

impl DeskDoApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_minimized: bool) -> Self {
        let store = LocalStore::new(LocalStore::default_dir())
            .expect("failed to initialize DeskDo local data directory");
        #[allow(unused_mut)]
        let mut config = store.load_config();
        #[cfg(windows)]
        {
            config.start_with_windows = platform::is_autostart_enabled();
        }
        let cache = store.load_cache();

        install_lightweight_fonts(&cc.egui_ctx, config.use_full_system_font);

        let repaint_ctx = cc.egui_ctx.clone();
        let repaint_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            repaint_ctx.request_repaint();
        });

        let (sync_tx, sync_rx) = spawn_sync_worker(Arc::clone(&repaint_cb));
        let platform_rx = platform::platform_services_receiver(repaint_cb);

        platform::set_widget_pin_watchdog(config.widget.enabled && config.widget.pin_to_desktop);

        let today = Local::now().date_naive();
        let first_of_month = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);

        let mut app = Self {
            store,
            config,
            cache,
            sync_status: SyncStatus::Idle,
            sync_tx,
            sync_rx,
            platform_rx,
            main_visible: !start_minimized,
            active_tab: MainTab::List,
            sidebar_filter: SidebarFilter::Today,
            search_query: String::new(),
            focus_search_requested: false,
            show_settings: false,
            show_oauth_wizard: false,
            oauth_json_paste: String::new(),
            new_list_name: String::new(),
            inline_list_quick_add: String::new(),
            main_calendar_month: first_of_month,
            main_selected_date: today,
            widget_calendar_month: first_of_month,
            widget_selected_date: today,
            widget_quick_task_input: String::new(),
            quick_add: QuickAddState::default(),
            edit_draft: None,
            pending_undo: None,
            status_banner: None,
            last_auto_sync: Instant::now(),
            widget_style_applied: false,
            initial_ram_trimmed: false,
            frame_count: 0,
            should_quit: false,
        };

        let (cid, _) = app.effective_google_credentials();
        if platform::has_saved_tokens() && !cid.is_empty() {
            app.trigger_sync();
        }

        if start_minimized {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        app
    }

    pub fn i18n(&self) -> I18n {
        I18n::new(self.config.language)
    }

    pub fn palette(&self) -> Palette {
        Palette::from_config(self.config.theme, self.config.accent)
    }

    pub fn save_config(&self) {
        platform::set_widget_pin_watchdog(
            self.config.widget.enabled && self.config.widget.pin_to_desktop,
        );
        if let Err(e) = self.store.save_config(&self.config) {
            tracing::error!("Failed to save config: {e}");
        }
    }

    pub fn save_cache(&self) {
        if let Err(e) = self.store.save_cache(&self.cache) {
            tracing::error!("Failed to save cache: {e}");
        }
    }

    /// Resolves OAuth credentials in priority order:
    /// 1) User-configured Client ID/Secret in Settings (or auto-imported JSON)
    /// 2) Build-time baked default Desktop OAuth Client ID/Secret (if compiled with CI secrets)
    pub fn effective_google_credentials(&self) -> (String, String) {
        let user_id = self.config.google_client_id.trim();
        if !user_id.is_empty() {
            return (
                user_id.to_string(),
                self.config.google_client_secret.trim().to_string(),
            );
        }
        if let Some(builtin_id) = crate::google::auth::builtin_google_client_id() {
            return (
                builtin_id.to_string(),
                crate::google::auth::builtin_google_client_secret()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        (String::new(), String::new())
    }

    /// One-click "Connect Google Account" flow:
    /// - If credentials exist (user or build-time default), immediately opens the browser for OAuth.
    /// - Otherwise, automatically scans Downloads & DeskDo folder for `client_secret_*.json`; if found,
    ///   imports it and launches the browser immediately!
    /// - If not found yet, opens Settings with the 1-click browser setup wizard expanded.
    pub fn connect_google_one_click(&mut self) {
        let (cid, _) = self.effective_google_credentials();
        if !cid.is_empty() {
            self.trigger_sign_in();
            return;
        }

        if let Some((id, secret, path)) =
            crate::google::auth::auto_detect_credentials_in_downloads(Some(self.store.data_dir()))
        {
            self.config.google_client_id = id;
            self.config.google_client_secret = secret;
            self.save_config();
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("client_secret.json");
            let msg = if self.i18n().is_zh() {
                format!("已自动导入 {fname}，正在拉起浏览器完成 Google 授权...")
            } else {
                format!("Auto-imported {fname}, launching browser for Google sign-in...")
            };
            self.set_banner(msg);
            self.show_oauth_wizard = false;
            self.trigger_sign_in();
            return;
        }

        self.show_settings = true;
        self.show_oauth_wizard = true;
    }

    pub fn build_sync_context(&self) -> SyncRequestContext {
        let (client_id, client_secret) = self.effective_google_credentials();
        SyncRequestContext {
            client_id,
            client_secret,
            calendar_read_only: self.config.calendar_read_only,
            hidden_calendar_ids: self.config.hidden_calendar_ids.clone(),
            anchor_date: self.main_calendar_month,
            local_priorities: self.cache.local_priorities.clone(),
            local_reminder_times: self.cache.local_reminder_times.clone(),
            pending_ops: self.cache.pending_ops.clone(),
        }
    }

    pub fn trigger_sign_in(&mut self) {
        let msg = self
            .i18n()
            .pick(
                "已拉起默认浏览器，请在浏览器中完成 Google 账号授权...",
                "Browser opened — please complete Google sign-in...",
            )
            .to_string();
        self.set_banner(msg);
        let ctx = self.build_sync_context();
        let _ = self.sync_tx.send(SyncCommand::SignIn(ctx));
    }

    pub fn trigger_sign_out(&mut self) {
        let _ = self.sync_tx.send(SyncCommand::SignOut);
    }

    pub fn trigger_sync(&mut self) {
        if !platform::has_saved_tokens() {
            return;
        }
        let ctx = self.build_sync_context();
        let _ = self.sync_tx.send(SyncCommand::SyncNow(ctx));
        self.last_auto_sync = Instant::now();
    }

    pub fn open_quick_add(&mut self, as_event: bool) {
        self.quick_add.open = true;
        self.quick_add.focus_requested = true;
        self.quick_add.create_as_event = as_event;
        if self.quick_add.selected_list_id.is_none() {
            self.quick_add.selected_list_id = self.cache.task_lists.first().map(|l| l.id.clone());
        }
        if self.quick_add.selected_calendar_id.is_none() {
            self.quick_add.selected_calendar_id = self
                .cache
                .calendars
                .iter()
                .find(|c| c.primary)
                .or_else(|| self.cache.calendars.first())
                .map(|c| c.id.clone());
        }
    }

    pub fn toggle_task_complete(&mut self, task_id: &str, undo_seconds: i64) {
        let Some(cur) = self.cache.tasks.iter().find(|t| t.id == task_id) else {
            return;
        };
        let next = match cur.status {
            TaskStatus::NeedsAction => TaskStatus::Completed,
            TaskStatus::Completed => TaskStatus::NeedsAction,
        };
        if let Some((title, prev)) = self.cache.set_task_status(task_id, next, true) {
            self.save_cache();
            if next == TaskStatus::Completed {
                self.pending_undo = Some(PendingUndo {
                    task_id: task_id.to_string(),
                    task_title: title,
                    previous_status: prev,
                    expires_at: Utc::now() + Duration::seconds(undo_seconds),
                });
            } else if self
                .pending_undo
                .as_ref()
                .is_some_and(|u| u.task_id == task_id)
            {
                self.pending_undo = None;
            }
            if platform::has_saved_tokens() {
                self.trigger_sync();
            }
        }
    }

    pub fn apply_undo(&mut self) {
        if let Some(undo) = self.pending_undo.take() {
            let _ = self
                .cache
                .set_task_status(&undo.task_id, undo.previous_status, true);
            self.save_cache();
            if platform::has_saved_tokens() {
                self.trigger_sync();
            }
        }
    }

    pub fn set_banner(&mut self, msg: impl Into<String>) {
        self.status_banner = Some((msg.into(), Instant::now()));
    }

    fn poll_sync_events(&mut self) {
        while let Ok(ev) = self.sync_rx.try_recv() {
            match ev {
                SyncEvent::StatusAuthenticating => self.sync_status = SyncStatus::Authenticating,
                SyncEvent::StatusSyncing => self.sync_status = SyncStatus::Syncing,
                SyncEvent::SignedIn => {
                    let msg = self
                        .i18n()
                        .pick("Google 账号登录成功，正在同步...", "Signed in to Google, syncing...")
                        .to_string();
                    self.set_banner(msg);
                }
                SyncEvent::SignedOut => {
                    self.sync_status = SyncStatus::Idle;
                    let _ = self.store.clear_cache();
                    self.cache = sample_data::build_demo_data();
                    self.edit_draft = None;
                    let msg = self
                        .i18n()
                        .pick(
                            "已退出 Google 账号并清除本地令牌与缓存",
                            "Signed out and cleared local tokens & cache",
                        )
                        .to_string();
                    self.set_banner(msg);
                    platform::trim_process_working_set();
                }
                SyncEvent::SyncSucceeded(snap) => {
                    self.sync_status = SyncStatus::Idle;
                    self.cache.account_email = snap.account_email;
                    self.cache.task_lists = snap.task_lists;
                    self.cache.tasks = snap.tasks;
                    self.cache.calendars = snap.calendars;
                    self.cache.events = snap.events;
                    self.cache.pending_ops = snap.remaining_pending_ops;
                    self.cache.last_sync_utc = Some(snap.synced_at);
                    self.cache.is_demo_data = false;
                    self.save_cache();
                }
                SyncEvent::Offline(msg) => self.sync_status = SyncStatus::Offline(msg),
                SyncEvent::SyncFailed(msg) => {
                    self.sync_status = SyncStatus::Error(msg.clone());
                    self.set_banner(msg);
                }
            }
        }
    }

    fn poll_platform_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.platform_rx.try_recv() {
            match ev {
                PlatformEvent::TrayOpenMain => {
                    self.main_visible = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                PlatformEvent::HotkeyToggleMain => {
                    self.main_visible = !self.main_visible;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.main_visible));
                    if self.main_visible {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    } else {
                        platform::trim_process_working_set();
                    }
                }
                PlatformEvent::TrayQuickAdd | PlatformEvent::HotkeyQuickAdd => {
                    self.main_visible = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    self.open_quick_add(false);
                }
                PlatformEvent::TrayToggleWidget => {
                    self.config.widget.enabled = !self.config.widget.enabled;
                    self.widget_style_applied = false;
                    self.save_config();
                }
                PlatformEvent::TrayToggleWidgetLock => {
                    self.config.widget.locked = !self.config.widget.locked;
                    self.widget_style_applied = false;
                    self.save_config();
                }
                PlatformEvent::TraySyncNow => self.trigger_sync(),
                PlatformEvent::TrayQuit => {
                    self.should_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::N)) {
            self.open_quick_add(false);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
            self.focus_search_requested = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Comma)) {
            self.show_settings = !self.show_settings;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::R)) {
            self.trigger_sync();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if self.quick_add.open {
                self.quick_add.open = false;
            } else if self.show_settings {
                self.show_settings = false;
            }
        }
    }
}

impl eframe::App for DeskDoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame_count = self.frame_count.saturating_add(1);
        self.poll_sync_events();
        self.poll_platform_events(ctx);

        // Trim one-time startup/OpenGL initialization pages after first few rendered frames
        if !self.initial_ram_trimmed && self.frame_count >= 5 {
            self.initial_ram_trimmed = true;
            platform::trim_process_working_set();
        }

        // Expire transient banners & undo countdowns (only schedule repaint while active!)
        if let Some((_, ts)) = &self.status_banner {
            if ts.elapsed() > StdDuration::from_secs(6) {
                self.status_banner = None;
            } else {
                ctx.request_repaint_after(StdDuration::from_millis(500));
            }
        }
        if let Some(u) = &self.pending_undo {
            if Utc::now() > u.expires_at {
                self.pending_undo = None;
            } else {
                ctx.request_repaint_after(StdDuration::from_millis(250));
            }
        }

        // Periodic auto-sync
        if self.config.auto_sync_interval_secs >= 30
            && platform::has_saved_tokens()
            && self.sync_status == SyncStatus::Idle
            && self.last_auto_sync.elapsed()
                >= StdDuration::from_secs(self.config.auto_sync_interval_secs)
        {
            self.trigger_sync();
        }

        // Minimize to tray cleanly on Windows and release working-set RAM
        if ctx.input(|i| i.viewport().close_requested())
            && self.config.minimize_to_tray_on_close
            && !self.should_quit
            && cfg!(windows)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.main_visible = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            platform::trim_process_working_set();
        }

        let palette = self.palette();
        palette.apply_to_ctx(ctx);

        // Only tessellate & draw main workspace when main window is actually visible
        if self.main_visible {
            self.handle_global_shortcuts(ctx);
            main_window::render_main_workspace(self, ctx, palette);

            if self.quick_add.open {
                quick_add::render_quick_add_modal(self, ctx, palette);
            }
            if self.show_settings {
                settings::render_settings_modal(self, ctx, palette);
            }
        }

        // DeskCal desktop widget viewport (Win+D watchdog runs on off-GPU Win32 timer thread)
        if self.config.widget.enabled {
            desktop_widget::render_desktop_widget_viewport(self, ctx, palette);

            if !self.widget_style_applied {
                let click_through =
                    self.config.widget.locked && self.config.widget.click_through_when_locked;
                if platform::apply_desktop_widget_window_style(
                    WIDGET_WINDOW_TITLE,
                    self.config.widget.pin_to_desktop,
                    click_through,
                ) {
                    self.widget_style_applied = true;
                }
            }
        }
    }
}

/// Loads our embedded 824 KB static Noto Sans SC subset (zero heap copy!).
/// Optionally appends the full OS CJK font only when explicitly enabled in Settings.
pub fn install_lightweight_fonts(ctx: &egui::Context, use_full_system_font: bool) {
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert(
        "noto_sc_subset".to_owned(),
        Arc::new(egui::FontData::from_static(NOTO_SC_SUBSET)),
    );

    let mut family = vec!["noto_sc_subset".to_owned()];

    if use_full_system_font {
        let candidates: &[&str] = &[
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\simhei.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                fonts.font_data.insert(
                    "system_cjk_full".to_owned(),
                    Arc::new(egui::FontData::from_owned(bytes)),
                );
                family.push("system_cjk_full".to_owned());
                break;
            }
        }
    }

    fonts
        .families
        .insert(egui::FontFamily::Proportional, family.clone());
    fonts.families.insert(egui::FontFamily::Monospace, family);
    ctx.set_fonts(fonts);
}
