pub mod command_palette;
pub mod components;
pub mod desktop_widget;
pub mod icon;
pub mod icons;
pub mod main_window;
pub mod quadrant_widget;
pub mod quick_add;
pub mod settings;
pub mod taskbar_capsule;
pub mod taskbar_flyout;

use crate::config::AppConfig;
use crate::google::sync::{spawn_sync_worker, SyncCommand, SyncEvent, SyncRequestContext};
use crate::i18n::I18n;
use crate::model::{
    CachedData, CalendarEvent, CalendarLayoutMode, MainTab, PendingUndo, PomodoroState,
    SidebarFilter, SyncStatus, TaskPriority, TaskQuadrant, TaskRecurrence, TaskSortMode,
    TaskStatus,
};
use crate::platform::{self, PlatformEvent, QUADRANT_WIDGET_WINDOW_TITLE, WIDGET_WINDOW_TITLE};
use crate::storage::LocalStore;
use crate::theme::Palette;
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use eframe::egui;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration as StdDuration, Instant};
use tokio::sync::mpsc::UnboundedSender;

static NOTO_SC_SUBSET: &[u8] = include_bytes!("../../assets/noto_sc_subset.otf");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsTab {
    #[default]
    Account,
    Appearance,
    Widgets,
    Data,
}

pub struct TaskEditDraft {
    pub task_id: String,
    pub list_id: String,
    pub title: String,
    pub notes: String,
    pub due_text: String,
    pub time_text: String,
    pub priority: TaskPriority,
    pub quadrant: TaskQuadrant,
    pub recurrence: TaskRecurrence,
}

pub struct EventEditDraft {
    pub event_id: String,
    pub summary: String,
    pub description: String,
    pub date_text: String,
    pub start_time_text: String,
    pub end_time_text: String,
    pub all_day: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PomodoroModalMode {
    #[default]
    Closed,
    PickTask,
    CompleteSession,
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
    pub manual_quadrant: Option<TaskQuadrant>,
    pub manual_recurrence: TaskRecurrence,
    pub hash_picker_idx: usize,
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
    pub calendar_mode: CalendarLayoutMode,
    pub sidebar_filter: SidebarFilter,
    pub task_sort_mode: TaskSortMode,
    /// Optional calendar source filter ("google", "ics", or a specific calendar_id)
    pub calendar_source_filter: Option<String>,
    pub search_query: String,
    pub focus_search_requested: bool,
    pub show_settings: bool,
    pub settings_tab: SettingsTab,
    pub show_sync_panel: bool,
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub command_palette_focus: bool,
    pub command_palette_index: usize,
    pub board_drag_task_id: Option<String>,
    pub show_oauth_wizard: bool,
    pub oauth_json_paste: String,
    pub data_dir_input: String,
    pub ics_name_input: String,
    pub ics_url_input: String,
    pub ics_color_input: String,
    pub new_list_name: String,
    pub rename_list_target: Option<(String, String)>,
    pub inline_list_quick_add: String,
    pub matrix_quick_inputs: [String; 4],
    pub matrix_show_all_active: bool,

    // Weather search & refresh state
    pub weather_city_query: String,
    pub weather_city_results: Vec<crate::weather::CitySearchResult>,
    pub weather_searching: bool,
    pub last_weather_refresh: Option<Instant>,

    // Taskbar Calendar Flyout state
    pub flyout_open: bool,
    pub flyout_style_applied: bool,
    pub flyout_opened_at: Option<Instant>,
    pub flyout_calendar_month: NaiveDate,
    pub flyout_selected_date: NaiveDate,
    pub flyout_quick_input: String,
    pub applied_flyout_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,

    // Optional Taskbar Rolling Capsule state (0 RAM when disabled)
    pub capsule_style_applied: bool,
    pub capsule_boot_pos: Option<[f32; 2]>,
    pub capsule_drag_anchor: Option<(i32, i32, i32, i32)>,
    pub capsule_ticker_index: usize,
    pub capsule_last_rotate: Instant,
    pub applied_capsule_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,

    // Calendar & Desktop Widgets state
    pub main_calendar_month: NaiveDate,
    pub main_selected_date: NaiveDate,
    pub widget_calendar_month: NaiveDate,
    pub widget_selected_date: NaiveDate,
    pub widget_quick_task_input: String,
    pub quadrant_widget_input: String,
    pub quadrant_widget_target: TaskQuadrant,
    pub quadrant_widget_focus_input: bool,
    pub quadrant_widget_add_open: bool,
    pub quadrant_widget_due_mode: u8,

    // Editing, Read-Only ICS Detail, Subtasks, Pomodoro & Reminders
    pub quick_add: QuickAddState,
    pub edit_draft: Option<TaskEditDraft>,
    pub event_edit_draft: Option<EventEditDraft>,
    pub readonly_event_detail: Option<CalendarEvent>,
    pub subtask_input: String,
    pub pending_undo: Option<PendingUndo>,
    pub status_banner: Option<(String, Instant)>,
    pub pomodoro: PomodoroState,
    pub pomodoro_modal: PomodoroModalMode,
    pub pomodoro_picker_query: String,
    pub pomodoro_picker_list_filter: Option<String>,
    pub pomodoro_custom_title: String,
    pub pomodoro_complete_task_id: Option<String>,
    pub pomodoro_mark_task_done: bool,
    pub pomodoro_last_duration_mins: u64,
    pub last_pomodoro_tick: Instant,
    pub last_reminder_check: Instant,
    pub last_reminder_day: NaiveDate,
    pub notified_reminders: HashSet<String>,
    pub last_tray_tooltip: String,

    // Timers & lightweight housekeeping
    pub last_auto_sync: Instant,
    pub widget_style_applied: bool,
    pub quadrant_widget_style_applied: bool,
    pub widget_boot_pos: [f32; 2],
    pub widget_boot_size: [f32; 2],
    pub quadrant_boot_pos: [f32; 2],
    pub quadrant_boot_size: [f32; 2],
    pub widget_last_size: [i32; 2],
    pub quadrant_last_size: [i32; 2],
    pub widget_drag_anchor: Option<(i32, i32, i32, i32)>,
    pub quadrant_drag_anchor: Option<(i32, i32, i32, i32)>,
    pub applied_main_theme: Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,
    pub applied_widget_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,
    pub applied_quadrant_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,
    pub applied_main_opacity: Option<f32>,
    pub applied_ui_zoom: Option<f32>,
    pub initial_ram_trimmed: bool,
    pub frame_count: u32,
    pub hide_grace_until: Option<Instant>,
    pub minimized_cloak_applied: bool,
    pub should_quit: bool,
}

impl DeskDoApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        start_minimized: bool,
        data_dir_override: Option<std::path::PathBuf>,
    ) -> Self {
        let resolved_dir = LocalStore::resolve_data_dir(data_dir_override.as_deref());
        let store = LocalStore::new(resolved_dir)
            .expect("failed to initialize DeskDo local data directory");
        let data_dir_input = store.data_dir().to_string_lossy().to_string();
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
        platform::set_quadrant_pin_watchdog(
            config.quadrant_widget.enabled && config.quadrant_widget.pin_to_desktop,
        );

        let today = Local::now().date_naive();
        let first_of_month = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);

        // Optional demo CLI tab override for automated screenshot testing
        let initial_tab = match std::env::var("DESKDO_START_TAB").ok().as_deref() {
            Some("matrix") => MainTab::Matrix,
            Some("board") => MainTab::Board,
            Some("calendar") => MainTab::Calendar,
            Some("focus") => MainTab::Focus,
            _ => MainTab::List,
        };
        let initial_cal_mode = match std::env::var("DESKDO_CAL_MODE").ok().as_deref() {
            Some("week") => CalendarLayoutMode::Week,
            _ => CalendarLayoutMode::Month,
        };
        let start_flyout = std::env::var("DESKDO_OPEN_FLYOUT").is_ok_and(|v| v == "1");

        let widget_boot_pos = config.widget.pos;
        let widget_boot_size = config.widget.size;
        let quadrant_boot_pos = config.quadrant_widget.pos;
        let quadrant_boot_size = config.quadrant_widget.size;

        let mut app = Self {
            store,
            config,
            cache,
            sync_status: SyncStatus::Idle,
            sync_tx,
            sync_rx,
            platform_rx,
            main_visible: !start_minimized,
            active_tab: initial_tab,
            calendar_mode: initial_cal_mode,
            sidebar_filter: SidebarFilter::Today,
            task_sort_mode: TaskSortMode::Smart,
            calendar_source_filter: None,
            search_query: String::new(),
            focus_search_requested: false,
            show_settings: false,
            settings_tab: SettingsTab::Account,
            show_sync_panel: false,
            command_palette_open: false,
            command_palette_query: String::new(),
            command_palette_focus: false,
            command_palette_index: 0,
            board_drag_task_id: None,
            show_oauth_wizard: false,
            oauth_json_paste: String::new(),
            data_dir_input,
            ics_name_input: String::new(),
            ics_url_input: String::new(),
            ics_color_input: "#0078D4".to_string(),
            new_list_name: String::new(),
            rename_list_target: None,
            inline_list_quick_add: String::new(),
            matrix_quick_inputs: Default::default(),
            matrix_show_all_active: true,
            weather_city_query: String::new(),
            weather_city_results: Vec::new(),
            weather_searching: false,
            last_weather_refresh: None,
            flyout_open: start_flyout,
            flyout_style_applied: false,
            flyout_opened_at: if start_flyout { Some(Instant::now()) } else { None },
            flyout_calendar_month: first_of_month,
            flyout_selected_date: today,
            flyout_quick_input: String::new(),
            applied_flyout_theme: None,
            capsule_style_applied: false,
            capsule_boot_pos: None,
            capsule_drag_anchor: None,
            capsule_ticker_index: 0,
            capsule_last_rotate: Instant::now(),
            applied_capsule_theme: None,
            main_calendar_month: first_of_month,
            main_selected_date: today,
            widget_calendar_month: first_of_month,
            widget_selected_date: today,
            widget_quick_task_input: String::new(),
            quadrant_widget_input: String::new(),
            quadrant_widget_target: TaskQuadrant::Q1UrgentImportant,
            quadrant_widget_focus_input: false,
            quadrant_widget_add_open: false,
            quadrant_widget_due_mode: 0,
            quick_add: QuickAddState::default(),
            edit_draft: None,
            event_edit_draft: None,
            readonly_event_detail: None,
            subtask_input: String::new(),
            pending_undo: None,
            status_banner: None,
            pomodoro: PomodoroState::default(),
            pomodoro_modal: PomodoroModalMode::Closed,
            pomodoro_picker_query: String::new(),
            pomodoro_picker_list_filter: None,
            pomodoro_custom_title: String::new(),
            pomodoro_complete_task_id: None,
            pomodoro_mark_task_done: true,
            pomodoro_last_duration_mins: 25,
            last_pomodoro_tick: Instant::now(),
            last_reminder_check: Instant::now(),
            last_reminder_day: today,
            notified_reminders: HashSet::new(),
            last_tray_tooltip: String::new(),
            last_auto_sync: Instant::now(),
            widget_style_applied: false,
            quadrant_widget_style_applied: false,
            widget_boot_pos,
            widget_boot_size,
            quadrant_boot_pos,
            quadrant_boot_size,
            widget_last_size: [widget_boot_size[0] as i32, widget_boot_size[1] as i32],
            quadrant_last_size: [quadrant_boot_size[0] as i32, quadrant_boot_size[1] as i32],
            widget_drag_anchor: None,
            quadrant_drag_anchor: None,
            applied_main_theme: None,
            applied_widget_theme: None,
            applied_quadrant_theme: None,
            applied_main_opacity: None,
            applied_ui_zoom: None,
            initial_ram_trimmed: false,
            frame_count: 0,
            hide_grace_until: if start_minimized {
                Some(Instant::now() + StdDuration::from_millis(800))
            } else {
                None
            },
            minimized_cloak_applied: !start_minimized,
            should_quit: false,
        };

        platform::update_global_hotkeys(
            &app.config.shortcuts.quick_add_global,
            &app.config.shortcuts.toggle_main_global,
            &app.config.taskbar_calendar.toggle_hotkey,
        );
        platform::set_taskbar_clock_intercept(
            app.config.taskbar_calendar.enabled && app.config.taskbar_calendar.intercept_windows_clock,
        );
        platform::set_tray_click_opens_flyout(
            app.config.taskbar_calendar.enabled && app.config.taskbar_calendar.tray_click_opens_flyout,
        );

        // Automatically recover Google OAuth Client ID/Secret from Windows Credential Manager,
        // legacy AppData config, or Downloads/exe folder when moving portable deskdo.exe.
        let _ = app.try_auto_recover_google_credentials();

        let (cid, _) = app.effective_google_credentials();
        if platform::has_saved_tokens() && !cid.is_empty() {
            app.trigger_sync();
        }
        if platform::has_ms_saved_tokens() && !app.config.microsoft_client_id.trim().is_empty() {
            app.trigger_ms_sync();
        }
        if !app.config.ics_subscriptions.is_empty() {
            app.trigger_ics_sync();
        }
        if app.config.weather.enabled && std::env::var("DESKDO_NO_WEATHER_BOOT").is_err() {
            app.trigger_weather_refresh();
        }

        if start_minimized && !cfg!(windows) {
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
        platform::set_quadrant_pin_watchdog(
            self.config.quadrant_widget.enabled && self.config.quadrant_widget.pin_to_desktop,
        );
        platform::set_taskbar_clock_intercept(
            self.config.taskbar_calendar.enabled
                && self.config.taskbar_calendar.intercept_windows_clock,
        );
        platform::set_tray_click_opens_flyout(
            self.config.taskbar_calendar.enabled
                && self.config.taskbar_calendar.tray_click_opens_flyout,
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

    /// Clean, guaranteed exit: flushes config & cache, immediately removes the Windows
    /// system tray icon & hotkeys (zero ghost tray icon), and terminates the process cleanly.
    pub fn quit_cleanly(&mut self) -> ! {
        self.should_quit = true;
        self.save_config();
        self.save_cache();
        platform::cleanup_platform_services();
        std::process::exit(0);
    }

    pub fn save_recovered_google_credentials(&mut self, id: String, secret: String) {
        let id_t = id.trim().to_string();
        let sec_t = secret.trim().to_string();
        if id_t.is_empty() {
            return;
        }
        self.config.google_client_id = id_t.clone();
        self.config.google_client_secret = sec_t.clone();
        self.save_config();

        // Also mirror into Windows Credential Manager alongside tokens so moving deskdo.exe never loses Client ID
        if let Ok(Some(mut tokens)) = platform::load_oauth_tokens() {
            let needs_update = tokens.client_id.as_deref() != Some(id_t.as_str())
                || tokens.client_secret.as_deref().unwrap_or("") != sec_t.as_str();
            if needs_update {
                tokens.client_id = Some(id_t);
                tokens.client_secret = if sec_t.is_empty() { None } else { Some(sec_t) };
                let _ = platform::save_oauth_tokens(&tokens);
            }
        }
    }

    pub fn try_auto_recover_google_credentials(&mut self) -> bool {
        let (existing_id, _) = self.effective_google_credentials();
        if !existing_id.is_empty() {
            // Ensure existing Credential Manager tokens also store the Client ID
            if !self.config.google_client_id.trim().is_empty() {
                let id = self.config.google_client_id.clone();
                let sec = self.config.google_client_secret.clone();
                self.save_recovered_google_credentials(id, sec);
            }
            return true;
        }

        // 1. Check Credential Manager StoredTokens
        if let Ok(Some(tokens)) = platform::load_oauth_tokens() {
            if let Some(saved_id) = tokens.client_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                self.config.google_client_id = saved_id.to_string();
                self.config.google_client_secret = tokens.client_secret.unwrap_or_default();
                self.save_config();
                return true;
            }
        }

        // 2. Check legacy OS AppData config.json from earlier DeskDo builds
        if let Some((id, secret)) = crate::google::auth::auto_detect_credentials_from_legacy_config() {
            self.save_recovered_google_credentials(id, secret);
            return true;
        }

        // 3. Check client_secret*.json in data_dir, exe folder, Downloads, or Desktop
        if let Some((id, secret, _)) =
            crate::google::auth::auto_detect_credentials_in_downloads(Some(self.store.data_dir()))
        {
            self.save_recovered_google_credentials(id, secret);
            return true;
        }

        false
    }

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

    pub fn connect_google_one_click(&mut self) {
        let (cid, _) = self.effective_google_credentials();
        if !cid.is_empty() {
            self.trigger_sign_in();
            return;
        }

        if let Some((id, secret, path)) =
            crate::google::auth::auto_detect_credentials_in_downloads(Some(self.store.data_dir()))
        {
            self.save_recovered_google_credentials(id, secret);
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("client_secret.json");
            let msg = if self.i18n().is_zh() {
                format!("已自动导入 {fname}，正在打开网页完成 Google 授权...")
            } else {
                format!("Auto-imported {fname}, launching browser for Google sign-in...")
            };
            self.set_banner(msg);
            self.show_oauth_wizard = false;
            self.trigger_sign_in();
            return;
        }

        self.show_settings = true;
        self.settings_tab = SettingsTab::Account;
        self.show_oauth_wizard = true;
    }

    pub fn switch_to_local_mode(&mut self) {
        self.cache.clear_demo_data();
        if let SidebarFilter::List(id) = &self.sidebar_filter {
            if !self.cache.task_lists.iter().any(|l| &l.id == id) {
                self.sidebar_filter = SidebarFilter::Today;
            }
        }
        if let Some(draft) = &self.edit_draft {
            if !self.cache.tasks.iter().any(|t| t.id == draft.task_id) {
                self.edit_draft = None;
            }
        }
        self.pending_undo = None;
        self.save_cache();
        let msg = self
            .i18n()
            .pick(
                "已清除示例数据，已切换到纯本地离线模式（无需登录 Google 即可完整使用）",
                "Cleared sample data — now running in Local Offline Mode.",
            )
            .to_string();
        self.set_banner(msg);
    }

    pub fn apply_custom_data_dir(&mut self, new_dir: std::path::PathBuf, persist_pointer: bool) {
        match self.store.migrate_to(new_dir, persist_pointer) {
            Ok(()) => {
                self.data_dir_input = self.store.data_dir().to_string_lossy().to_string();
                self.save_config();
                self.save_cache();
                let msg = if self.i18n().is_zh() {
                    format!("数据目录已切换并迁移至：{}", self.store.data_dir().display())
                } else {
                    format!("Data directory switched to: {}", self.store.data_dir().display())
                };
                self.set_banner(msg);
            }
            Err(e) => {
                self.set_banner(format!("切换数据目录失败：{e}"));
            }
        }
    }

    pub fn build_sync_context(&self) -> SyncRequestContext {
        let (client_id, client_secret) = self.effective_google_credentials();
        SyncRequestContext {
            client_id,
            client_secret,
            proxy_url: self.config.proxy_url.clone(),
            calendar_read_only: self.config.calendar_read_only,
            hidden_calendar_ids: self.config.hidden_calendar_ids.clone(),
            anchor_date: self.main_calendar_month,
            local_priorities: self.cache.local_priorities.clone(),
            local_quadrants: self.cache.local_quadrants.clone(),
            local_reminder_times: self.cache.local_reminder_times.clone(),
            pending_ops: self.cache.pending_ops.clone(),
        }
    }

    pub fn trigger_sign_in(&mut self) {
        let msg = self
            .i18n()
            .pick(
                "已打开默认网页，请在网页中完成 Google 账号授权...",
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
        if self.effective_google_credentials().0.is_empty()
            && !self.try_auto_recover_google_credentials()
        {
            let msg = self
                .i18n()
                .pick(
                    "检测到已登录令牌，但缺少 OAuth Client ID：请在「设置 → 账号与同步」导入或粘贴 client_secret.json。",
                    "Saved Google token found, but OAuth Client ID is missing. Import or paste client_secret.json in Settings.",
                )
                .to_string();
            self.sync_status = SyncStatus::Error(msg.clone());
            self.set_banner(msg);
            self.show_settings = true;
            self.settings_tab = SettingsTab::Account;
            self.show_oauth_wizard = true;
            return;
        }
        let ctx = self.build_sync_context();
        let _ = self.sync_tx.send(SyncCommand::SyncNow(ctx));
        self.trigger_ics_sync();
        self.last_auto_sync = Instant::now();
    }

    pub fn trigger_ics_sync(&self) {
        let _ = self.sync_tx.send(SyncCommand::SyncIcsFeeds {
            proxy_url: self.config.proxy_url.clone(),
            subscriptions: self.config.ics_subscriptions.clone(),
        });
    }

    pub fn trigger_ms_sign_in(&mut self) {
        if self.config.microsoft_client_id.trim().is_empty() {
            let msg = self
                .i18n()
                .pick(
                    "请先在下方填入 Microsoft Azure 应用 ID (Client ID)，再点击连接。",
                    "Please enter a Microsoft Azure Client ID below before connecting.",
                )
                .to_string();
            self.set_banner(msg);
            return;
        }
        let msg = self
            .i18n()
            .pick(
                "已打开浏览器，请在页面中登录 Microsoft 账号授权 To Do...",
                "Browser opened — please sign in with your Microsoft account...",
            )
            .to_string();
        self.set_banner(msg);
        let _ = self.sync_tx.send(SyncCommand::MsSignIn {
            client_id: self.config.microsoft_client_id.clone(),
            proxy_url: self.config.proxy_url.clone(),
            local_priorities: self.cache.local_priorities.clone(),
            local_quadrants: self.cache.local_quadrants.clone(),
            local_reminder_times: self.cache.local_reminder_times.clone(),
            pending_ops: self.cache.pending_ops.clone(),
        });
    }

    pub fn trigger_ms_sign_out(&mut self) {
        let _ = self.sync_tx.send(SyncCommand::MsSignOut);
    }

    pub fn trigger_ms_sync(&mut self) {
        if !platform::has_ms_saved_tokens() {
            return;
        }
        let _ = self.sync_tx.send(SyncCommand::MsSyncNow {
            client_id: self.config.microsoft_client_id.clone(),
            proxy_url: self.config.proxy_url.clone(),
            local_priorities: self.cache.local_priorities.clone(),
            local_quadrants: self.cache.local_quadrants.clone(),
            local_reminder_times: self.cache.local_reminder_times.clone(),
            pending_ops: self.cache.pending_ops.clone(),
        });
    }

    /// Triggers Google Tasks/Calendar + Microsoft To Do + Outlook/Google ICS feeds together.
    pub fn trigger_all_syncs(&mut self) {
        if platform::has_saved_tokens() {
            self.trigger_sync();
        } else {
            self.trigger_ics_sync();
        }
        if platform::has_ms_saved_tokens() {
            self.trigger_ms_sync();
        }
    }

    pub fn trigger_weather_refresh(&mut self) {
        if !self.config.weather.enabled {
            return;
        }
        self.last_weather_refresh = Some(Instant::now());
        let _ = self.sync_tx.send(SyncCommand::FetchWeather {
            proxy_url: self.config.proxy_url.clone(),
            auto_location: self.config.weather.auto_location,
            city_name: self.config.weather.city_name.clone(),
            latitude: self.config.weather.latitude,
            longitude: self.config.weather.longitude,
        });
    }

    pub fn trigger_weather_city_search(&mut self) {
        let q = self.weather_city_query.trim().to_string();
        if q.is_empty() {
            self.weather_city_results.clear();
            return;
        }
        self.weather_searching = true;
        let _ = self.sync_tx.send(SyncCommand::SearchWeatherCities {
            proxy_url: self.config.proxy_url.clone(),
            query: q,
            is_zh: self.i18n().is_zh(),
        });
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
        let enqueue = platform::has_saved_tokens();
        if let Some((title, prev)) = self.cache.set_task_status(task_id, next, enqueue) {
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
            if enqueue {
                self.trigger_sync();
            }
        }
    }

    pub fn apply_undo(&mut self) {
        if let Some(undo) = self.pending_undo.take() {
            let enqueue = platform::has_saved_tokens();
            let _ = self
                .cache
                .set_task_status(&undo.task_id, undo.previous_status, enqueue);
            self.save_cache();
            if enqueue {
                self.trigger_sync();
            }
        }
    }

    pub fn set_banner(&mut self, msg: impl Into<String>) {
        self.status_banner = Some((msg.into(), Instant::now()));
    }

    fn check_upcoming_reminders(&mut self) {
        if !self.config.enable_desktop_reminders {
            return;
        }
        let now = Local::now().naive_local();
        let today = now.date();
        let lead = self.config.reminder_lead_minutes.max(1);
        let is_zh = self.i18n().is_zh();

        let mut fired: Vec<(String, String, String)> = Vec::new();

        for ev in &self.cache.events {
            if ev.all_day || ev.start_date != today {
                continue;
            }
            let Some(st) = ev.start_time else { continue };
            let ev_dt = NaiveDateTime::new(today, st);
            let mins = (ev_dt - now).num_minutes();
            if (0..=lead).contains(&mins) {
                let key = format!("ev:{}:{}", ev.id, today);
                if !self.notified_reminders.contains(&key) {
                    let title = if is_zh {
                        "日程即将开始".to_string()
                    } else {
                        "Upcoming Event".to_string()
                    };
                    let body = if is_zh {
                        format!("{}（{}，{} 分钟后）", ev.summary, st.format("%H:%M"), mins)
                    } else {
                        format!("{} ({}, in {}m)", ev.summary, st.format("%H:%M"), mins)
                    };
                    fired.push((key, title, body));
                }
            }
        }

        for t in &self.cache.tasks {
            if !t.is_active() || t.due_date != Some(today) {
                continue;
            }
            let Some(rt) = t.reminder_time else { continue };
            let t_dt = NaiveDateTime::new(today, rt);
            let mins = (t_dt - now).num_minutes();
            if (-1..=lead).contains(&mins) {
                let key = format!("task:{}:{}", t.id, today);
                if !self.notified_reminders.contains(&key) {
                    let title = if is_zh {
                        "待办提醒".to_string()
                    } else {
                        "Task Reminder".to_string()
                    };
                    let body = format!("{} {} ({})", t.quadrant.tag(), t.title, rt.format("%H:%M"));
                    fired.push((key, title, body));
                }
            }
        }

        for (key, title, body) in fired {
            self.notified_reminders.insert(key);
            platform::send_desktop_notification(&title, &body);
            self.set_banner(format!("{title}: {body}"));
        }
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
                    self.cache = CachedData::new_local_empty();
                    self.sidebar_filter = SidebarFilter::Today;
                    self.edit_draft = None;
                    self.pending_undo = None;
                    self.save_cache();
                    let msg = self
                        .i18n()
                        .pick(
                            "已退出 Google 账号并切换到纯本地离线模式",
                            "Signed out and switched to Local Offline Mode",
                        )
                        .to_string();
                    self.set_banner(msg);
                    platform::trim_process_working_set();
                }
                SyncEvent::SyncSucceeded(snap) => {
                    let was_demo = self.cache.is_demo_data;
                    let n_lists = snap.task_lists.len();
                    let n_tasks = snap.tasks.len();
                    let n_events = snap.events.len();

                    // Preserve existing Microsoft To Do lists & tasks while replacing Google/demo items
                    let existing_ms_lists: Vec<_> = self
                        .cache
                        .task_lists
                        .iter()
                        .filter(|l| crate::microsoft::is_ms_list_id(&l.id))
                        .cloned()
                        .collect();
                    let existing_ms_tasks: Vec<_> = self
                        .cache
                        .tasks
                        .iter()
                        .filter(|t| {
                            crate::microsoft::is_ms_list_id(&t.list_id)
                                || crate::microsoft::is_ms_task_id(&t.id)
                        })
                        .cloned()
                        .collect();

                    self.cache.account_email = snap.account_email;
                    self.cache.task_lists = snap.task_lists;
                    self.cache.task_lists.extend(existing_ms_lists);
                    self.cache.tasks = snap.tasks;
                    self.cache.tasks.extend(existing_ms_tasks);
                    self.cache.calendars = snap.calendars;
                    self.cache.events = snap.events;
                    self.cache.pending_ops = snap.remaining_pending_ops;
                    self.cache.last_sync_utc = Some(snap.synced_at);
                    self.cache.is_demo_data = false;
                    self.cache.purge_demo_metadata();

                    if let SidebarFilter::List(id) = &self.sidebar_filter {
                        if !self.cache.task_lists.iter().any(|l| &l.id == id) {
                            self.sidebar_filter = SidebarFilter::Today;
                        }
                    }
                    if let Some(draft) = &self.edit_draft {
                        if !self.cache.tasks.iter().any(|t| t.id == draft.task_id) {
                            self.edit_draft = None;
                        }
                    }
                    if let Some(undo) = &self.pending_undo {
                        if !self.cache.tasks.iter().any(|t| t.id == undo.task_id) {
                            self.pending_undo = None;
                        }
                    }
                    self.save_cache();

                    if let Some(warn) = snap.warning {
                        self.sync_status = SyncStatus::Error(warn.clone());
                        self.set_banner(format!(
                            "部分同步成功（{n_lists} 个清单、{n_tasks} 项待办、{n_events} 条日程）— {warn}"
                        ));
                    } else {
                        self.sync_status = SyncStatus::Idle;
                        if was_demo {
                            self.set_banner(format!(
                                "Google 同步成功：已同步 {n_lists} 个清单、{n_tasks} 项待办、{n_events} 条日程，示例数据已自动清除。"
                            ));
                        }
                    }
                }
                SyncEvent::IcsSynced { events, warning } => {
                    let count = events.len();
                    self.cache.ics_events = events;
                    self.save_cache();
                    if let Some(warn) = warning {
                        self.set_banner(format!("ICS 订阅部分刷新失败：{warn}"));
                    } else if count > 0 {
                        tracing::info!("Updated {count} subscribed ICS events");
                    }
                }
                SyncEvent::MsSignedIn => {
                    let msg = self
                        .i18n()
                        .pick(
                            "Microsoft To Do 登录成功，正在拉取待办...",
                            "Signed in to Microsoft To Do, syncing...",
                        )
                        .to_string();
                    self.set_banner(msg);
                }
                SyncEvent::MsSignedOut => {
                    self.cache.ms_account_email = None;
                    self.cache
                        .task_lists
                        .retain(|l| !crate::microsoft::is_ms_list_id(&l.id));
                    self.cache.tasks.retain(|t| {
                        !crate::microsoft::is_ms_list_id(&t.list_id)
                            && !crate::microsoft::is_ms_task_id(&t.id)
                    });
                    if self.cache.task_lists.is_empty() {
                        self.cache.ensure_default_list();
                    }
                    self.save_cache();
                    let msg = self
                        .i18n()
                        .pick("已断开 Microsoft To Do 连接", "Disconnected Microsoft To Do")
                        .to_string();
                    self.set_banner(msg);
                }
                SyncEvent::MsSyncSucceeded(snap) => {
                    if self.cache.is_demo_data {
                        self.cache.clear_demo_data();
                    }
                    let n_lists = snap.task_lists.len();
                    let n_tasks = snap.tasks.len();
                    self.cache.ms_account_email = snap.account_email;
                    // Replace only MS To Do lists & tasks, keeping Google/local untouched
                    self.cache
                        .task_lists
                        .retain(|l| !crate::microsoft::is_ms_list_id(&l.id));
                    self.cache.task_lists.extend(snap.task_lists);
                    self.cache.tasks.retain(|t| {
                        !crate::microsoft::is_ms_list_id(&t.list_id)
                            && !crate::microsoft::is_ms_task_id(&t.id)
                    });
                    self.cache.tasks.extend(snap.tasks);
                    // Retain non-MS pending ops + any remaining MS ops
                    self.cache.pending_ops.retain(|r| match &r.op {
                        crate::model::PendingOp::CreateTask { list_id, .. } => {
                            !crate::microsoft::is_ms_list_id(list_id)
                        }
                        crate::model::PendingOp::UpdateTask {
                            list_id, task_id, ..
                        }
                        | crate::model::PendingOp::DeleteTask { list_id, task_id } => {
                            !crate::microsoft::is_ms_list_id(list_id)
                                && !crate::microsoft::is_ms_task_id(task_id)
                        }
                        _ => true,
                    });
                    self.cache.pending_ops.extend(snap.remaining_ms_ops);
                    self.cache.last_sync_utc = Some(snap.synced_at);
                    self.sync_status = SyncStatus::Idle;
                    self.save_cache();
                    tracing::info!("Microsoft To Do synced {n_lists} lists, {n_tasks} tasks");
                }
                SyncEvent::MsSyncFailed(msg) => {
                    self.sync_status = SyncStatus::Error(msg.clone());
                    self.set_banner(msg);
                }
                SyncEvent::WeatherFetched(snap) => {
                    self.cache.weather = Some(snap);
                    self.save_cache();
                }
                SyncEvent::WeatherFailed(msg) => {
                    self.weather_searching = false;
                    tracing::warn!("Weather fetch/search error: {msg}");
                }
                SyncEvent::WeatherCitiesFound(list) => {
                    self.weather_searching = false;
                    self.weather_city_results = list;
                }
                SyncEvent::Offline(msg) => {
                    self.sync_status = SyncStatus::Offline(msg.clone());
                    self.set_banner(msg);
                }
                SyncEvent::SyncFailed(msg) => {
                    self.sync_status = SyncStatus::Error(msg.clone());
                    self.set_banner(msg);
                }
            }
        }
    }

    /// Unhides, un-minimizes, raises, and focuses the main DeskDo window reliably on Windows.
    pub fn show_and_focus_main(&mut self, ctx: &egui::Context) {
        tracing::info!("Showing and focusing main window");
        self.main_visible = true;
        self.minimized_cloak_applied = true;
        self.hide_grace_until = None;
        self.applied_main_opacity = None;
        if cfg!(windows) {
            let _ = platform::restore_and_focus_main_window();
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            let _ = platform::restore_and_focus_main_window();
        }
        ctx.request_repaint();
    }

    fn hide_main_to_tray(&mut self, ctx: &egui::Context) {
        tracing::info!("Hiding main window to tray");
        self.main_visible = false;
        self.minimized_cloak_applied = true;
        self.hide_grace_until = Some(Instant::now() + StdDuration::from_millis(500));
        if cfg!(windows) {
            let _ = platform::hide_main_window_to_tray();
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        platform::trim_process_working_set();
    }

    fn poll_platform_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.platform_rx.try_recv() {
            tracing::info!("Received platform event: {:?}", ev);
            match ev {
                PlatformEvent::TrayOpenMain => {
                    self.show_and_focus_main(ctx);
                }
                PlatformEvent::HotkeyToggleMain => {
                    if self.main_visible && platform::is_main_window_visible() {
                        self.hide_main_to_tray(ctx);
                    } else {
                        self.show_and_focus_main(ctx);
                    }
                }
                PlatformEvent::ToggleTaskbarCalendar => {
                    if self.config.taskbar_calendar.enabled {
                        taskbar_flyout::toggle_flyout(self);
                        ctx.request_repaint();
                    }
                }
                PlatformEvent::TrayQuickAdd | PlatformEvent::HotkeyQuickAdd => {
                    self.show_and_focus_main(ctx);
                    self.open_quick_add(false);
                }
                PlatformEvent::TrayToggleWidget => {
                    self.config.widget.enabled = !self.config.widget.enabled;
                    self.widget_style_applied = false;
                    self.save_config();
                }
                PlatformEvent::TrayToggleQuadrantWidget => {
                    self.config.quadrant_widget.enabled = !self.config.quadrant_widget.enabled;
                    self.quadrant_widget_style_applied = false;
                    self.save_config();
                }
                PlatformEvent::TrayToggleWidgetLock => {
                    let next = !self.config.widget.locked;
                    self.config.widget.locked = next;
                    self.config.quadrant_widget.locked = next;
                    self.widget_style_applied = false;
                    self.quadrant_widget_style_applied = false;
                    self.save_config();
                }
                PlatformEvent::TrayTogglePomodoro => {
                    self.pomodoro.toggle();
                    self.sync_tray_tooltip();
                }
                PlatformEvent::TraySyncNow => self.trigger_all_syncs(),
                PlatformEvent::TrayQuit => {
                    tracing::info!("Clean quit requested from tray");
                    self.quit_cleanly();
                }
            }
        }
    }

    fn sync_tray_tooltip(&mut self) {
        let today = Local::now().date_naive();
        let today_cnt = self
            .cache
            .tasks
            .iter()
            .filter(|t| t.is_active() && (t.due_date == Some(today) || t.is_overdue(today)))
            .count();
        let tip = if self.pomodoro.running {
            let phase = if self.pomodoro.is_break { "休息" } else { "专注" };
            format!(
                "DeskDo — {phase} {} · 今日 {today_cnt} 项待办",
                self.pomodoro.formatted()
            )
        } else if today_cnt > 0 {
            format!("DeskDo — 今日 {today_cnt} 项待办")
        } else {
            "DeskDo — 今日待办已清空".to_string()
        };
        if tip != self.last_tray_tooltip {
            self.last_tray_tooltip = tip.clone();
            platform::update_tray_tooltip(&tip);
        }
    }

    fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        if consume_shortcut_spec(ctx, &self.config.shortcuts.command_palette_in_app) {
            self.command_palette_open = !self.command_palette_open;
            if self.command_palette_open {
                self.command_palette_query.clear();
                self.command_palette_focus = true;
                self.command_palette_index = 0;
            }
            return;
        }
        if consume_shortcut_spec(ctx, &self.config.shortcuts.quick_add_in_app) {
            self.open_quick_add(false);
        }
        if consume_shortcut_spec(ctx, &self.config.shortcuts.search_in_app) {
            if self.config.sidebar_collapsed {
                self.config.sidebar_collapsed = false;
                self.save_config();
            }
            self.focus_search_requested = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Backslash)) {
            self.config.sidebar_collapsed = !self.config.sidebar_collapsed;
            self.save_config();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Comma)) {
            self.show_settings = !self.show_settings;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num1)) {
            self.active_tab = MainTab::List;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num2)) {
            self.active_tab = MainTab::Matrix;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num3)) {
            self.active_tab = MainTab::Board;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num4)) {
            self.active_tab = MainTab::Calendar;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Num5)) {
            self.active_tab = MainTab::Focus;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::R)) {
            self.trigger_all_syncs();
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if self.command_palette_open {
                self.command_palette_open = false;
            } else if self.pomodoro_modal != PomodoroModalMode::Closed {
                self.pomodoro_modal = PomodoroModalMode::Closed;
            } else if self.show_sync_panel {
                self.show_sync_panel = false;
            } else if self.quick_add.open {
                self.quick_add.open = false;
            } else if self.show_settings {
                self.show_settings = false;
            } else if self.readonly_event_detail.is_some() {
                self.readonly_event_detail = None;
            } else if self.event_edit_draft.is_some() {
                self.event_edit_draft = None;
            } else if self.edit_draft.is_some() {
                self.edit_draft = None;
            }
        }
    }

    pub fn open_pomodoro_picker(&mut self) {
        self.pomodoro_modal = PomodoroModalMode::PickTask;
        self.pomodoro_picker_query.clear();
        self.pomodoro_picker_list_filter = None;
        self.pomodoro_custom_title.clear();
    }

    pub fn open_pomodoro_complete_modal(&mut self, duration_mins: u64) {
        self.pomodoro_last_duration_mins = duration_mins.max(1);
        self.pomodoro_complete_task_id = self.pomodoro.task_id.clone();
        self.pomodoro_mark_task_done = self.pomodoro_complete_task_id.is_some();
        self.pomodoro_modal = PomodoroModalMode::CompleteSession;
    }

    pub fn record_pomodoro_session(
        &mut self,
        task_id: Option<String>,
        fallback_title: String,
        duration_minutes: u64,
        mark_task_completed: bool,
    ) {
        let mut resolved_title = fallback_title.trim().to_string();
        let mut list_title = None;
        if let Some(ref tid) = task_id {
            if let Some(t) = self.cache.tasks.iter().find(|t| &t.id == tid) {
                resolved_title = t.title.clone();
                list_title = self
                    .cache
                    .task_lists
                    .iter()
                    .find(|l| l.id == t.list_id)
                    .map(|l| l.title.clone());
            }
        }
        if resolved_title.is_empty() {
            resolved_title = self
                .i18n()
                .pick("自由专注", "Free Focus")
                .to_string();
        }

        let mut actually_completed = false;
        if mark_task_completed {
            if let Some(ref tid) = task_id {
                let enqueue = platform::has_saved_tokens();
                if self
                    .cache
                    .set_task_status(tid, TaskStatus::Completed, enqueue)
                    .is_some()
                {
                    actually_completed = true;
                    if enqueue {
                        self.trigger_sync();
                    }
                }
            }
        }

        self.cache.pomodoro_history.insert(
            0,
            crate::model::PomodoroRecord {
                id: format!("pomo-{}", uuid::Uuid::new_v4()),
                task_id,
                task_title: resolved_title.clone(),
                list_title,
                duration_minutes: duration_minutes.max(1),
                completed_task: actually_completed,
                finished_at: Utc::now(),
            },
        );
        self.cache.pomodoro_history.truncate(100);
        self.save_cache();

        let msg = if self.i18n().is_zh() {
            if actually_completed {
                format!("已记录 {} 分钟专注并完成任务「{}」", duration_minutes.max(1), resolved_title)
            } else {
                format!("已记录 {} 分钟专注：「{}」", duration_minutes.max(1), resolved_title)
            }
        } else if actually_completed {
            format!("Logged {}m focus & completed \"{}\"", duration_minutes.max(1), resolved_title)
        } else {
            format!("Logged {}m focus on \"{}\"", duration_minutes.max(1), resolved_title)
        };
        self.set_banner(msg);
    }
}

pub fn parse_egui_shortcut(spec: &str) -> Option<(egui::Modifiers, egui::Key)> {
    let mut mods = egui::Modifiers::NONE;
    let mut key = None;
    for raw in spec.split('+') {
        let tok = raw.trim().to_ascii_uppercase();
        match tok.as_str() {
            "CTRL" | "CONTROL" => mods.ctrl = true,
            "ALT" => mods.alt = true,
            "SHIFT" => mods.shift = true,
            "CMD" | "WIN" | "SUPER" | "META" => mods.command = true,
            "SPACE" => key = Some(egui::Key::Space),
            "ENTER" => key = Some(egui::Key::Enter),
            "," | "COMMA" => key = Some(egui::Key::Comma),
            "\\" | "BACKSLASH" => key = Some(egui::Key::Backslash),
            other => {
                if let Some(k) = egui::Key::from_name(other) {
                    key = Some(k);
                }
            }
        }
    }
    key.map(|k| (mods, k))
}

fn consume_shortcut_spec(ctx: &egui::Context, spec: &str) -> bool {
    let Some((mods, key)) = parse_egui_shortcut(spec) else {
        return false;
    };
    ctx.input_mut(|i| i.consume_key(mods, key))
}

impl eframe::App for DeskDoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame_count = self.frame_count.saturating_add(1);
        self.poll_sync_events();
        self.poll_platform_events(ctx);

        // On Windows, a truly SW_HIDE (!WS_VISIBLE) root window never receives WM_PAINT,
        // which starves all immediate secondary desktop widget clicks. Transition `--minimized`
        // startup to an invisible alpha-0 off-screen tool window with WS_VISIBLE intact!
        if !self.main_visible && !self.minimized_cloak_applied {
            if cfg!(windows) {
                if platform::hide_main_window_to_tray() {
                    self.minimized_cloak_applied = true;
                }
            } else {
                self.minimized_cloak_applied = true;
            }
        }

        // If the OS / Taskbar / second-instance mutex restored our hidden window directly via Win32,
        // automatically flip `main_visible = true` so the workspace renders immediately (never blank!).
        if !self.main_visible {
            let grace_elapsed = self
                .hide_grace_until
                .is_none_or(|until| Instant::now() >= until);
            if grace_elapsed
                && (ctx.input(|i| i.viewport().focused == Some(true))
                    || platform::is_main_window_visible())
            {
                self.main_visible = true;
                self.hide_grace_until = None;
            }
        }

        if !self.initial_ram_trimmed && self.frame_count >= 5 {
            self.initial_ram_trimmed = true;
            self.sync_tray_tooltip();
            platform::trim_process_working_set();
        }

        // Daily midnight rollover cleanup so `notified_reminders` never grows across weeks
        let cur_day = Local::now().date_naive();
        if cur_day != self.last_reminder_day {
            self.last_reminder_day = cur_day;
            self.notified_reminders.clear();
        }

        // Pomodoro 1-second timer tick (only schedules repaint while actively running!)
        if self.pomodoro.running {
            let secs = self.last_pomodoro_tick.elapsed().as_secs();
            if secs >= 1 {
                self.last_pomodoro_tick = Instant::now();
                let focus_mins = self.pomodoro.focus_minutes;
                if let Some(finished_focus) = self.pomodoro.tick(secs) {
                    let (title, body) = if finished_focus {
                        (
                            self.i18n().pick("专注番茄钟完成！", "Focus Session Complete!"),
                            self.i18n().pick("请选择或确认刚刚完成的任务并休息 5 分钟～", "Log your completed task and take a 5m break!"),
                        )
                    } else {
                        (
                            self.i18n().pick("休息结束", "Break Finished"),
                            self.i18n().pick("准备好开始下一个专注番茄钟了吗？", "Ready for the next focus session?"),
                        )
                    };
                    platform::send_desktop_notification(title, body);
                    self.set_banner(format!("{title} {body}"));
                    if finished_focus {
                        self.open_pomodoro_complete_modal(focus_mins);
                    }
                }
                self.sync_tray_tooltip();
            }
            ctx.request_repaint_after(StdDuration::from_secs(1));
        } else {
            self.last_pomodoro_tick = Instant::now();
        }

        // Periodic upcoming reminder & tray tooltip refresh every 30s
        if self.last_reminder_check.elapsed() >= StdDuration::from_secs(30) {
            self.last_reminder_check = Instant::now();
            self.check_upcoming_reminders();
            self.sync_tray_tooltip();
        }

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

        if self.config.auto_sync_interval_secs >= 30
            && self.sync_status == SyncStatus::Idle
            && self.last_auto_sync.elapsed()
                >= StdDuration::from_secs(self.config.auto_sync_interval_secs)
        {
            if (platform::has_saved_tokens() && !self.effective_google_credentials().0.is_empty())
                || platform::has_ms_saved_tokens()
            {
                self.trigger_all_syncs();
                self.last_auto_sync = Instant::now();
            }
        }

        // Periodic background weather refresh every 45 minutes (zero idle CPU)
        if self.config.weather.enabled
            && std::env::var("DESKDO_NO_WEATHER_BOOT").is_err()
            && self
                .last_weather_refresh
                .is_none_or(|t| t.elapsed() >= StdDuration::from_secs(45 * 60))
        {
            self.trigger_weather_refresh();
        }

        // Handle Window / Taskbar Close cleanly!
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.config.minimize_to_tray_on_close && !self.should_quit && cfg!(windows) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_main_to_tray(ctx);
            } else {
                self.quit_cleanly();
            }
        }

        // Apply crisp user UI zoom factor
        let desired_zoom = self.config.ui_zoom.clamp(0.85, 1.30);
        if self
            .applied_ui_zoom
            .is_none_or(|z| (z - desired_zoom).abs() > 0.005)
        {
            ctx.set_zoom_factor(desired_zoom);
            self.applied_ui_zoom = Some(desired_zoom);
        }

        // Apply main window transparency (Win32 native LWA_ALPHA with safe visibility floor)
        let desired_main_opacity = self
            .config
            .main_window_opacity
            .clamp(crate::config::MAIN_WINDOW_OPACITY_MIN, 1.0);
        if self.main_visible
            && self
                .applied_main_opacity
                .is_none_or(|o| (o - desired_main_opacity).abs() > 0.005)
        {
            if platform::apply_main_window_opacity(desired_main_opacity) || !cfg!(windows) {
                self.applied_main_opacity = Some(desired_main_opacity);
                ctx.request_repaint();
            }
        }

        let palette = self.palette();
        let theme_key = (self.config.theme, self.config.accent, palette.is_dark);
        if self.applied_main_theme != Some(theme_key) {
            palette.apply_to_ctx(ctx);
            let _ = platform::apply_main_window_chrome(
                palette.is_dark,
                (palette.bg.r(), palette.bg.g(), palette.bg.b()),
            );
            self.applied_main_theme = Some(theme_key);
        }

        if self.main_visible {
            self.handle_global_shortcuts(ctx);
            main_window::render_main_workspace(self, ctx, palette);

            if self.quick_add.open {
                quick_add::render_quick_add_modal(self, ctx, palette);
            }
            if self.show_settings {
                settings::render_settings_modal(self, ctx, palette);
            }
            if self.command_palette_open {
                command_palette::render_command_palette(self, ctx, palette);
            }
        }

        // 1. Calendar + Tasks Desktop Widget viewport
        if self.config.widget.enabled {
            desktop_widget::render_desktop_widget_viewport(self, ctx, palette);

            if !self.widget_style_applied {
                let click_through =
                    self.config.widget.locked && self.config.widget.click_through_when_locked;
                if platform::apply_desktop_widget_window_style(
                    WIDGET_WINDOW_TITLE,
                    self.config.widget.pin_to_desktop,
                    click_through,
                    self.config.widget.opacity,
                    palette.is_dark,
                ) {
                    self.widget_style_applied = true;
                }
            }
        }

        // 2. Four-Quadrant (Eisenhower Matrix) Desktop Widget viewport
        if self.config.quadrant_widget.enabled {
            quadrant_widget::render_quadrant_widget_viewport(self, ctx, palette);

            if !self.quadrant_widget_style_applied {
                let click_through = self.config.quadrant_widget.locked
                    && self.config.quadrant_widget.click_through_when_locked;
                if platform::apply_desktop_widget_window_style(
                    QUADRANT_WIDGET_WINDOW_TITLE,
                    self.config.quadrant_widget.pin_to_desktop,
                    click_through,
                    self.config.quadrant_widget.opacity,
                    palette.is_dark,
                ) {
                    self.quadrant_widget_style_applied = true;
                }
            }
        }

        // 3. Taskbar Calendar Flyout viewport (Mini Calendar + Tasks + Pomodoro + Weather)
        if self.flyout_open && self.config.taskbar_calendar.enabled {
            taskbar_flyout::render_taskbar_flyout_viewport(self, ctx, palette);
        }

        // 4. Optional Taskbar Rolling Capsule Pill (0 extra RAM when disabled!)
        if self.config.taskbar_capsule.enabled {
            taskbar_capsule::render_taskbar_capsule_viewport(self, ctx, palette);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if cfg!(windows) {
            self.palette().bg.to_normalized_gamma_f32()
        } else {
            egui::Rgba::TRANSPARENT.to_array()
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config();
        self.save_cache();
        platform::cleanup_platform_services();
    }
}

pub fn install_lightweight_fonts(ctx: &egui::Context, use_full_system_font: bool) {
    let mut fonts = egui::FontDefinitions::empty();
    let mut family: Vec<String> = Vec::new();

    // On Windows, prioritize crisp native TrueType Segoe UI (Latin/digits) + Microsoft YaHei UI (CJK)
    // BEFORE the embedded subsetted OTF font so small sizes (11–14px) stay razor-sharp on HiDPI displays.
    if use_full_system_font {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            fonts.font_data.insert(
                "segoe_ui".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            family.push("segoe_ui".to_owned());
        }
        let cjk_candidates: &[&str] = &[
            r"C:\Windows\Fonts\msyh.ttc",
            r"C:\Windows\Fonts\msyh.ttf",
            r"C:\Windows\Fonts\simhei.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ];
        for path in cjk_candidates {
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

    fonts.font_data.insert(
        "noto_sc_subset".to_owned(),
        Arc::new(egui::FontData::from_static(NOTO_SC_SUBSET)),
    );
    family.push("noto_sc_subset".to_owned());

    fonts
        .families
        .insert(egui::FontFamily::Proportional, family.clone());
    fonts.families.insert(egui::FontFamily::Monospace, family);
    ctx.set_fonts(fonts);
}
