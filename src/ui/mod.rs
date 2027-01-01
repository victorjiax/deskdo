pub mod command_palette;
pub mod components;
pub mod desktop_widget;
pub mod icon;
pub mod icons;
pub mod main_window;
pub mod mini_pomodoro;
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
    TaskStatus, UndoKind,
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

#[derive(Clone)]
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
    pub estimate_minutes: Option<u32>,
}

#[derive(Clone)]
pub struct EventEditDraft {
    pub event_id: String,
    pub summary: String,
    pub description: String,
    pub date_text: String,
    pub end_date_text: String,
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
    pub manual_end_date: Option<NaiveDate>,
    pub manual_time: Option<NaiveTime>,
    pub manual_priority: Option<TaskPriority>,
    pub manual_quadrant: Option<TaskQuadrant>,
    pub manual_recurrence: TaskRecurrence,
    pub hash_picker_idx: usize,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReminderTarget {
    Event {
        event_id: String,
        meeting_url: Option<String>,
    },
    Task {
        task_id: String,
    },
}

/// Actionable in-app reminder strip shown when an upcoming event or timed task fires
/// (supports Snooze 10m, 1-click Join Meeting, Start Focus, or Mark Done).
#[derive(Debug, Clone)]
pub struct ActiveReminderBanner {
    pub title: String,
    pub body: String,
    pub target: ReminderTarget,
    pub fired_at: Instant,
}

pub struct DeskDoApp {
    pub store: LocalStore,
    pub config: AppConfig,
    pub cache: CachedData,
    pub sync_status: SyncStatus,
    pub sync_tx: UnboundedSender<SyncCommand>,
    pub sync_rx: std::sync::mpsc::Receiver<SyncEvent>,
    pub platform_rx: std::sync::mpsc::Receiver<PlatformEvent>,
    pub repaint_cb: Arc<dyn Fn() + Send + Sync>,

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
    pub list_focused_task_id: Option<String>,
    pub selected_tag_filter: Option<String>,
    pub calendar_search_query: String,
    pub timebox_drag_task_id: Option<String>,
    pub show_settings: bool,
    pub settings_tab: SettingsTab,
    pub show_sync_panel: bool,
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub command_palette_focus: bool,
    pub command_palette_index: usize,
    pub board_drag_task_id: Option<String>,
    pub calendar_drag_task_id: Option<String>,
    pub calendar_drag_event_id: Option<String>,
    pub quadrant_widget_drag_task_id: Option<String>,
    pub batch_select_mode: bool,
    pub selected_task_ids: HashSet<String>,
    pub show_oauth_wizard: bool,
    pub oauth_json_paste: String,
    pub data_dir_input: String,
    pub ics_name_input: String,
    pub ics_url_input: String,
    pub ics_color_input: String,
    pub new_list_name: String,
    pub rename_list_target: Option<(String, String)>,
    pub inline_list_quick_add: String,
    pub inline_list_manual_open: bool,
    pub inline_list_date: Option<NaiveDate>,
    pub inline_list_time: Option<NaiveTime>,
    pub inline_list_recurrence: TaskRecurrence,
    pub inline_list_priority: Option<TaskPriority>,
    pub board_show_all_active: bool,
    pub matrix_quick_inputs: [String; 4],
    pub matrix_show_all_active: bool,

    // Habits & Eye-Care Break Reminder (0 extra windows / ~0 KB RAM)
    pub new_habit_input: String,
    pub eye_care_since: Instant,
    pub eye_care_snooze_until: Option<Instant>,
    pub eye_care_prompt_open: bool,
    pub eye_care_paused_day: Option<NaiveDate>,

    // Weather search & refresh state
    pub weather_city_query: String,
    pub weather_city_results: Vec<crate::weather::CitySearchResult>,
    pub weather_searching: bool,
    pub weather_status_msg: Option<(String, bool)>,
    pub last_weather_refresh: Option<Instant>,

    // Taskbar Calendar Flyout state
    pub flyout_open: bool,
    pub flyout_anchor_left: bool,
    pub flyout_style_applied: bool,
    pub flyout_opened_at: Option<Instant>,
    pub flyout_closed_at: Option<Instant>,
    pub flyout_calendar_month: NaiveDate,
    pub flyout_selected_date: NaiveDate,
    pub flyout_quick_input: String,
    pub flyout_quick_is_event: bool,
    pub flyout_quick_time: Option<NaiveTime>,
    pub applied_flyout_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,

    // Optional native embedded taskbar capsule state (< 0.2 MB RAM when enabled, 0 KB when disabled)
    pub capsule_ticker_index: usize,
    pub capsule_last_rotate: Instant,
    pub last_embedded_capsule_state: Option<platform::EmbeddedTaskbarState>,

    // Calendar & Desktop Widgets state
    pub main_calendar_month: NaiveDate,
    pub main_selected_date: NaiveDate,
    pub widget_calendar_month: NaiveDate,
    pub widget_selected_date: NaiveDate,
    pub widget_quick_task_input: String,
    pub widget_quick_is_event: bool,
    pub widget_focus_quick_input: bool,
    pub flyout_focus_quick_input: bool,
    pub widget_quick_picker_open: bool,
    pub widget_quick_time: Option<NaiveTime>,
    pub widget_quick_recurrence: TaskRecurrence,
    pub widget_config_dirty_since: Option<Instant>,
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
    pub active_reminder: Option<ActiveReminderBanner>,
    pub snoozed_reminders: Vec<(ActiveReminderBanner, Instant)>,
    pub caldav_discovering: bool,
    pub discovered_caldav_calendars: Vec<crate::dav::CalDavCalendarChoice>,
    pub caldav_discover_error: Option<String>,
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
    pub mini_pomodoro_style_applied: bool,
    pub widget_boot_pos: [f32; 2],
    pub widget_boot_size: [f32; 2],
    pub quadrant_boot_pos: [f32; 2],
    pub quadrant_boot_size: [f32; 2],
    pub mini_pomodoro_boot_pos: [f32; 2],
    pub widget_last_size: [i32; 2],
    pub quadrant_last_size: [i32; 2],
    pub widget_drag_anchor: Option<(i32, i32, i32, i32)>,
    pub quadrant_drag_anchor: Option<(i32, i32, i32, i32)>,
    /// Session-only toggle for magnetic two-widget snap alignment (not a Settings item; toggled from the ephemeral move/resize HUD or bypassed by holding Alt).
    pub widget_snap_enabled: bool,
    pub widget_snap_feedback: platform::SnapFeedback,
    pub quadrant_snap_feedback: platform::SnapFeedback,
    pub widget_hud_until: Option<Instant>,
    pub quadrant_hud_until: Option<Instant>,
    pub applied_main_theme: Option<(
        crate::config::ThemePreset,
        crate::config::AccentPreset,
        bool,
        crate::config::WindowBackdrop,
    )>,
    pub applied_widget_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,
    pub applied_quadrant_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,
    pub applied_mini_pomodoro_theme:
        Option<(crate::config::ThemePreset, crate::config::AccentPreset, bool)>,
    pub applied_main_opacity: Option<f32>,
    pub dwm_backdrop_active: bool,
    pub applied_ui_zoom: Option<f32>,
    pub initial_ram_trimmed: bool,
    pub frame_count: u32,
    pub hide_grace_until: Option<Instant>,
    pub minimized_cloak_applied: bool,
    pub should_quit: bool,
    /// Last synced calendar date window `(min_date, max_date)` so calendar browsing within
    /// cached dates never spams redundant full remote syncs.
    pub synced_date_window: Option<(NaiveDate, NaiveDate)>,

    // WebDAV / CalDAV sync status (M1)
    pub dav_syncing: bool,
    pub dav_last_status: Option<(String, bool)>,

    // Localhost REST API & MCP server (M2 — 0 KB RAM when disabled)
    pub local_api_server: Option<crate::local_api::LocalApiServer>,
    pub local_api_rx: Option<std::sync::mpsc::Receiver<crate::local_api::LocalApiCommand>>,
    pub local_api_error: Option<String>,
    pub last_local_api_snap_at: Instant,
    pub local_api_dirty: std::sync::atomic::AtomicBool,

    // In-app GitHub self-updater state (0 extra threads / 0 idle RAM)
    pub data_dir_override: Option<std::path::PathBuf>,
    pub update_state: crate::updater::UpdateState,
    pub update_banner_dismissed: bool,
    pub last_auto_update_check: Option<Instant>,

    // Debounced mutation sync, short-backoff retry, mirror state, and 30s cached Win32 taskbar dark mode
    pub pending_mutation_sync_at: Option<Instant>,
    pub sync_retry_attempts: u32,
    pub next_sync_retry_at: Option<Instant>,
    pub cached_taskbar_dark: Option<(bool, Instant)>,
    pub last_observed_system_proxy: Option<String>,
    pub google_synced_via_mirror: bool,

    // Offline interop import path input (todo.txt / CSV / .ics)
    pub interop_import_path: String,
}

impl DeskDoApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        start_minimized: bool,
        data_dir_override: Option<std::path::PathBuf>,
    ) -> Self {
        let resolved_dir = LocalStore::resolve_data_dir(data_dir_override.as_deref());
        let mut fallback_notice: Option<String> = None;
        let store = match LocalStore::new(resolved_dir.clone()) {
            Ok(s) => s,
            Err(primary_err) => {
                let fallback_dir = LocalStore::default_dir();
                tracing::warn!(
                    "Primary data dir {} unavailable ({primary_err}); falling back to {}",
                    resolved_dir.display(),
                    fallback_dir.display()
                );
                fallback_notice = Some(format!(
                    "数据目录只读，已自动切换至 {}",
                    fallback_dir.display()
                ));
                LocalStore::new(fallback_dir).unwrap_or_else(|_| {
                    let tmp = std::env::temp_dir().join("deskdo_data");
                    LocalStore::new(tmp).expect("failed to initialize DeskDo fallback data dir")
                })
            }
        };
        let data_dir_input = store.data_dir().to_string_lossy().to_string();
        #[allow(unused_mut)]
        let mut config = store.load_config();
        let _ = fallback_notice.as_deref();
        // Migrate any legacy plaintext DAV password out of config.json into OS Credential Manager (DPAPI),
        // or hydrate runtime memory from Credential Manager (never persisted back to plaintext JSON).
        if !config.dav.password.is_empty() {
            let _ = platform::save_dav_password(&config.dav.password);
            let _ = store.save_config(&config);
        } else if let Ok(Some(saved_pw)) = platform::load_dav_password() {
            config.dav.password = saved_pw;
        }
        #[cfg(windows)]
        {
            config.start_with_windows = platform::is_autostart_enabled();
            if config.start_with_windows {
                platform::ensure_autostart_command_current();
            }
        }
        let cache = store.load_cache();

        install_lightweight_fonts(&cc.egui_ctx, config.use_full_system_font);

        let repaint_ctx = cc.egui_ctx.clone();
        let repaint_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            repaint_ctx.request_repaint();
        });

        let (sync_tx, sync_rx) = spawn_sync_worker(Arc::clone(&repaint_cb));
        let platform_rx = platform::platform_services_receiver(Arc::clone(&repaint_cb));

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

        let sanitize_boot_pos = |pos: [f32; 2], size: [f32; 2], fallback_offset_x: f32| -> [f32; 2] {
            let (wx, wy, ww, wh) =
                platform::primary_work_area_logical().unwrap_or((0.0, 0.0, 1280.0, 760.0));
            let primary_rect = (wx, wy, wx + ww, wy + wh);
            let invalid = !pos[0].is_finite()
                || !pos[1].is_finite()
                || pos[0] <= -10_000.0
                || pos[1] <= -10_000.0
                || pos[0] >= 16_000.0
                || pos[1] >= 16_000.0;
            if invalid {
                let x = (wx + ww - size[0] - fallback_offset_x).max(wx + 16.0);
                let y = (wy + 32.0).min((wy + wh - size[1]).max(wy + 16.0));
                [x, y]
            } else {
                platform::clamp_widget_pos_to_screen(
                    pos,
                    size,
                    platform::virtual_desktop_bounds_logical(),
                    primary_rect,
                )
            }
        };
        let widget_boot_size = config.widget.size;
        let widget_boot_pos = sanitize_boot_pos(config.widget.pos, widget_boot_size, 24.0);
        config.widget.pos = widget_boot_pos;
        let quadrant_boot_size = config.quadrant_widget.size;
        let quadrant_boot_pos =
            sanitize_boot_pos(config.quadrant_widget.pos, quadrant_boot_size, 370.0);
        config.quadrant_widget.pos = quadrant_boot_pos;
        let mini_pomodoro_boot_pos =
            sanitize_boot_pos(config.mini_pomodoro_pos, [262.0, 58.0], 24.0);
        config.mini_pomodoro_pos = mini_pomodoro_boot_pos;
        let initial_weather_query = if !config.weather.auto_location {
            config.weather.city_name.clone()
        } else {
            String::new()
        };

        let mut app = Self {
            store,
            config,
            cache,
            sync_status: SyncStatus::Idle,
            sync_tx,
            sync_rx,
            platform_rx,
            repaint_cb,
            main_visible: !start_minimized,
            active_tab: initial_tab,
            calendar_mode: initial_cal_mode,
            sidebar_filter: SidebarFilter::Today,
            task_sort_mode: TaskSortMode::Smart,
            calendar_source_filter: None,
            search_query: String::new(),
            focus_search_requested: false,
            list_focused_task_id: None,
            selected_tag_filter: None,
            calendar_search_query: String::new(),
            timebox_drag_task_id: None,
            show_settings: false,
            settings_tab: SettingsTab::Account,
            show_sync_panel: false,
            command_palette_open: false,
            command_palette_query: String::new(),
            command_palette_focus: false,
            command_palette_index: 0,
            board_drag_task_id: None,
            calendar_drag_task_id: None,
            calendar_drag_event_id: None,
            quadrant_widget_drag_task_id: None,
            batch_select_mode: false,
            selected_task_ids: HashSet::new(),
            show_oauth_wizard: false,
            oauth_json_paste: String::new(),
            data_dir_input,
            ics_name_input: String::new(),
            ics_url_input: String::new(),
            ics_color_input: "#0078D4".to_string(),
            new_list_name: String::new(),
            rename_list_target: None,
            inline_list_quick_add: String::new(),
            inline_list_manual_open: false,
            inline_list_date: None,
            inline_list_time: None,
            inline_list_recurrence: TaskRecurrence::None,
            inline_list_priority: None,
            board_show_all_active: true,
            matrix_quick_inputs: Default::default(),
            matrix_show_all_active: true,
            new_habit_input: String::new(),
            eye_care_since: Instant::now(),
            eye_care_snooze_until: None,
            eye_care_prompt_open: false,
            eye_care_paused_day: None,
            weather_city_query: initial_weather_query,
            weather_city_results: Vec::new(),
            weather_searching: false,
            weather_status_msg: None,
            last_weather_refresh: None,
            flyout_open: start_flyout,
            flyout_anchor_left: false,
            flyout_style_applied: false,
            flyout_opened_at: if start_flyout { Some(Instant::now()) } else { None },
            flyout_closed_at: None,
            flyout_calendar_month: first_of_month,
            flyout_selected_date: today,
            flyout_quick_input: String::new(),
            flyout_quick_is_event: false,
            flyout_quick_time: None,
            applied_flyout_theme: None,
            capsule_ticker_index: 0,
            capsule_last_rotate: Instant::now(),
            last_embedded_capsule_state: None,
            main_calendar_month: first_of_month,
            main_selected_date: today,
            widget_calendar_month: first_of_month,
            widget_selected_date: today,
            widget_quick_task_input: String::new(),
            widget_quick_is_event: false,
            widget_focus_quick_input: false,
            flyout_focus_quick_input: false,
            widget_quick_picker_open: false,
            widget_quick_time: None,
            widget_quick_recurrence: TaskRecurrence::None,
            widget_config_dirty_since: None,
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
            active_reminder: None,
            snoozed_reminders: Vec::new(),
            caldav_discovering: false,
            discovered_caldav_calendars: Vec::new(),
            caldav_discover_error: None,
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
            mini_pomodoro_style_applied: false,
            widget_boot_pos,
            widget_boot_size,
            quadrant_boot_pos,
            quadrant_boot_size,
            mini_pomodoro_boot_pos,
            widget_last_size: [widget_boot_size[0] as i32, widget_boot_size[1] as i32],
            quadrant_last_size: [quadrant_boot_size[0] as i32, quadrant_boot_size[1] as i32],
            widget_drag_anchor: None,
            quadrant_drag_anchor: None,
            widget_snap_enabled: true,
            widget_snap_feedback: platform::SnapFeedback::default(),
            quadrant_snap_feedback: platform::SnapFeedback::default(),
            widget_hud_until: None,
            quadrant_hud_until: None,
            applied_main_theme: None,
            applied_widget_theme: None,
            applied_quadrant_theme: None,
            applied_mini_pomodoro_theme: None,
            applied_main_opacity: None,
            dwm_backdrop_active: false,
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
            synced_date_window: None,
            dav_syncing: false,
            dav_last_status: None,
            local_api_server: None,
            local_api_rx: None,
            local_api_error: None,
            last_local_api_snap_at: Instant::now(),
            local_api_dirty: std::sync::atomic::AtomicBool::new(true),
            data_dir_override,
            update_state: crate::updater::UpdateState::Idle,
            update_banner_dismissed: false,
            last_auto_update_check: None,
            pending_mutation_sync_at: None,
            sync_retry_attempts: 0,
            next_sync_retry_at: None,
            cached_taskbar_dark: None,
            last_observed_system_proxy: platform::detect_system_proxy(),
            google_synced_via_mirror: false,
            interop_import_path: String::new(),
        };
        // One-time upgrade migration: move any legacy CalDAV events out of read-only `ics_events` into `events`
        if app.cache.ics_events.iter().any(|e| e.calendar_id.starts_with("caldav:")) {
            let mut migrated = Vec::new();
            app.cache.ics_events.retain(|e| {
                if e.calendar_id.starts_with("caldav:") {
                    migrated.push(e.clone());
                    false
                } else {
                    true
                }
            });
            for ev in migrated {
                if !app.cache.events.iter().any(|x| x.id == ev.id) {
                    app.cache.events.push(ev);
                }
            }
        }
        if let Some(msg) = fallback_notice {
            app.set_banner(msg);
        }

        platform::set_tray_language(app.i18n().is_zh());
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
            app.trigger_google_sync_now();
        }
        if !app.config.ics_subscriptions.is_empty() {
            app.trigger_ics_sync();
        }
        if app.config.dav.enabled {
            app.trigger_dav_sync();
        }
        if app.config.local_api.enabled {
            app.sync_local_api_lifecycle();
        }
        if app.config.weather.enabled && std::env::var("DESKDO_NO_WEATHER_BOOT").is_err() {
            app.trigger_weather_refresh();
        }
        app.maybe_check_for_update_on_open();

        if start_minimized && !cfg!(windows) {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        app
    }

    pub fn i18n(&self) -> I18n {
        I18n::new(self.config.language)
    }

    pub fn is_caldav_enabled(&self) -> bool {
        self.config.dav.enabled && self.config.dav.mode.eq_ignore_ascii_case("caldav")
    }

    /// Resolves the preferred writable calendar ID across Quick Add, Desktop Widget, Taskbar Flyout,
    /// Timebox conversion, and Local API:
    /// 1. Honors user's remembered `config.default_calendar_id` if still valid;
    /// 2. Automatically routes to bidirectional CalDAV when Google is unavailable/offline and CalDAV is active;
    /// 3. Falls back to primary Google Calendar (or `"primary"` / `"local_calendar"`).
    pub fn default_writable_calendar_id(&self) -> String {
        let remembered = self.config.default_calendar_id.trim();
        if !remembered.is_empty() {
            if remembered.starts_with("caldav:") {
                if self.is_caldav_enabled() {
                    return crate::dav::CALDAV_CALENDAR_ID.to_string();
                }
            } else if self.cache.calendars.iter().any(|c| c.id == remembered) {
                return remembered.to_string();
            }
        }
        let google_down = !platform::has_saved_tokens()
            || matches!(
                self.sync_status,
                SyncStatus::Offline(_) | SyncStatus::Error(_)
            );
        if self.is_caldav_enabled() && (google_down || self.cache.calendars.is_empty()) {
            return crate::dav::CALDAV_CALENDAR_ID.to_string();
        }
        self.cache
            .calendars
            .iter()
            .find(|c| c.primary)
            .or_else(|| self.cache.calendars.first())
            .map(|c| c.id.clone())
            .unwrap_or_else(|| {
                if self.is_caldav_enabled() {
                    crate::dav::CALDAV_CALENDAR_ID.to_string()
                } else {
                    "primary".to_string()
                }
            })
    }

    /// Triggers the matching sync backend right after creating/editing/deleting an event.
    pub fn sync_after_calendar_write(&mut self, calendar_id: &str) {
        if calendar_id.starts_with("caldav:") {
            self.trigger_dav_sync();
        } else {
            self.trigger_all_syncs();
        }
    }

    pub fn palette(&self) -> Palette {
        Palette::from_config(self.config.theme, self.config.accent)
    }

    /// Resolves the effective `#RRGGBB` hex color for any calendar source (Google Calendar, CalDAV, or ICS feed),
    /// preferring user-configured `calendar_color_overrides` over the source's default color.
    pub fn effective_calendar_hex<'a>(&'a self, calendar_id: &str, fallback_hex: &'a str) -> &'a str {
        if let Some(ov) = self.config.calendar_color_overrides.get(calendar_id) {
            if !ov.trim().is_empty() {
                return ov.as_str();
            }
        }
        if calendar_id == crate::dav::CALDAV_CALENDAR_ID
            && self.config.dav.color_hex.starts_with('#')
        {
            return self.config.dav.color_hex.as_str();
        }
        fallback_hex
    }

    /// Resolves the effective `Color32` for a calendar source or event.
    pub fn effective_calendar_color(&self, calendar_id: &str, fallback_hex: &str) -> egui::Color32 {
        crate::theme::parse_hex_color(self.effective_calendar_hex(calendar_id, fallback_hex))
    }

    /// Updates or resets a calendar source's custom color and immediately propagates to cached ICS / CalDAV events.
    pub fn set_calendar_color_override(&mut self, calendar_id: &str, hex: Option<String>) {
        match hex {
            Some(h) => {
                self.config
                    .calendar_color_overrides
                    .insert(calendar_id.to_string(), h.clone());
                if calendar_id.starts_with("caldav:") {
                    self.config.dav.color_hex = h.clone();
                    for ev in &mut self.cache.events {
                        if ev.calendar_id == calendar_id {
                            ev.color_hex = h.clone();
                        }
                    }
                } else if let Some(ics_id) = calendar_id.strip_prefix("ics:") {
                    if let Some(sub) = self
                        .config
                        .ics_subscriptions
                        .iter_mut()
                        .find(|s| s.id == ics_id)
                    {
                        sub.color_hex = h.clone();
                    }
                    for ev in &mut self.cache.ics_events {
                        if ev.calendar_id == calendar_id {
                            ev.color_hex = h.clone();
                        }
                    }
                }
            }
            None => {
                self.config.calendar_color_overrides.remove(calendar_id);
            }
        }
        self.save_config();
    }

    pub fn save_config(&self) {
        platform::set_tray_language(self.i18n().is_zh());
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
        self.local_api_dirty
            .store(true, std::sync::atomic::Ordering::Release);
        if let Err(e) = self.store.save_cache(&self.cache) {
            tracing::error!("Failed to save cache: {e}");
        }
    }

    /// Clean, guaranteed exit: auto-saves dirty drawers, flushes config & cache, removes the
    /// Windows system tray icon & hotkeys (zero ghost tray icon), and exits cleanly.
    pub fn quit_cleanly(&mut self) -> ! {
        self.should_quit = true;
        self.flush_active_drawers();
        self.save_config();
        self.save_cache();
        platform::cleanup_platform_services();
        std::process::exit(0);
    }

    /// Returns Windows taskbar dark-mode status cached for 30s (avoids per-frame registry reads).
    pub fn cached_taskbar_dark_mode(&mut self) -> bool {
        if let Some((val, at)) = self.cached_taskbar_dark {
            if at.elapsed() < StdDuration::from_secs(30) {
                return val;
            }
        }
        let val = platform::detect_taskbar_dark_mode();
        self.cached_taskbar_dark = Some((val, Instant::now()));
        val
    }

    /// Re-clamps all desktop widgets & mini Pomodoro onto the current visible virtual desktop
    /// after a monitor disconnect, resolution change, or DPI change.
    pub fn clamp_widgets_to_visible_displays(&mut self, ctx: &egui::Context) {
        let (wx, wy, ww, wh) =
            platform::primary_work_area_logical().unwrap_or((0.0, 0.0, 1280.0, 760.0));
        let primary_rect = (wx, wy, wx + ww, wy + wh);
        let virtual_bounds = platform::virtual_desktop_bounds_logical();
        let mut changed = false;

        let new_wpos = platform::clamp_widget_pos_to_screen(
            self.config.widget.pos,
            self.config.widget.size,
            virtual_bounds,
            primary_rect,
        );
        if (new_wpos[0] - self.config.widget.pos[0]).abs() > 2.0
            || (new_wpos[1] - self.config.widget.pos[1]).abs() > 2.0
        {
            self.config.widget.pos = new_wpos;
            self.widget_boot_pos = new_wpos;
            changed = true;
            if self.config.widget.enabled {
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("deskdo_desktop_widget"),
                    egui::ViewportCommand::OuterPosition(egui::Pos2::new(new_wpos[0], new_wpos[1])),
                );
            }
        }

        let new_qpos = platform::clamp_widget_pos_to_screen(
            self.config.quadrant_widget.pos,
            self.config.quadrant_widget.size,
            virtual_bounds,
            primary_rect,
        );
        if (new_qpos[0] - self.config.quadrant_widget.pos[0]).abs() > 2.0
            || (new_qpos[1] - self.config.quadrant_widget.pos[1]).abs() > 2.0
        {
            self.config.quadrant_widget.pos = new_qpos;
            self.quadrant_boot_pos = new_qpos;
            changed = true;
            if self.config.quadrant_widget.enabled {
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("deskdo_quadrant_widget"),
                    egui::ViewportCommand::OuterPosition(egui::Pos2::new(new_qpos[0], new_qpos[1])),
                );
            }
        }

        let new_mpos = platform::clamp_widget_pos_to_screen(
            self.config.mini_pomodoro_pos,
            [262.0, 58.0],
            virtual_bounds,
            primary_rect,
        );
        if (new_mpos[0] - self.config.mini_pomodoro_pos[0]).abs() > 2.0
            || (new_mpos[1] - self.config.mini_pomodoro_pos[1]).abs() > 2.0
        {
            self.config.mini_pomodoro_pos = new_mpos;
            self.mini_pomodoro_boot_pos = new_mpos;
            changed = true;
            if self.config.show_mini_pomodoro_widget {
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::from_hash_of("deskdo_mini_pomodoro_bar"),
                    egui::ViewportCommand::OuterPosition(egui::Pos2::new(new_mpos[0], new_mpos[1])),
                );
            }
        }

        if changed {
            self.save_config();
        }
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

    /// Moves the Desktop Calendar Widget back to a visible default spot on the primary monitor.
    pub fn reset_widget_position(&mut self, ctx: &egui::Context) {
        let (wx, wy, ww, wh) =
            platform::primary_work_area_logical().unwrap_or((0.0, 0.0, 1280.0, 760.0));
        let size = self.config.widget.size;
        let pos = [
            (wx + ww - size[0] - 24.0).max(wx + 16.0),
            (wy + 32.0).min((wy + wh - size[1]).max(wy + 16.0)),
        ];
        self.config.widget.pos = pos;
        self.widget_boot_pos = pos;
        self.save_config();
        let vid = egui::ViewportId::from_hash_of("deskdo_desktop_widget");
        ctx.send_viewport_cmd_to(
            vid,
            egui::ViewportCommand::OuterPosition(egui::Pos2::new(pos[0], pos[1])),
        );
        self.set_banner(
            self.i18n()
                .pick("桌面日历插件已归位至主屏可见区域", "Calendar widget reset to primary monitor")
                .to_string(),
        );
    }

    /// Moves the Four-Quadrant Desktop Widget back to a visible default spot on the primary monitor.
    pub fn reset_quadrant_widget_position(&mut self, ctx: &egui::Context) {
        let (wx, wy, ww, wh) =
            platform::primary_work_area_logical().unwrap_or((0.0, 0.0, 1280.0, 760.0));
        let size = self.config.quadrant_widget.size;
        let pos = [
            (wx + ww - size[0] - 396.0).max(wx + 16.0),
            (wy + 32.0).min((wy + wh - size[1]).max(wy + 16.0)),
        ];
        self.config.quadrant_widget.pos = pos;
        self.quadrant_boot_pos = pos;
        self.save_config();
        let vid = egui::ViewportId::from_hash_of("deskdo_quadrant_widget");
        ctx.send_viewport_cmd_to(
            vid,
            egui::ViewportCommand::OuterPosition(egui::Pos2::new(pos[0], pos[1])),
        );
        self.set_banner(
            self.i18n()
                .pick("四象限插件已归位至主屏可见区域", "Quadrant widget reset to primary monitor")
                .to_string(),
        );
    }

    /// Exports a full local JSON snapshot (config + tasks/events/lists/pomodoro) into `<data_dir>/backups/`.
    pub fn export_backup_json(&mut self) {
        let backup_dir = self.store.data_dir().join("backups");
        if let Err(e) = std::fs::create_dir_all(&backup_dir) {
            self.set_banner(format!("创建备份目录失败：{e}"));
            return;
        }
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let path = backup_dir.join(format!("deskdo_backup_{stamp}.json"));
        match crate::interop::export_full_backup_json(&self.config, &self.cache)
            .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                let msg = if self.i18n().is_zh() {
                    format!(
                        "已导出备份快照：{}",
                        path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("backup.json")
                    )
                } else {
                    format!("Backup exported: {}", path.display())
                };
                self.set_banner(msg);
                let _ = open::that(&backup_dir);
            }
            Err(e) => self.set_banner(format!("导出备份失败：{e}")),
        }
    }

    /// Restores the most recent JSON snapshot from `<data_dir>/backups/`, preserving in-memory
    /// encrypted secrets (such as `dav.password` which is omitted from JSON snapshots).
    pub fn restore_latest_backup(&mut self) {
        let backup_dir = self.store.data_dir().join("backups");
        let Ok(entries) = std::fs::read_dir(&backup_dir) else {
            self.set_banner(
                self.i18n()
                    .pick(
                        "未找到本地备份快照，请先点击「备份快照」",
                        "No backups found yet",
                    )
                    .to_string(),
            );
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            })
            .collect();
        files.sort();
        let Some(latest) = files.pop() else {
            self.set_banner(
                self.i18n()
                    .pick("备份目录为空，暂无可恢复快照", "Backup folder is empty")
                    .to_string(),
            );
            return;
        };
        let res = std::fs::read_to_string(&latest)
            .map_err(|e| e.to_string())
            .and_then(|raw| crate::interop::parse_full_backup_json(&raw));
        match res {
            Ok(mut snap) => {
                // `dav.password` is `#[serde(skip_serializing)]` and stored in OS credential store,
                // so preserve the live password when restoring a JSON backup snapshot.
                if snap.config.dav.password.is_empty() && !self.config.dav.password.is_empty() {
                    snap.config.dav.password = self.config.dav.password.clone();
                }
                self.config = snap.config;
                self.cache = snap.cache;
                self.applied_main_theme = None;
                self.applied_widget_theme = None;
                self.applied_quadrant_theme = None;
                self.save_config();
                self.save_cache();
                let name = latest
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("backup.json");
                let msg = if self.i18n().is_zh() {
                    format!("已从 {name} 恢复配置与任务数据")
                } else {
                    format!("Restored snapshot from {name}")
                };
                self.set_banner(msg);
            }
            Err(e) => self.set_banner(format!("恢复备份失败：{e}")),
        }
    }

    /// Removes all completed tasks locally (and enqueues cloud deletion when signed in).
    pub fn clear_completed_tasks(&mut self) {
        let completed_ids: Vec<String> = self
            .cache
            .tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Completed)
            .map(|t| t.id.clone())
            .collect();
        if completed_ids.is_empty() {
            self.set_banner(
                self.i18n()
                    .pick("当前没有已完成的任务可清理", "No completed tasks to clear")
                    .to_string(),
            );
            return;
        }
        let count = completed_ids.len();
        let sync_remote = platform::has_saved_tokens();
        for id in completed_ids {
            self.cache.delete_task(&id, sync_remote);
        }
        self.save_cache();
        self.sync_tray_tooltip();
        if sync_remote {
            self.trigger_sync();
        }
        let msg = if self.i18n().is_zh() {
            format!("已清理 {count} 项已完成任务")
        } else {
            format!("Cleared {count} completed tasks")
        };
        self.set_banner(msg);
    }

    pub fn build_sync_context(&self) -> SyncRequestContext {
        let (client_id, client_secret) = self.effective_google_credentials();
        SyncRequestContext {
            client_id,
            client_secret,
            proxy_url: self.config.proxy_url.clone(),
            google_api_mirror_url: self.config.google_api_mirror_url.clone(),
            calendar_read_only: self.config.calendar_read_only,
            hidden_calendar_ids: self.config.hidden_calendar_ids.clone(),
            anchor_date: self.main_calendar_month,
            local_priorities: self.cache.local_priorities.clone(),
            local_quadrants: self.cache.local_quadrants.clone(),
            local_reminder_times: self.cache.local_reminder_times.clone(),
            local_pinned_ids: self.cache.local_pinned_ids.clone(),
            local_estimates: self.cache.local_estimates.clone(),
            local_focused_minutes: self.cache.local_focused_minutes.clone(),
            pending_ops: self.cache.pending_ops.clone(),
        }
    }

    pub fn trigger_sign_in(&mut self) {
        let migrated = self
            .cache
            .enqueue_unsynced_local_items_for_google(!self.config.calendar_read_only);
        if migrated > 0 {
            tracing::info!("Queued {migrated} local offline item(s) for upload after Google sign-in");
            self.save_cache();
        }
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
        let _ = self.sync_tx.send(SyncCommand::SignOut {
            proxy_url: self.config.proxy_url.clone(),
        });
    }

    /// Immediately dispatches a Google Tasks/Calendar sync (+ WebDAV if enabled) WITHOUT
    /// redundantly re-downloading read-only `.ics` feeds.
    pub fn trigger_google_sync_now(&mut self) {
        self.pending_mutation_sync_at = None;
        self.next_sync_retry_at = None;
        if platform::has_saved_tokens() {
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
            let today = Local::now().date_naive();
            let min_d = (today - chrono::Duration::days(90))
                .min(ctx.anchor_date - chrono::Duration::days(60));
            let max_d = (today + chrono::Duration::days(365))
                .max(ctx.anchor_date + chrono::Duration::days(120));
            self.synced_date_window = Some((min_d, max_d));
            let _ = self.sync_tx.send(SyncCommand::SyncNow(ctx));
        }
        if self.config.dav.enabled {
            self.trigger_dav_sync();
        }
        self.last_auto_sync = Instant::now();
    }

    /// Schedules a coalesced (600ms debounce) cloud push after a client-side mutation
    /// (add/edit/complete/delete). Never re-downloads read-only `.ics` feeds on every click!
    pub fn trigger_sync(&mut self) {
        if !platform::has_saved_tokens() && !self.config.dav.enabled {
            return;
        }
        self.sync_retry_attempts = 0;
        self.next_sync_retry_at = None;
        self.pending_mutation_sync_at = Some(Instant::now() + StdDuration::from_millis(600));
    }

    /// Triggers a remote sync only when the user navigates near or beyond the currently cached
    /// Google Calendar date range (`-90d..+365d` with a 15-day safety buffer), avoiding wasteful
    /// full syncs on every single Prev/Next day or month click.
    pub fn trigger_sync_if_date_outside_window(&mut self, target_date: NaiveDate) {
        if !platform::has_saved_tokens() {
            return;
        }
        let today = Local::now().date_naive();
        let (min_d, max_d) = self.synced_date_window.unwrap_or((
            today - chrono::Duration::days(90),
            today + chrono::Duration::days(365),
        ));
        let safe_min = min_d + chrono::Duration::days(15);
        let safe_max = max_d - chrono::Duration::days(30);
        if target_date < safe_min || target_date > safe_max {
            self.trigger_google_sync_now();
        }
    }

    pub fn trigger_ics_sync(&self) {
        let _ = self.sync_tx.send(SyncCommand::SyncIcsFeeds {
            proxy_url: self.config.proxy_url.clone(),
            subscriptions: self.config.ics_subscriptions.clone(),
        });
    }

    pub fn trigger_dav_sync(&mut self) {
        if !self.config.dav.enabled {
            return;
        }
        self.dav_syncing = true;
        let _ = self.sync_tx.send(SyncCommand::SyncDav {
            proxy_url: self.config.proxy_url.clone(),
            dav: self.config.dav.clone(),
            local_cache: Box::new(self.cache.clone()),
        });
    }

    /// Schedules a debounced client-mutation sync (Google Tasks/Calendar + WebDAV/CalDAV, no redundant ICS pull).
    pub fn trigger_all_syncs(&mut self) {
        self.trigger_sync();
    }

    /// Immediately runs a complete refresh across Google Tasks/Calendar, subscribed `.ics` feeds, and WebDAV/CalDAV.
    /// Used by manual Sync Now buttons, `Ctrl+R`, 30-min periodic sync, and system power resume.
    pub fn trigger_full_sync(&mut self) {
        self.sync_retry_attempts = 0;
        self.next_sync_retry_at = None;
        self.trigger_google_sync_now();
        if !self.config.ics_subscriptions.is_empty() {
            self.trigger_ics_sync();
        }
    }

    /// Starts, stops, or restarts the optional localhost-only (`127.0.0.1`) REST/MCP server.
    /// When disabled, consumes 0 threads and 0 KB RAM.
    pub fn sync_local_api_lifecycle(&mut self) {
        if !self.config.local_api.enabled {
            if let Some(srv) = self.local_api_server.take() {
                srv.stop();
            }
            self.local_api_rx = None;
            self.local_api_error = None;
            return;
        }
        let port = self.config.local_api.port;
        let token = self.config.local_api.auth_token.clone();
        let needs_restart = match &self.local_api_server {
            Some(srv) => srv.port != port || srv.token != token,
            None => true,
        };
        if !needs_restart {
            return;
        }
        if let Some(srv) = self.local_api_server.take() {
            srv.stop();
        }
        self.local_api_rx = None;
        let snap = self.build_local_api_snapshot();
        match crate::local_api::LocalApiServer::start(
            port,
            token,
            snap,
            Arc::clone(&self.repaint_cb),
        ) {
            Ok((srv, rx)) => {
                self.local_api_server = Some(srv);
                self.local_api_rx = Some(rx);
                self.local_api_error = None;
                self.last_local_api_snap_at = Instant::now();
            }
            Err(err) => {
                tracing::warn!("Local API start failed: {err}");
                self.local_api_error = Some(err.clone());
                self.set_banner(err);
            }
        }
    }

    fn build_local_api_snapshot(&self) -> crate::local_api::LocalApiSnapshot {
        let today = Local::now().date_naive();
        let is_zh = self.i18n().is_zh();
        crate::local_api::LocalApiSnapshot {
            version: env!("CARGO_PKG_VERSION").to_string(),
            task_lists: self.cache.task_lists.clone(),
            tasks: self.cache.tasks.clone(),
            events: self.cache.all_events().cloned().collect(),
            habits: self.cache.habits.clone(),
            weekly_markdown: self.cache.export_weekly_markdown(today, is_zh),
            pomodoro_running: self.pomodoro.running,
            pomodoro_remaining_secs: self.pomodoro.remaining_secs,
            pomodoro_task_title: self.pomodoro.task_title.clone(),
        }
    }

    pub fn push_local_api_snapshot(&mut self) {
        if let Some(ref srv) = self.local_api_server {
            srv.update_snapshot(self.build_local_api_snapshot());
            self.last_local_api_snap_at = Instant::now();
        }
    }

    fn poll_local_api_commands(&mut self) {
        let mut cmds = Vec::new();
        if let Some(ref rx) = self.local_api_rx {
            while let Ok(cmd) = rx.try_recv() {
                cmds.push(cmd);
            }
        }
        if cmds.is_empty() {
            return;
        }
        let today = Local::now().date_naive();
        let enqueue = platform::has_saved_tokens();
        let mut changed = false;
        for cmd in cmds {
            match cmd {
                crate::local_api::LocalApiCommand::AddTask { text, list_id } => {
                    if self
                        .cache
                        .add_task_from_quick_text(&text, today, list_id, None, None, enqueue)
                        .is_some()
                    {
                        changed = true;
                        let msg = if self.i18n().is_zh() {
                            format!("本地 API 已添加任务：{text}")
                        } else {
                            format!("Added task via Local API: {text}")
                        };
                        self.set_banner(msg);
                    }
                }
                crate::local_api::LocalApiCommand::CompleteTask { task_id } => {
                    if self
                        .cache
                        .set_task_status_with_spawn(&task_id, TaskStatus::Completed, enqueue)
                        .is_some()
                    {
                        changed = true;
                    }
                }
                crate::local_api::LocalApiCommand::AddEvent {
                    summary,
                    date,
                    start_time,
                    end_time,
                    description,
                } => {
                    let ev_date =
                        NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").unwrap_or(today);
                    let st = start_time
                        .as_deref()
                        .and_then(|s| NaiveTime::parse_from_str(s.trim(), "%H:%M").ok());
                    let et = end_time
                        .as_deref()
                        .and_then(|s| NaiveTime::parse_from_str(s.trim(), "%H:%M").ok())
                        .or_else(|| st.map(|t| CalendarEvent::clamp_single_day_end_time(t, 60)));
                    let all_day = st.is_none();
                    let cal_id = self.default_writable_calendar_id();
                    let is_caldav = cal_id.starts_with("caldav:");
                    self.cache.add_calendar_event(
                        cal_id,
                        summary.clone(),
                        description,
                        ev_date,
                        st,
                        et,
                        all_day,
                        enqueue && !self.config.calendar_read_only,
                    );
                    if is_caldav {
                        self.trigger_dav_sync();
                    }
                    changed = true;
                    let msg = if self.i18n().is_zh() {
                        format!("本地 API 已创建日程：{summary}")
                    } else {
                        format!("Created event via Local API: {summary}")
                    };
                    self.set_banner(msg);
                }
                crate::local_api::LocalApiCommand::ToggleHabit { habit_id, date } => {
                    let d = date
                        .as_deref()
                        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
                        .unwrap_or(today);
                    if self.cache.toggle_habit_on_date(&habit_id, d).is_some() {
                        changed = true;
                    }
                }
                crate::local_api::LocalApiCommand::StartPomodoro { task_id } => {
                    if let Some(tid) = task_id {
                        if let Some(t) = self.cache.tasks.iter().find(|t| t.id == tid) {
                            self.pomodoro.task_id = Some(t.id.clone());
                            self.pomodoro.task_title = Some(t.title.clone());
                        }
                    }
                    self.pomodoro.running = true;
                    self.last_pomodoro_tick = Instant::now();
                    self.sync_tray_tooltip();
                }
                crate::local_api::LocalApiCommand::PausePomodoro => {
                    self.pomodoro.running = false;
                    self.sync_tray_tooltip();
                }
            }
        }
        if changed {
            self.save_cache();
            self.sync_tray_tooltip();
            self.trigger_all_syncs();
        }
        self.push_local_api_snapshot();
    }

    /// Exports tasks/events/timesheet/full backup into `<data_dir>/exports/`.
    pub fn export_interop_file(&mut self, kind: &str) {
        let export_dir = self.store.data_dir().join("exports");
        if let Err(e) = std::fs::create_dir_all(&export_dir) {
            self.set_banner(format!("创建导出目录失败：{e}"));
            return;
        }
        let stamp = Local::now().format("%Y%m%d_%H%M%S");
        let today = Local::now().date_naive();
        let is_zh = self.i18n().is_zh();
        let (fname, content) = match kind {
            "todo_txt" => (
                format!("deskdo_tasks_{stamp}.todo.txt"),
                crate::interop::export_todo_txt(&self.cache),
            ),
            "csv" => (
                format!("deskdo_timesheet_{stamp}.csv"),
                crate::interop::export_tasks_csv(&self.cache),
            ),
            "ics" => (
                format!("deskdo_calendar_{stamp}.ics"),
                crate::interop::export_events_ics(&self.cache),
            ),
            "weekly_md" => (
                format!("deskdo_weekly_{stamp}.md"),
                self.cache.export_weekly_markdown(today, is_zh),
            ),
            "full_backup" => match crate::interop::export_full_backup_json(&self.config, &self.cache)
            {
                Ok(json) => (format!("deskdo_backup_{stamp}.json"), json),
                Err(e) => {
                    self.set_banner(format!("生成快照失败：{e}"));
                    return;
                }
            },
            _ => return,
        };
        let path = export_dir.join(&fname);
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => {
                let msg = if is_zh {
                    format!("已导出：{fname}")
                } else {
                    format!("Exported: {fname}")
                };
                self.set_banner(msg);
                let _ = open::that(&export_dir);
            }
            Err(e) => self.set_banner(format!("导出失败：{e}")),
        }
    }

    /// Imports tasks, events, or restores a complete DeskDo backup snapshot from disk.
    pub fn import_interop_file(&mut self, kind: &str, path: &std::path::Path) {
        let Ok(raw) = std::fs::read_to_string(path) else {
            self.set_banner(
                self.i18n()
                    .pick("读取导入文件失败", "Failed to read import file")
                    .to_string(),
            );
            return;
        };
        if kind == "full_backup" {
            match crate::interop::parse_full_backup_json(&raw) {
                Ok(mut snap) => {
                    // Preserve runtime DAV password from Credential Manager since backups never contain plaintext secrets
                    if snap.config.dav.password.is_empty() {
                        snap.config.dav.password = self.config.dav.password.clone();
                    }
                    self.config = snap.config;
                    self.cache = snap.cache;
                    self.applied_main_theme = None;
                    self.applied_main_opacity = None;
                    self.applied_ui_zoom = None;
                    self.save_config();
                    self.save_cache();
                    self.sync_tray_tooltip();
                    self.set_banner(
                        self.i18n()
                            .pick(
                                "已完整恢复 DeskDo 便携快照（配置 + 清单 + 任务 + 习惯 + 日程）",
                                "Restored full DeskDo backup snapshot",
                            )
                            .to_string(),
                    );
                }
                Err(e) => self.set_banner(e),
            }
            return;
        }
        let enqueue = platform::has_saved_tokens();
        let count = match kind {
            "todo_txt" => crate::interop::import_todo_txt(&mut self.cache, &raw, enqueue),
            "csv" => crate::interop::import_tasks_csv(&mut self.cache, &raw, enqueue),
            "ics" => crate::interop::import_events_ics(&mut self.cache, &raw, enqueue),
            _ => 0,
        };
        if count > 0 {
            self.cache.is_demo_data = false;
            self.save_cache();
            self.sync_tray_tooltip();
            if enqueue {
                self.trigger_sync();
            }
        }
        let msg = if self.i18n().is_zh() {
            format!("成功导入 {count} 条记录")
        } else {
            format!("Imported {count} items")
        };
        self.set_banner(msg);
    }

    /// Switches the active sidebar filter and clears cross-list batch selections so hidden tasks
    /// from another list can never be accidentally batch-deleted or batch-modified.
    pub fn set_sidebar_filter(&mut self, filter: SidebarFilter) {
        if self.sidebar_filter != filter {
            self.sidebar_filter = filter;
            self.selected_task_ids.clear();
            self.batch_select_mode = false;
        }
    }

    /// Auto-saves any unsaved changes in the active Task or Event Detail Drawer before switching
    /// items, closing with `×`/`Esc`, or exiting the app — so edits are never silently lost.
    pub fn flush_active_drawers(&mut self) {
        let mut saved_google = false;
        let mut saved_caldav = false;
        if let Some(draft) = self.edit_draft.clone() {
            let enqueue = platform::has_saved_tokens();
            if apply_task_draft_if_dirty(&mut self.cache, &draft, enqueue) {
                saved_google = true;
            }
        }
        if let Some(draft) = self.event_edit_draft.clone() {
            let is_caldav = self
                .cache
                .events
                .iter()
                .find(|e| e.id == draft.event_id)
                .is_some_and(|e| e.calendar_id.starts_with("caldav:"));
            let enqueue = platform::has_saved_tokens() && !self.config.calendar_read_only;
            if apply_event_draft_if_dirty(&mut self.cache, &draft, enqueue) {
                if is_caldav {
                    saved_caldav = true;
                } else {
                    saved_google = true;
                }
            }
        }
        if saved_google || saved_caldav {
            self.save_cache();
        }
        if saved_google {
            self.trigger_all_syncs();
        }
        if saved_caldav {
            self.trigger_dav_sync();
        }
    }

    /// Opens the right Task Detail Drawer for `task`, auto-saving any dirty draft first and
    /// optionally syncing the left sidebar to the task's parent list.
    pub fn open_task_detail(&mut self, task: &crate::model::TaskItem) {
        if self.edit_draft.as_ref().is_some_and(|d| d.task_id == task.id) {
            return;
        }
        self.flush_active_drawers();
        self.event_edit_draft = None;
        self.readonly_event_detail = None;
        self.edit_draft = Some(TaskEditDraft::from_task(task));
        self.list_focused_task_id = Some(task.id.clone());
        if self.config.link_task_open_to_list {
            let target = SidebarFilter::List(task.list_id.clone());
            self.set_sidebar_filter(target);
        }
    }

    /// Opens the Event Detail Drawer (editable or read-only ICS / recurring CalDAV), auto-saving any dirty draft first.
    pub fn open_event_detail(&mut self, ev: &CalendarEvent) {
        if self
            .event_edit_draft
            .as_ref()
            .is_some_and(|d| d.event_id == ev.id)
        {
            return;
        }
        self.flush_active_drawers();
        self.edit_draft = None;
        let is_readonly = ev.id.starts_with("ics:")
            || ev.calendar_id.starts_with("ics:")
            || (ev.calendar_id.starts_with("caldav:")
                && crate::model::ics::is_rrule_expanded_event_id(&ev.id));
        if is_readonly {
            self.event_edit_draft = None;
            self.readonly_event_detail = Some(ev.clone());
        } else {
            self.readonly_event_detail = None;
            self.event_edit_draft = Some(EventEditDraft::from_event(ev));
        }
    }

    pub fn trigger_weather_refresh(&mut self) {
        if !self.config.weather.enabled {
            return;
        }
        self.last_weather_refresh = Some(Instant::now());
        self.weather_status_msg = None;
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
            self.weather_status_msg = None;
            return;
        }
        self.weather_searching = true;
        self.weather_status_msg = None;
        let _ = self.sync_tx.send(SyncCommand::SearchWeatherCities {
            proxy_url: self.config.proxy_url.clone(),
            query: q,
            is_zh: self.i18n().is_zh(),
        });
    }

    pub fn effective_github_proxy(&self) -> String {
        if self.config.update.use_github_proxy {
            self.config.update.github_proxy_url.trim().to_string()
        } else {
            String::new()
        }
    }

    pub fn trigger_check_for_update(&mut self, manual: bool) {
        if self.update_state.is_busy() {
            return;
        }
        self.last_auto_update_check = Some(Instant::now());
        if manual {
            self.update_state = crate::updater::UpdateState::Checking;
            self.update_banner_dismissed = false;
        }
        let _ = self.sync_tx.send(SyncCommand::CheckForUpdate {
            proxy_url: self.config.proxy_url.clone(),
            github_proxy_url: self.effective_github_proxy(),
            manual,
        });
    }

    /// Automatically checks for updates on launch and every time the main window is reopened from tray,
    /// with a 60s anti-burst debounce and without interrupting an in-progress download/staged update.
    pub fn maybe_check_for_update_on_open(&mut self) {
        if !self.config.update.auto_check_on_startup
            || std::env::var("DESKDO_NO_UPDATE_BOOT").is_ok()
        {
            return;
        }
        if matches!(
            self.update_state,
            crate::updater::UpdateState::Checking
                | crate::updater::UpdateState::Downloading { .. }
                | crate::updater::UpdateState::ReadyToRestart { .. }
        ) {
            return;
        }
        if self
            .last_auto_update_check
            .is_some_and(|t| t.elapsed() < StdDuration::from_secs(60))
        {
            return;
        }
        self.trigger_check_for_update(false);
    }

    pub fn trigger_download_update(&mut self, info: crate::updater::ReleaseInfo) {
        if matches!(
            self.update_state,
            crate::updater::UpdateState::Downloading { .. }
        ) {
            return;
        }
        let gh_proxy = self.effective_github_proxy();
        let via_proxy = !gh_proxy.is_empty();
        let staging_dir = crate::updater::resolve_staging_dir(self.store.data_dir());
        self.update_banner_dismissed = false;
        self.update_state = crate::updater::UpdateState::Downloading {
            info: info.clone(),
            downloaded: 0,
            total: info.asset_size,
            via_proxy,
        };
        let _ = self.sync_tx.send(SyncCommand::DownloadUpdate {
            proxy_url: self.config.proxy_url.clone(),
            github_proxy_url: gh_proxy,
            info,
            staging_dir,
        });
    }

    pub fn restart_to_apply_update(&mut self) {
        let staged_path = match &self.update_state {
            crate::updater::UpdateState::ReadyToRestart { staged_path, .. } => staged_path.clone(),
            _ => return,
        };
        self.save_config();
        self.save_cache();
        platform::cleanup_platform_services();
        match crate::updater::apply_staged_update_and_spawn(
            &staged_path,
            self.data_dir_override.as_deref(),
        ) {
            Ok(()) => {
                std::process::exit(0);
            }
            Err(err) => {
                tracing::error!("Failed to apply DeskDo update: {err}");
                let prefix = self.i18n().pick("更新安装失败：", "Update apply failed: ");
                self.update_state = crate::updater::UpdateState::Error(err.clone());
                self.set_banner(format!("{prefix}{err}"));
            }
        }
    }

    /// Opens Quick Add with no stale manual date/time from any previously canceled session.
    pub fn open_quick_add(&mut self, as_event: bool) {
        self.open_quick_add_prefilled(as_event, None, None);
    }

    /// Opens Quick Add optionally prefilled with a target `date` and/or `time` (e.g. from Calendar clicks).
    pub fn open_quick_add_prefilled(
        &mut self,
        as_event: bool,
        date: Option<NaiveDate>,
        time: Option<NaiveTime>,
    ) {
        self.quick_add.open = true;
        self.quick_add.focus_requested = true;
        self.quick_add.create_as_event = as_event;
        self.quick_add.manual_date = date;
        self.quick_add.manual_end_date = None;
        self.quick_add.manual_time = time;
        self.quick_add.hash_picker_idx = 0;
        if self.quick_add.selected_list_id.is_none() {
            self.quick_add.selected_list_id = self.cache.task_lists.first().map(|l| l.id.clone());
        }
        if self.quick_add.selected_calendar_id.is_none() {
            self.quick_add.selected_calendar_id = Some(self.default_writable_calendar_id());
        }
    }

    /// Toggles the Desktop Calendar Widget while syncing its latest persisted position & size
    /// into immutable boot coordinates so toggling off -> on reopens in-place.
    pub fn set_desktop_widget_enabled(&mut self, enabled: bool) {
        self.config.widget.enabled = enabled;
        self.widget_boot_pos = self.config.widget.pos;
        self.widget_boot_size = self.config.widget.size;
        self.widget_style_applied = false;
        self.applied_widget_theme = None;
        self.save_config();
    }

    /// Toggles the Four-Quadrant Desktop Widget while syncing its latest persisted position & size.
    pub fn set_quadrant_widget_enabled(&mut self, enabled: bool) {
        self.config.quadrant_widget.enabled = enabled;
        self.quadrant_boot_pos = self.config.quadrant_widget.pos;
        self.quadrant_boot_size = self.config.quadrant_widget.size;
        self.quadrant_widget_style_applied = false;
        self.applied_quadrant_theme = None;
        self.save_config();
    }

    /// Toggles the floating Mini Pomodoro Bar while syncing its latest persisted position.
    pub fn set_mini_pomodoro_enabled(&mut self, enabled: bool) {
        self.config.show_mini_pomodoro_widget = enabled;
        self.mini_pomodoro_boot_pos = self.config.mini_pomodoro_pos;
        self.mini_pomodoro_style_applied = false;
        self.applied_mini_pomodoro_theme = None;
        self.save_config();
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
        if let Some((title, prev, spawned_task_id)) =
            self.cache.set_task_status_with_spawn(task_id, next, enqueue)
        {
            self.save_cache();
            if next == TaskStatus::Completed {
                self.pending_undo = Some(PendingUndo {
                    task_id: task_id.to_string(),
                    task_title: title,
                    kind: UndoKind::StatusChange {
                        previous: prev,
                        spawned_task_id,
                    },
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

    /// Soft-deletes a task and displays an Undo toast (and supports `Ctrl+Z`) so accidental deletions
    /// can be cleanly reversed before or after sync.
    pub fn delete_task_with_undo(&mut self, task_id: &str, undo_seconds: i64) {
        let Some(title) = self
            .cache
            .tasks
            .iter()
            .find(|t| t.id == task_id && !t.deleted)
            .map(|t| t.title.clone())
        else {
            return;
        };
        let enqueue = platform::has_saved_tokens();
        if self.cache.delete_task(task_id, enqueue) {
            if self
                .edit_draft
                .as_ref()
                .is_some_and(|d| d.task_id == task_id)
            {
                self.edit_draft = None;
            }
            self.selected_task_ids.remove(task_id);
            self.pending_undo = Some(PendingUndo {
                task_id: task_id.to_string(),
                task_title: title,
                kind: UndoKind::TaskDeleted,
                expires_at: Utc::now() + Duration::seconds(undo_seconds),
            });
            self.save_cache();
            if enqueue {
                self.trigger_sync();
            }
        }
    }

    /// Deletes a calendar event with an 8-second Undo toast (`Ctrl+Z` supported) and syncs the change.
    pub fn delete_event_with_undo(&mut self, event_id: &str, undo_seconds: i64) {
        let enqueue = platform::has_saved_tokens() && !self.config.calendar_read_only;
        let Some((removed, caldav_meta, was_caldav_dirty)) =
            self.cache.delete_calendar_event_for_undo(event_id, enqueue)
        else {
            return;
        };
        if self
            .event_edit_draft
            .as_ref()
            .is_some_and(|d| d.event_id == event_id)
        {
            self.event_edit_draft = None;
        }
        let cal_id = removed.calendar_id.clone();
        self.pending_undo = Some(PendingUndo {
            task_id: removed.id.clone(),
            task_title: removed.summary.clone(),
            kind: UndoKind::EventDeleted {
                event: Box::new(removed),
                caldav_meta,
                was_caldav_dirty,
            },
            expires_at: Utc::now() + Duration::seconds(undo_seconds),
        });
        self.save_cache();
        self.sync_after_calendar_write(&cal_id);
    }

    /// Reschedules a writable calendar event (Google or CalDAV) to `new_start_date`, preserving
    /// multi-day span and triggering the appropriate sync backend.
    pub fn reschedule_event_to_date(&mut self, event_id: &str, new_start_date: NaiveDate) {
        let enqueue = platform::has_saved_tokens() && !self.config.calendar_read_only;
        if let Some(cal_id) =
            self.cache
                .reschedule_calendar_event_to_date(event_id, new_start_date, enqueue)
        {
            if let Some(draft) = self.event_edit_draft.as_mut() {
                if draft.event_id == event_id {
                    if let Some(ev) = self.cache.events.iter().find(|e| e.id == event_id) {
                        *draft = EventEditDraft::from_event(ev);
                    }
                }
            }
            self.save_cache();
            self.sync_after_calendar_write(&cal_id);
            let msg = if self.i18n().is_zh() {
                format!("日程已改期至 {}", new_start_date.format("%m-%d"))
            } else {
                format!("Event moved to {}", new_start_date.format("%b %d"))
            };
            self.set_banner(msg);
        }
    }

    /// Duplicates an editable calendar event on its current date/time and triggers sync.
    pub fn duplicate_event_and_sync(&mut self, event_id: &str) {
        let enqueue = platform::has_saved_tokens() && !self.config.calendar_read_only;
        if let Some(created) = self.cache.duplicate_calendar_event(event_id, enqueue) {
            self.save_cache();
            self.sync_after_calendar_write(&created.calendar_id);
            self.set_banner(
                self.i18n()
                    .pick("已创建日程副本", "Event duplicated")
                    .to_string(),
            );
        }
    }

    /// Starts a Pomodoro focus session titled after a calendar event/timeblock.
    pub fn focus_on_calendar_event(&mut self, ev: &CalendarEvent) {
        self.pomodoro
            .focus_on_task_with_id(None, ev.summary.clone());
        self.pomodoro.running = true;
        self.last_pomodoro_tick = Instant::now();
        self.sync_tray_tooltip();
        let msg = if self.i18n().is_zh() {
            format!("已为日程「{}」开启番茄专注", ev.summary)
        } else {
            format!("Started Focus for \"{}\"", ev.summary)
        };
        self.set_banner(msg);
    }

    /// Runs 3-step CalDAV `PROPFIND` to list all writable VEVENT calendars for Settings picker.
    pub fn trigger_caldav_discover(&mut self) {
        if self.config.dav.server_url.trim().is_empty() {
            self.caldav_discover_error = Some(
                self.i18n()
                    .pick("请先填写 CalDAV 服务器地址", "Please enter CalDAV server URL first")
                    .to_string(),
            );
            return;
        }
        self.caldav_discovering = true;
        self.caldav_discover_error = None;
        let _ = self.sync_tx.send(SyncCommand::DiscoverCalDavCalendars {
            proxy_url: self.config.proxy_url.clone(),
            dav: self.config.dav.clone(),
        });
    }

    pub fn apply_undo(&mut self) {
        if let Some(undo) = self.pending_undo.take() {
            let enqueue = platform::has_saved_tokens();
            match undo.kind {
                UndoKind::StatusChange {
                    previous,
                    spawned_task_id,
                } => {
                    let _ = self.cache.set_task_status(&undo.task_id, previous, enqueue);
                    if let Some(spawned) = spawned_task_id {
                        self.cache.remove_spawned_task_for_undo(&spawned, enqueue);
                    }
                    self.save_cache();
                    if enqueue {
                        self.trigger_sync();
                    }
                }
                UndoKind::TaskDeleted => {
                    let _ = self.cache.undo_delete_task(&undo.task_id, enqueue);
                    self.save_cache();
                    if enqueue {
                        self.trigger_sync();
                    }
                }
                UndoKind::EventDeleted {
                    event,
                    caldav_meta,
                    was_caldav_dirty,
                } => {
                    let cal_id = self.cache.undo_delete_calendar_event(
                        *event,
                        caldav_meta,
                        was_caldav_dirty,
                        enqueue && !self.config.calendar_read_only,
                    );
                    self.save_cache();
                    self.sync_after_calendar_write(&cal_id);
                }
            }
        }
    }

    /// Opens the main workspace and jumps directly into the right Task Detail Drawer for `task_id`.
    /// Respects `config.link_task_open_to_list`: when ON, switches sidebar to the task's parent list;
    /// when OFF, stays in the current list filter without hijacking navigation.
    pub fn open_task_in_main(&mut self, ctx: &egui::Context, task_id: &str) {
        if let Some(task) = self.cache.tasks.iter().find(|t| t.id == task_id).cloned() {
            self.active_tab = MainTab::List;
            self.open_task_detail(&task);
            self.show_and_focus_main(ctx);
        }
    }

    /// Opens the main workspace Calendar view and opens the Event Detail Drawer for `ev`.
    pub fn open_event_in_main(&mut self, ctx: &egui::Context, ev: &CalendarEvent) {
        self.active_tab = MainTab::Calendar;
        self.main_selected_date = ev.start_date;
        self.main_calendar_month =
            NaiveDate::from_ymd_opt(ev.start_date.year(), ev.start_date.month(), 1)
                .unwrap_or(ev.start_date);
        self.open_event_detail(ev);
        self.show_and_focus_main(ctx);
    }

    /// Advances any calendar selection still parked on `prev_day` forward to `cur_day` on midnight rollover
    /// (and updates the visible month when crossing a month boundary).
    pub fn advance_dates_on_day_rollover(&mut self, prev_day: NaiveDate, cur_day: NaiveDate) {
        let cur_month = NaiveDate::from_ymd_opt(cur_day.year(), cur_day.month(), 1).unwrap_or(cur_day);
        if self.main_selected_date == prev_day {
            self.main_selected_date = cur_day;
            if self.main_calendar_month.month() != cur_day.month()
                || self.main_calendar_month.year() != cur_day.year()
            {
                self.main_calendar_month = cur_month;
            }
        }
        if self.widget_selected_date == prev_day {
            self.widget_selected_date = cur_day;
            if self.widget_calendar_month.month() != cur_day.month()
                || self.widget_calendar_month.year() != cur_day.year()
            {
                self.widget_calendar_month = cur_month;
            }
        }
        if self.flyout_selected_date == prev_day {
            self.flyout_selected_date = cur_day;
            if self.flyout_calendar_month.month() != cur_day.month()
                || self.flyout_calendar_month.year() != cur_day.year()
            {
                self.flyout_calendar_month = cur_month;
            }
        }
        // Keep `cache.json` lean by pruning event deletion tombstones older than 30 days.
        let cutoff = Utc::now() - chrono::Duration::days(30);
        let before = self.cache.deleted_event_ids.len();
        self.cache.deleted_event_ids.retain(|_, ts| *ts >= cutoff);
        if self.cache.deleted_event_ids.len() != before {
            self.save_cache();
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

        // Re-fire any user-snoozed reminders whose 10-minute timer has elapsed
        if !self.snoozed_reminders.is_empty() {
            let now_inst = Instant::now();
            let mut still_waiting = Vec::new();
            let mut due_snoozed = Vec::new();
            for (rem, due_at) in self.snoozed_reminders.drain(..) {
                if now_inst >= due_at {
                    due_snoozed.push(rem);
                } else {
                    still_waiting.push((rem, due_at));
                }
            }
            self.snoozed_reminders = still_waiting;
            for mut rem in due_snoozed {
                rem.fired_at = now_inst;
                platform::send_desktop_notification(&rem.title, &rem.body);
                if self.config.enable_reminder_sound {
                    platform::play_notification_chime();
                }
                self.active_reminder = Some(rem);
            }
        }

        let mut fired: Vec<(String, String, String, ReminderTarget)> = Vec::new();

        for ev in self.cache.all_events() {
            if ev.all_day
                || !ev.occurs_on(today)
                || self.config.hidden_calendar_ids.contains(&ev.calendar_id)
            {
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
                    fired.push((
                        key,
                        title,
                        body,
                        ReminderTarget::Event {
                            event_id: ev.id.clone(),
                            meeting_url: ev.meeting_url(),
                        },
                    ));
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
                    fired.push((
                        key,
                        title,
                        body,
                        ReminderTarget::Task {
                            task_id: t.id.clone(),
                        },
                    ));
                }
            }
        }

        for (key, title, body, target) in fired {
            self.notified_reminders.insert(key);
            platform::send_desktop_notification(&title, &body);
            if self.config.enable_reminder_sound {
                platform::play_notification_chime();
            }
            self.active_reminder = Some(ActiveReminderBanner {
                title,
                body,
                target,
                fired_at: Instant::now(),
            });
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

                    // Preserve any new offline ops created while this sync was in flight
                    // AND any transiently failed ops still in `snap.remaining_pending_ops`!
                    let in_flight_ops: Vec<_> = self
                        .cache
                        .pending_ops
                        .iter()
                        .filter(|op| !snap.sent_op_ids.contains(&op.op_id))
                        .cloned()
                        .collect();
                    let has_in_flight = !in_flight_ops.is_empty();

                    let mut preserved_local_tasks = Vec::new();
                    let mut preserved_local_events = Vec::new();
                    let mut preserved_local_lists = Vec::new();
                    for rec in in_flight_ops.iter().chain(snap.remaining_pending_ops.iter()) {
                        match &rec.op {
                            crate::model::PendingOp::CreateTask { local_id, .. } => {
                                if let Some(t) = self.cache.tasks.iter().find(|t| &t.id == local_id) {
                                    if !preserved_local_tasks
                                        .iter()
                                        .any(|x: &crate::model::TaskItem| x.id == t.id)
                                    {
                                        preserved_local_tasks.push(t.clone());
                                    }
                                }
                            }
                            crate::model::PendingOp::CreateCalendarEvent { local_id, .. } => {
                                if let Some(e) =
                                    self.cache.events.iter().find(|e| &e.id == local_id)
                                {
                                    if !preserved_local_events
                                        .iter()
                                        .any(|x: &crate::model::CalendarEvent| x.id == e.id)
                                    {
                                        preserved_local_events.push(e.clone());
                                    }
                                }
                            }
                            crate::model::PendingOp::CreateList { local_id, .. } => {
                                if let Some(l) =
                                    self.cache.task_lists.iter().find(|l| &l.id == local_id)
                                {
                                    if !preserved_local_lists
                                        .iter()
                                        .any(|x: &crate::model::TaskList| x.id == l.id)
                                    {
                                        preserved_local_lists.push(l.clone());
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    // When Google Calendar is in read-only mode, preserve user-created local events
                    if self.config.calendar_read_only && !was_demo {
                        for e in self
                            .cache
                            .events
                            .iter()
                            .filter(|e| e.id.starts_with("local-ev-") && !crate::storage::is_demo_id(&e.id))
                        {
                            if !preserved_local_events.iter().any(|x| x.id == e.id) {
                                preserved_local_events.push(e.clone());
                            }
                        }
                    }

                    if snap.account_email.is_some() {
                        self.cache.account_email = snap.account_email;
                    }
                    if snap.tasks_ok {
                        self.cache.task_lists = snap.task_lists;
                        for l in preserved_local_lists {
                            if !self.cache.task_lists.iter().any(|x| x.id == l.id) {
                                self.cache.task_lists.push(l);
                            }
                        }
                        self.cache.tasks = snap.tasks;
                        for t in preserved_local_tasks {
                            if !self.cache.tasks.iter().any(|x| x.id == t.id) {
                                self.cache.tasks.push(t);
                            }
                        }
                    }
                    self.google_synced_via_mirror = snap.via_mirror;
                    if snap.cal_ok {
                        // Preserve all bidirectional CalDAV events stored in `cache.events`!
                        let preserved_caldav: Vec<CalendarEvent> = self
                            .cache
                            .events
                            .iter()
                            .filter(|e| e.calendar_id.starts_with("caldav:"))
                            .cloned()
                            .collect();
                        self.cache.calendars = snap.calendars;
                        self.cache.events = snap.events;
                        for e in preserved_local_events.into_iter().chain(preserved_caldav) {
                            if !self.cache.events.iter().any(|x| x.id == e.id) {
                                self.cache.events.push(e);
                            }
                        }
                    }

                    let mut merged_ops = snap.remaining_pending_ops;
                    merged_ops.extend(in_flight_ops);
                    self.cache.pending_ops = merged_ops;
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
                        if !matches!(undo.kind, UndoKind::EventDeleted { .. })
                            && !self.cache.tasks.iter().any(|t| t.id == undo.task_id)
                        {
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
                        } else if snap.via_mirror {
                            self.set_banner(
                                self.i18n()
                                    .pick(
                                        "Google 直连超时，已自动通过个人反代完成同步",
                                        "Google synced via personal reverse-proxy mirror",
                                    )
                                    .to_string(),
                            );
                        }
                    }
                    if self.cache.pending_ops.is_empty() {
                        self.sync_retry_attempts = 0;
                        self.next_sync_retry_at = None;
                    } else if has_in_flight {
                        self.sync_retry_attempts = 0;
                        self.next_sync_retry_at = None;
                        self.trigger_google_sync_now();
                    } else if let Some(delay) =
                        crate::google::sync::next_pending_op_retry_delay_secs(self.sync_retry_attempts)
                    {
                        self.sync_retry_attempts = self.sync_retry_attempts.saturating_add(1);
                        self.next_sync_retry_at = Some(Instant::now() + StdDuration::from_secs(delay));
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
                SyncEvent::DavSyncSucceeded(outcome) => {
                    let outcome = *outcome;
                    self.dav_syncing = false;
                    if let Some(remote_merged) = outcome.merged_snapshot {
                        // Re-merge against the live `self.cache` so edits/completions made while
                        // WebDAV GET+PUT was in flight are NEVER silently clobbered!
                        let live_merged =
                            crate::dav::merge_webdav_snapshot(&self.cache, &remote_merged);
                        self.cache.task_lists = live_merged.task_lists;
                        self.cache.tasks = live_merged.tasks;
                        self.cache.events = live_merged.events;
                        self.cache.habits = live_merged.habits;
                        self.cache.deleted_event_ids = live_merged.deleted_event_ids;
                    } else {
                        if let Some(lists) = outcome.merged_task_lists {
                            self.cache.task_lists = lists;
                        }
                        if let Some(tasks) = outcome.merged_tasks {
                            self.cache.tasks = tasks;
                        }
                        if let Some(events) = outcome.merged_events {
                            self.cache.events = events;
                        }
                        if let Some(habits) = outcome.merged_habits {
                            self.cache.habits = habits;
                        }
                        if let Some(tombstones) = outcome.merged_deleted_event_ids {
                            self.cache.deleted_event_ids = tombstones;
                        }
                    }
                    if outcome.is_caldav {
                        for id in &outcome.caldav_deleted_ids {
                            self.cache.caldav_pending_deletes.remove(id);
                            self.cache.caldav_meta.remove(id);
                        }
                        for id in &outcome.caldav_pushed_ids {
                            self.cache.caldav_dirty_ids.remove(id);
                        }
                        for (id, meta) in outcome.caldav_meta {
                            self.cache.caldav_meta.insert(id, meta);
                        }
                        // Preserve any CalDAV events edited/created in-flight or still awaiting PUT
                        let still_dirty_caldav: Vec<CalendarEvent> = self
                            .cache
                            .events
                            .iter()
                            .filter(|e| {
                                e.calendar_id.starts_with("caldav:")
                                    && self.cache.caldav_dirty_ids.contains(&e.id)
                            })
                            .cloned()
                            .collect();
                        // Remove legacy CalDAV copies from `ics_events` and replace CalDAV entries in `events`
                        self.cache
                            .ics_events
                            .retain(|e| !e.calendar_id.starts_with("caldav:"));
                        self.cache
                            .events
                            .retain(|e| !e.calendar_id.starts_with("caldav:"));
                        let caldav_hex = self
                            .effective_calendar_hex(
                                crate::dav::CALDAV_CALENDAR_ID,
                                &self.config.dav.color_hex,
                            )
                            .to_string();
                        for mut ev in outcome.caldav_events {
                            if self.cache.caldav_dirty_ids.contains(&ev.id)
                                || self.cache.caldav_pending_deletes.contains_key(&ev.id)
                            {
                                continue;
                            }
                            ev.color_hex = caldav_hex.clone();
                            self.cache.events.push(ev);
                        }
                        for ev in still_dirty_caldav {
                            if !self.cache.events.iter().any(|x| x.id == ev.id) {
                                self.cache.events.push(ev);
                            }
                        }
                        // Prune orphaned `caldav_meta` entries that no longer correspond to live or dirty CalDAV events
                        let live_caldav_ids: std::collections::HashSet<String> = self
                            .cache
                            .events
                            .iter()
                            .filter(|e| e.calendar_id.starts_with("caldav:"))
                            .map(|e| e.id.clone())
                            .collect();
                        self.cache.caldav_meta.retain(|id, _| {
                            live_caldav_ids.contains(id) || self.cache.caldav_dirty_ids.contains(id)
                        });
                        if let Some(discovered) = outcome.discovered_server_url {
                            if !discovered.trim().is_empty()
                                && self.config.dav.server_url.trim() != discovered.trim()
                            {
                                tracing::info!(
                                    "Saving auto-discovered CalDAV collection URL: {discovered}"
                                );
                                self.config.dav.server_url = discovered;
                                self.save_config();
                            }
                        }
                        self.cache.events.sort_by(|a, b| {
                            a.start_date
                                .cmp(&b.start_date)
                                .then_with(|| a.all_day.cmp(&b.all_day).reverse())
                                .then_with(|| a.start_time.cmp(&b.start_time))
                        });
                    }
                    self.cache.is_demo_data = false;
                    self.cache.last_sync_utc = Some(outcome.synced_at);
                    self.save_cache();
                    self.dav_last_status = Some((outcome.summary.clone(), false));
                    self.set_banner(outcome.summary);
                }
                SyncEvent::DavSyncFailed(err) => {
                    self.dav_syncing = false;
                    self.dav_last_status = Some((err.clone(), true));
                    self.set_banner(format!("DAV 同步失败：{err}"));
                }
                SyncEvent::CalDavCalendarsDiscovered(res) => {
                    self.caldav_discovering = false;
                    match res {
                        Ok(list) => {
                            let cnt = list.len();
                            self.caldav_discover_error = None;
                            if cnt == 1 {
                                let chosen = &list[0];
                                if self.config.dav.server_url.trim() != chosen.url.trim() {
                                    self.config.dav.server_url = chosen.url.clone();
                                    self.save_config();
                                }
                            }
                            self.discovered_caldav_calendars = list;
                            let msg = if self.i18n().is_zh() {
                                format!("已探测到 {cnt} 个可写 CalDAV 日历，可在下方下拉列表直接选择")
                            } else {
                                format!("Discovered {cnt} writable CalDAV calendars")
                            };
                            self.set_banner(msg);
                        }
                        Err(err) => {
                            self.caldav_discover_error = Some(err.clone());
                            self.set_banner(err);
                        }
                    }
                }
                SyncEvent::WeatherFetched(snap) => {
                    self.cache.weather = Some(snap);
                    self.weather_status_msg = None;
                    self.save_cache();
                }
                SyncEvent::WeatherFailed(msg) => {
                    self.weather_searching = false;
                    let prefix = self.i18n().pick("天气请求失败：", "Weather error: ");
                    self.weather_status_msg = Some((format!("{prefix}{msg}"), true));
                    tracing::warn!("Weather fetch/search error: {msg}");
                }
                SyncEvent::WeatherCitiesFound(list) => {
                    self.weather_searching = false;
                    if list.is_empty() {
                        let msg = self
                            .i18n()
                            .pick(
                                "未找到匹配城市，请尝试更简短的城市名或拼音（如 深圳 / Shenzhen）",
                                "No matching cities found. Try a shorter city name.",
                            )
                            .to_string();
                        self.weather_status_msg = Some((msg, false));
                    } else {
                        self.weather_status_msg = None;
                    }
                    self.weather_city_results = list;
                }
                SyncEvent::UpdateChecked { info, manual } => {
                    if info.is_newer {
                        let tag = info.tag_name.clone();
                        self.update_state = crate::updater::UpdateState::Available(info);
                        self.update_banner_dismissed = false;
                        if manual {
                            let msg = if self.i18n().is_zh() {
                                format!("发现新版本 {tag}，点击即可下载更新")
                            } else {
                                format!("New version {tag} available")
                            };
                            self.set_banner(msg);
                        }
                    } else if manual {
                        let now_str = Local::now().format("%H:%M").to_string();
                        self.update_state = crate::updater::UpdateState::UpToDate {
                            checked_at: now_str,
                        };
                        let msg = self
                            .i18n()
                            .pick("当前已是最新版本", "DeskDo is already up to date")
                            .to_string();
                        self.set_banner(msg);
                    }
                }
                SyncEvent::UpdateDownloadProgress {
                    downloaded,
                    total,
                    via_proxy,
                } => {
                    if let crate::updater::UpdateState::Downloading {
                        downloaded: d,
                        total: t,
                        via_proxy: vp,
                        ..
                    } = &mut self.update_state
                    {
                        *d = downloaded;
                        *t = total;
                        *vp = via_proxy;
                    }
                }
                SyncEvent::UpdateDownloaded { info, staged_path } => {
                    let tag = info.tag_name.clone();
                    self.update_state = crate::updater::UpdateState::ReadyToRestart {
                        info,
                        staged_path,
                    };
                    self.update_banner_dismissed = false;
                    let msg = if self.i18n().is_zh() {
                        format!("新版本 {tag} 已下载完成，点击「重启更新」立即升级")
                    } else {
                        format!("{tag} downloaded — click Restart to Update")
                    };
                    self.set_banner(msg);
                }
                SyncEvent::UpdateFailed { message, manual } => {
                    tracing::warn!("Update check/download failed: {message}");
                    if manual {
                        self.update_state = crate::updater::UpdateState::Error(message.clone());
                        let prefix = self.i18n().pick("检查/下载更新失败：", "Update error: ");
                        self.set_banner(format!("{prefix}{message}"));
                    }
                }
                SyncEvent::Offline(msg) => {
                    self.sync_status = SyncStatus::Offline(msg.clone());
                    self.set_banner(msg);
                    if !self.cache.pending_ops.is_empty() {
                        if let Some(delay) = crate::google::sync::next_pending_op_retry_delay_secs(
                            self.sync_retry_attempts,
                        ) {
                            self.sync_retry_attempts = self.sync_retry_attempts.saturating_add(1);
                            self.next_sync_retry_at =
                                Some(Instant::now() + StdDuration::from_secs(delay));
                        }
                    }
                }
                SyncEvent::SyncFailed(msg) => {
                    self.sync_status = SyncStatus::Error(msg.clone());
                    self.set_banner(msg);
                    if !self.cache.pending_ops.is_empty() {
                        if let Some(delay) = crate::google::sync::next_pending_op_retry_delay_secs(
                            self.sync_retry_attempts,
                        ) {
                            self.sync_retry_attempts = self.sync_retry_attempts.saturating_add(1);
                            self.next_sync_retry_at =
                                Some(Instant::now() + StdDuration::from_secs(delay));
                        }
                    }
                }
            }
        }
    }

    /// Unhides, un-minimizes, raises, and focuses the main DeskDo window reliably on Windows.
    pub fn show_and_focus_main(&mut self, ctx: &egui::Context) {
        let was_visible = self.main_visible;
        tracing::info!("Showing and focusing main window");
        self.main_visible = true;
        self.minimized_cloak_applied = true;
        self.hide_grace_until = None;
        self.applied_main_opacity = None;
        self.applied_main_theme = None;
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
        if !was_visible {
            self.maybe_check_for_update_on_open();
        }
        ctx.request_repaint();
    }

    fn hide_main_to_tray(&mut self, ctx: &egui::Context) {
        tracing::info!("Hiding main window to tray");
        self.main_visible = false;
        self.minimized_cloak_applied = true;
        self.hide_grace_until = Some(Instant::now() + StdDuration::from_secs(3));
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
                        self.flyout_anchor_left = false;
                        taskbar_flyout::toggle_flyout(self);
                        ctx.request_repaint();
                    }
                }
                PlatformEvent::TaskbarCapsuleClicked => {
                    if self.config.taskbar_calendar.enabled {
                        self.flyout_anchor_left = self.config.taskbar_capsule.dock
                            == crate::config::TaskbarCapsuleDock::TaskbarLeft;
                        taskbar_flyout::toggle_flyout(self);
                        ctx.request_repaint();
                    } else {
                        self.show_and_focus_main(ctx);
                    }
                }
                PlatformEvent::TaskbarCapsuleNextSlide => {
                    self.capsule_ticker_index = self.capsule_ticker_index.wrapping_add(1);
                    self.capsule_last_rotate = Instant::now();
                    ctx.request_repaint();
                }
                PlatformEvent::TaskbarCapsuleToggleDock => {
                    self.config.taskbar_capsule.dock = match self.config.taskbar_capsule.dock {
                        crate::config::TaskbarCapsuleDock::TrayLeft => {
                            crate::config::TaskbarCapsuleDock::TaskbarLeft
                        }
                        crate::config::TaskbarCapsuleDock::TaskbarLeft => {
                            crate::config::TaskbarCapsuleDock::TrayLeft
                        }
                    };
                    self.config.taskbar_capsule.offset_x = 0;
                    self.save_config();
                    ctx.request_repaint();
                }
                PlatformEvent::TaskbarCapsuleHide => {
                    self.config.taskbar_capsule.enabled = false;
                    self.save_config();
                    ctx.request_repaint();
                }
                PlatformEvent::TrayQuickAdd | PlatformEvent::HotkeyQuickAdd => {
                    self.show_and_focus_main(ctx);
                    self.open_quick_add(false);
                }
                PlatformEvent::TrayToggleWidget => {
                    let next = !self.config.widget.enabled;
                    self.set_desktop_widget_enabled(next);
                }
                PlatformEvent::TrayToggleQuadrantWidget => {
                    let next = !self.config.quadrant_widget.enabled;
                    self.set_quadrant_widget_enabled(next);
                }
                PlatformEvent::TrayToggleMiniPomodoro => {
                    let next = !self.config.show_mini_pomodoro_widget;
                    self.set_mini_pomodoro_enabled(next);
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
                PlatformEvent::TraySyncNow => self.trigger_full_sync(),
                PlatformEvent::TrayQuit => {
                    tracing::info!("Clean quit requested from tray");
                    self.quit_cleanly();
                }
                PlatformEvent::EnforceHiddenMain => {
                    if !self.main_visible {
                        let _ = platform::hide_main_window_to_tray();
                    }
                    self.widget_style_applied = false;
                    self.quadrant_widget_style_applied = false;
                    self.mini_pomodoro_style_applied = false;
                }
                PlatformEvent::SystemPowerResumed => {
                    tracing::info!("System resumed from sleep/hibernate — refreshing dates, weather & sync");
                    self.cached_taskbar_dark = None;
                    let cur_day = Local::now().date_naive();
                    if cur_day != self.last_reminder_day {
                        let prev_day = self.last_reminder_day;
                        self.last_reminder_day = cur_day;
                        self.notified_reminders.clear();
                        self.advance_dates_on_day_rollover(prev_day, cur_day);
                    }
                    self.sync_tray_tooltip();
                    if self.config.weather.enabled {
                        self.trigger_weather_refresh();
                    }
                    if (platform::has_saved_tokens()
                        && !self.effective_google_credentials().0.is_empty())
                        || self.config.dav.enabled
                        || !self.config.ics_subscriptions.is_empty()
                    {
                        self.trigger_full_sync();
                    }
                    ctx.request_repaint();
                }
                PlatformEvent::DisplayChanged => {
                    tracing::info!("Display topology or DPI changed — re-clamping widgets & taskbar pill");
                    self.cached_taskbar_dark = None;
                    self.last_embedded_capsule_state = None;
                    self.clamp_widgets_to_visible_displays(ctx);
                    ctx.request_repaint();
                }
                PlatformEvent::SystemShutdown => {
                    tracing::info!("System shutdown event — flushing active drawers & saving state");
                    self.flush_active_drawers();
                    self.save_config();
                    self.save_cache();
                }
            }
        }
    }

    fn check_eye_care_break(&mut self) {
        if !self.config.eye_care_enabled {
            self.eye_care_prompt_open = false;
            return;
        }
        let today = Local::now().date_naive();
        if self.eye_care_paused_day == Some(today) {
            self.eye_care_prompt_open = false;
            return;
        }
        if let Some(until) = self.eye_care_snooze_until {
            if Instant::now() < until {
                return;
            }
            self.eye_care_snooze_until = None;
        }
        let interval_secs = u64::from(self.config.eye_care_interval_mins.clamp(10, 120)) * 60;
        if !self.eye_care_prompt_open && self.eye_care_since.elapsed().as_secs() >= interval_secs {
            self.eye_care_prompt_open = true;
            let (title, body) = if self.i18n().is_zh() {
                (
                    "护眼与久坐提醒",
                    "已连续用眼一段时间，远眺 20 秒、喝口水活动一下吧～",
                )
            } else {
                (
                    "Eye-Care Break",
                    "Time to look 20 ft away for 20s and stretch!",
                )
            };
            platform::send_desktop_notification(title, body);
            if self.config.enable_reminder_sound {
                platform::play_notification_chime();
            }
        }
    }

    pub fn sync_tray_tooltip(&mut self) {
        let today = Local::now().date_naive();
        let is_zh = self.i18n().is_zh();
        let today_cnt = self
            .cache
            .tasks
            .iter()
            .filter(|t| t.is_active() && (t.due_date == Some(today) || t.is_overdue(today)))
            .count();
        let tip = if self.pomodoro.running {
            if is_zh {
                let phase = if self.pomodoro.is_break { "休息" } else { "专注" };
                format!(
                    "DeskDo — {phase} {} · 今日 {today_cnt} 项待办",
                    self.pomodoro.formatted()
                )
            } else {
                let phase = if self.pomodoro.is_break { "Break" } else { "Focus" };
                format!(
                    "DeskDo — {phase} {} · {today_cnt} due today",
                    self.pomodoro.formatted()
                )
            }
        } else if today_cnt > 0 {
            if is_zh {
                format!("DeskDo — 今日 {today_cnt} 项待办")
            } else {
                format!("DeskDo — {today_cnt} tasks due today")
            }
        } else if is_zh {
            "DeskDo — 今日待办已清空".to_string()
        } else {
            "DeskDo — All caught up today".to_string()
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
            self.trigger_full_sync();
        }
        if self.pending_undo.is_some()
            && !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z))
        {
            self.apply_undo();
            let msg = self.i18n().pick("已撤销上一步操作", "Action undone").to_string();
            self.set_banner(msg);
        }
    }

    /// Runs AFTER main workspace & modals so inline controls (Quick Add `#list` picker,
    /// sidebar list rename, and any open egui date/time/color/dropdown popup) get first chance
    /// to consume `Escape` cleanly before closing the outer modal or detail drawer.
    fn handle_escape_key(&mut self, ctx: &egui::Context) {
        if egui::Popup::is_any_open(ctx) {
            return;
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
            } else if self.rename_list_target.is_some() {
                self.rename_list_target = None;
            } else if self.readonly_event_detail.is_some() {
                self.readonly_event_detail = None;
            } else if self.event_edit_draft.is_some() {
                self.flush_active_drawers();
                self.event_edit_draft = None;
            } else if self.edit_draft.is_some() {
                self.flush_active_drawers();
                self.edit_draft = None;
            } else if self.batch_select_mode || !self.selected_task_ids.is_empty() {
                self.batch_select_mode = false;
                self.selected_task_ids.clear();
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

        let mins = duration_minutes.max(1);
        if let Some(ref tid) = task_id {
            self.cache.add_task_focus_minutes(tid, mins as u32);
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
                duration_minutes: mins,
                completed_task: actually_completed,
                finished_at: Utc::now(),
            },
        );
        self.cache.pomodoro_history.truncate(100);
        self.save_cache();

        let msg = if self.i18n().is_zh() {
            if actually_completed {
                format!("已记录 {} 分钟专注并完成任务「{}」", mins, resolved_title)
            } else {
                format!("已记录 {} 分钟专注：「{}」", mins, resolved_title)
            }
        } else if actually_completed {
            format!("Logged {}m focus & completed \"{}\"", mins, resolved_title)
        } else {
            format!("Logged {}m focus on \"{}\"", mins, resolved_title)
        };
        self.set_banner(msg);
    }
}

/// Applies modified fields from `draft` to `cache` only when at least one field actually changed,
/// returning `true` if `cache` was mutated (so simply inspecting & closing a task never triggers sync).
pub fn apply_task_draft_if_dirty(
    cache: &mut CachedData,
    draft: &TaskEditDraft,
    enqueue: bool,
) -> bool {
    let Some(existing) = cache
        .tasks
        .iter()
        .find(|t| t.id == draft.task_id && !t.deleted)
        .cloned()
    else {
        return false;
    };
    let title = draft.title.trim().to_string();
    if title.is_empty() {
        return false;
    }
    let parsed_date = if draft.due_text.trim().is_empty() {
        None
    } else {
        NaiveDate::parse_from_str(draft.due_text.trim(), "%Y-%m-%d")
            .ok()
            .or(existing.due_date)
    };
    let parsed_time = if draft.time_text.trim().is_empty() {
        None
    } else {
        NaiveTime::parse_from_str(draft.time_text.trim(), "%H:%M")
            .ok()
            .or(existing.reminder_time)
    };
    let existing_notes_clean =
        crate::storage::strip_metadata_from_notes(existing.notes.as_deref()).unwrap_or_default();
    let existing_notes_opt = if existing_notes_clean.trim().is_empty() {
        None
    } else {
        Some(existing_notes_clean)
    };
    let draft_notes_opt = if draft.notes.trim().is_empty() {
        None
    } else {
        Some(draft.notes.clone())
    };

    let core_dirty = title != existing.title
        || draft_notes_opt != existing_notes_opt
        || parsed_date != existing.due_date
        || parsed_time != existing.reminder_time
        || draft.priority != existing.priority
        || draft.quadrant != existing.quadrant;
    let rec_dirty = draft.recurrence != existing.recurrence;
    let est_dirty = draft.estimate_minutes != existing.estimate_minutes;
    let list_dirty = draft.list_id != existing.list_id
        && cache.task_lists.iter().any(|l| l.id == draft.list_id);

    if !(core_dirty || rec_dirty || est_dirty || list_dirty) {
        return false;
    }

    if core_dirty {
        cache.update_task(
            &draft.task_id,
            title,
            draft_notes_opt,
            parsed_date,
            parsed_time,
            draft.priority,
            draft.quadrant,
            enqueue,
        );
    }
    if rec_dirty {
        cache.set_task_recurrence(&draft.task_id, draft.recurrence, enqueue);
    }
    if est_dirty {
        cache.set_task_estimate(&draft.task_id, draft.estimate_minutes, enqueue);
    }
    if list_dirty {
        cache.move_task_to_list(&draft.task_id, draft.list_id.clone(), enqueue);
    }
    true
}

/// Applies modified fields from `draft` to `cache` only when at least one field actually changed,
/// returning `true` if `cache` was mutated (never triggers spurious sync on read-only inspection).
pub fn apply_event_draft_if_dirty(
    cache: &mut CachedData,
    draft: &EventEditDraft,
    enqueue: bool,
) -> bool {
    let Some(existing) = cache.events.iter().find(|e| e.id == draft.event_id).cloned() else {
        return false;
    };
    let title = draft.summary.trim().to_string();
    if title.is_empty() {
        return false;
    }
    let parsed_date = NaiveDate::parse_from_str(draft.date_text.trim(), "%Y-%m-%d")
        .unwrap_or(existing.start_date);
    let parsed_end_date = NaiveDate::parse_from_str(draft.end_date_text.trim(), "%Y-%m-%d")
        .ok()
        .map(|d| d.max(parsed_date))
        .unwrap_or_else(|| existing.end_date.max(parsed_date));
    let parsed_start = if draft.all_day || draft.start_time_text.trim().is_empty() {
        None
    } else {
        NaiveTime::parse_from_str(draft.start_time_text.trim(), "%H:%M")
            .ok()
            .or(existing.start_time)
    };
    let parsed_end = if draft.all_day || draft.end_time_text.trim().is_empty() {
        None
    } else {
        NaiveTime::parse_from_str(draft.end_time_text.trim(), "%H:%M")
            .ok()
            .or(existing.end_time)
    };
    let draft_desc = if draft.description.trim().is_empty() {
        None
    } else {
        Some(draft.description.clone())
    };
    let existing_desc = existing
        .description
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let existing_end_date = existing.end_date.max(existing.start_date);

    let dirty = title != existing.summary
        || draft_desc != existing_desc
        || parsed_date != existing.start_date
        || parsed_end_date != existing_end_date
        || draft.all_day != existing.all_day
        || (!draft.all_day
            && (parsed_start != existing.start_time || parsed_end != existing.end_time));

    if !dirty {
        return false;
    }

    cache.update_calendar_event_range(
        &draft.event_id,
        title,
        draft_desc,
        parsed_date,
        Some(parsed_end_date),
        parsed_start,
        parsed_end,
        draft.all_day,
        enqueue,
    );
    true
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
        self.poll_local_api_commands();

        if self.local_api_server.is_some()
            && self.last_local_api_snap_at.elapsed() >= StdDuration::from_secs(2)
            && (self
                .local_api_dirty
                .swap(false, std::sync::atomic::Ordering::AcqRel)
                || self.pomodoro.running)
        {
            self.push_local_api_snapshot();
        }

        // On Windows, a truly SW_HIDE (!WS_VISIBLE) root window never receives WM_PAINT,
        // which starves all immediate secondary desktop widget clicks. Transition `--minimized`
        // startup to an invisible alpha-0 off-screen WS_EX_TOOLWINDOW with WS_VISIBLE intact
        // (paired with `with_taskbar(false)` on creation) so Explorer never shows a button!
        if !self.main_visible && !self.minimized_cloak_applied {
            if cfg!(windows) {
                if platform::hide_main_window_to_tray() {
                    self.minimized_cloak_applied = true;
                }
            } else {
                self.minimized_cloak_applied = true;
            }
        }

        // If the OS / second-instance mutex restored our hidden window directly via Win32,
        // automatically flip `main_visible = true` so the workspace renders immediately (never blank!).
        // Never uncloak from spurious cold-boot `focused == Some(true)` while intentionally cloaked!
        if !self.main_visible && !platform::is_main_window_cloaked() {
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

        // Daily midnight / sleep rollover cleanup: advance selections parked on yesterday to today
        // and clear reminder dedup state so notifications never grow stale across days.
        let cur_day = Local::now().date_naive();
        if cur_day != self.last_reminder_day {
            let prev_day = self.last_reminder_day;
            self.last_reminder_day = cur_day;
            self.notified_reminders.clear();
            self.advance_dates_on_day_rollover(prev_day, cur_day);
            self.sync_tray_tooltip();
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
                    if self.config.enable_reminder_sound {
                        platform::play_notification_chime();
                    }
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

        // Periodic upcoming reminder, eye-care break check, tray tooltip refresh & proxy-change recovery every 30s
        if self.last_reminder_check.elapsed() >= StdDuration::from_secs(30) {
            self.last_reminder_check = Instant::now();
            self.check_upcoming_reminders();
            self.check_eye_care_break();
            self.sync_tray_tooltip();

            let cur_proxy = platform::detect_system_proxy();
            if cur_proxy != self.last_observed_system_proxy {
                tracing::info!(
                    "System proxy changed ({:?} -> {:?})",
                    self.last_observed_system_proxy,
                    cur_proxy
                );
                self.last_observed_system_proxy = cur_proxy;
                if platform::has_saved_tokens()
                    && self.sync_status != SyncStatus::Syncing
                    && !self.effective_google_credentials().0.is_empty()
                    && (!self.cache.pending_ops.is_empty()
                        || matches!(
                            self.sync_status,
                            SyncStatus::Offline(_) | SyncStatus::Error(_)
                        ))
                {
                    self.sync_retry_attempts = 0;
                    self.next_sync_retry_at = None;
                    self.trigger_google_sync_now();
                }
            }
        }

        if let Some(dirty_since) = self.widget_config_dirty_since {
            if dirty_since.elapsed() >= StdDuration::from_millis(400) {
                self.widget_config_dirty_since = None;
                self.save_config();
            } else {
                ctx.request_repaint_after(StdDuration::from_millis(200));
            }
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

        // 1. Flush 600ms debounced client-mutation sync (coalesces rapid clicks/checks into 1 push)
        if let Some(due_at) = self.pending_mutation_sync_at {
            let now = Instant::now();
            if now >= due_at {
                self.pending_mutation_sync_at = None;
                self.trigger_google_sync_now();
            } else {
                ctx.request_repaint_after(due_at.saturating_duration_since(now));
            }
        }

        // 2. Short-backoff automatic retry (30s -> 120s -> 300s) when offline ops failed to push
        if let Some(retry_at) = self.next_sync_retry_at {
            if self.cache.pending_ops.is_empty() || !platform::has_saved_tokens() {
                self.next_sync_retry_at = None;
                self.sync_retry_attempts = 0;
            } else {
                let now = Instant::now();
                if now >= retry_at && self.sync_status != SyncStatus::Syncing {
                    self.next_sync_retry_at = None;
                    self.trigger_google_sync_now();
                } else if now < retry_at {
                    let rem = retry_at.saturating_duration_since(now);
                    ctx.request_repaint_after(rem.min(StdDuration::from_secs(30)));
                }
            }
        }

        // 3. Periodic full sync (default 30m: Google Tasks/Calendar + subscribed ICS + WebDAV/CalDAV)
        if self.config.auto_sync_interval_secs >= 30
            && self.sync_status == SyncStatus::Idle
            && self.last_auto_sync.elapsed()
                >= StdDuration::from_secs(self.config.auto_sync_interval_secs)
            && ((platform::has_saved_tokens() && !self.effective_google_credentials().0.is_empty())
                || self.config.dav.enabled
                || !self.config.ics_subscriptions.is_empty())
        {
            self.trigger_full_sync();
            self.last_auto_sync = Instant::now();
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

        let palette = self.palette();
        let theme_key = (
            self.config.theme,
            self.config.accent,
            palette.is_dark,
            self.config.window_backdrop,
        );
        if self.applied_main_theme != Some(theme_key) {
            palette.apply_to_ctx(ctx);
            let _ = platform::apply_main_window_chrome(
                palette.is_dark,
                (palette.bg.r(), palette.bg.g(), palette.bg.b()),
            );
            self.dwm_backdrop_active = platform::apply_main_window_backdrop(
                self.config.window_backdrop.dwm_mode(),
                palette.is_dark,
            );
            // Re-sync native opacity whenever backdrop mode changes (Mica/Acrylic cannot share WS_EX_LAYERED).
            self.applied_main_opacity = None;
            self.mini_pomodoro_style_applied = false;
            self.applied_main_theme = Some(theme_key);
        }

        // Apply main window transparency (Win32 native LWA_ALPHA with safe visibility floor).
        // When Win11 Mica/Acrylic DWM backdrop is active, keep native opacity at 1.0 (no WS_EX_LAYERED conflict).
        let backdrop_owns_transparency = cfg!(windows)
            && self.config.window_backdrop != crate::config::WindowBackdrop::Solid
            && self.dwm_backdrop_active;
        let desired_main_opacity = if backdrop_owns_transparency {
            1.0
        } else {
            self.config
                .main_window_opacity
                .clamp(crate::config::MAIN_WINDOW_OPACITY_MIN, 1.0)
        };
        if self.main_visible
            && self
                .applied_main_opacity
                .is_none_or(|o| (o - desired_main_opacity).abs() > 0.005)
            && (platform::apply_main_window_opacity(desired_main_opacity) || !cfg!(windows))
        {
            self.applied_main_opacity = Some(desired_main_opacity);
            ctx.request_repaint();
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
            self.handle_escape_key(ctx);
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

        // 4. Native Win32 Embedded Taskbar Capsule (WS_CHILD inside Shell_TrayWnd, 0 KB RAM when off)
        taskbar_capsule::sync_embedded_taskbar_capsule(self, ctx, palette);

        // 5. Optional Floating Mini Pomodoro Bar (always-on-top compact focus capsule, 0 KB when off)
        if self.config.show_mini_pomodoro_widget {
            mini_pomodoro::render_mini_pomodoro_viewport(self, ctx, palette);
        }

        // Low-frequency 30s background safety wakeup: guarantees desktop reminders, auto-sync,
        // weather refresh, midnight rollover, and live countdown badges still fire reliably even
        // when the main window is hidden in tray and the taskbar capsule is disabled (~0% CPU).
        ctx.request_repaint_after(StdDuration::from_secs(30));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if cfg!(windows) && !self.dwm_backdrop_active {
            self.palette().bg.to_normalized_gamma_f32()
        } else {
            egui::Rgba::TRANSPARENT.to_array()
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_active_drawers();
        self.save_config();
        self.save_cache();
        platform::cleanup_platform_services();
    }
}

/// Safely checks whether an OpenType/TrueType Collection (`.ttc`) buffer contains `index`
/// before passing `FontData.index` to `epaint`/`ab_glyph` (which panics on out-of-range indices).
pub fn ttc_has_face_index(bytes: &[u8], index: u32) -> bool {
    if index == 0 {
        return true;
    }
    if bytes.len() < 12 || &bytes[0..4] != b"ttcf" {
        return false;
    }
    let num_fonts = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    index < num_fonts
}

pub fn install_lightweight_fonts(ctx: &egui::Context, use_full_system_font: bool) {
    use std::borrow::Cow;

    let mut fonts = egui::FontDefinitions::empty();
    let mut regular_family: Vec<String> = Vec::new();
    let mut semibold_family: Vec<String> = Vec::new();

    let to_font_data = |bytes: Cow<'static, [u8]>,
                        prefer_index: u32,
                        tweak: egui::FontTweak|
     -> Arc<egui::FontData> {
        let index = if ttc_has_face_index(&bytes, prefer_index) {
            prefer_index
        } else {
            0
        };
        let mut fd = match bytes {
            Cow::Borrowed(slice) => egui::FontData::from_static(slice),
            Cow::Owned(vec) => egui::FontData::from_owned(vec),
        };
        fd.index = index;
        fd.tweak = tweak;
        Arc::new(fd)
    };

    let win_fonts_dir = std::env::var("WINDIR")
        .map(|w| format!(r"{w}\Fonts"))
        .unwrap_or_else(|_| r"C:\Windows\Fonts".to_string());

    let load_system_cjk = |bold: bool| -> Option<(String, Cow<'static, [u8]>, u32)> {
        let mut candidates: Vec<(String, u32)> = if bold {
            vec![
                (format!(r"{win_fonts_dir}\msyhbd.ttc"), 1),
                (format!(r"{win_fonts_dir}\msyhbd.ttf"), 0),
            ]
        } else {
            // Prefer Microsoft YaHei UI (index 1 in msyh.ttc) tuned specifically for crisp Windows UI text;
            // intentionally exclude ultra-thin DengXian (Deng.ttf) which blurs without ClearType hinting.
            vec![
                (format!(r"{win_fonts_dir}\msyh.ttc"), 1),
                (format!(r"{win_fonts_dir}\msyh.ttf"), 0),
                (format!(r"{win_fonts_dir}\simhei.ttf"), 0),
                (format!(r"{win_fonts_dir}\simsun.ttc"), 0),
            ]
        };
        if !bold {
            candidates.push((
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(),
                0,
            ));
        } else {
            candidates.push((
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc".to_string(),
                0,
            ));
        }
        for (path, prefer_idx) in candidates {
            if let Some(bytes) = platform::load_font_bytes_shared(&path) {
                return Some((path, bytes, prefer_idx));
            }
        }
        None
    };

    let segoe_tweak = egui::FontTweak {
        scale: 1.0,
        y_offset_factor: 0.02,
        ..Default::default()
    };

    if use_full_system_font {
        // 1. Regular family: OS-mapped Segoe UI + Microsoft YaHei UI (0 KB private heap RAM)
        let segoe_path = format!(r"{win_fonts_dir}\segoeui.ttf");
        if let Some(bytes) = platform::load_font_bytes_shared(&segoe_path) {
            fonts
                .font_data
                .insert("segoe_ui".to_owned(), to_font_data(bytes, 0, segoe_tweak));
            regular_family.push("segoe_ui".to_owned());
        }
        let mut has_full_cjk = false;
        if let Some((path, bytes, idx)) = load_system_cjk(false) {
            let resolved_idx = if ttc_has_face_index(&bytes, idx) { idx } else { 0 };
            tracing::info!("Mapped primary system CJK font: {path} (face index {resolved_idx})");
            fonts.font_data.insert(
                "system_cjk_full".to_owned(),
                to_font_data(bytes, idx, egui::FontTweak::default()),
            );
            regular_family.push("system_cjk_full".to_owned());
            has_full_cjk = true;
        }
        if !has_full_cjk {
            fonts.font_data.insert(
                "noto_sc_subset".to_owned(),
                Arc::new(egui::FontData::from_static(NOTO_SC_SUBSET)),
            );
            regular_family.push("noto_sc_subset".to_owned());
        }

        // 2. True Semibold family for headings, active nav & CTA buttons (OS-mapped, 0 KB heap RAM)
        let segoe_sb_path = format!(r"{win_fonts_dir}\seguisb.ttf");
        if let Some(bytes) = platform::load_font_bytes_shared(&segoe_sb_path) {
            fonts.font_data.insert(
                "segoe_ui_semibold".to_owned(),
                to_font_data(bytes, 0, segoe_tweak),
            );
            semibold_family.push("segoe_ui_semibold".to_owned());
        }
        if let Some((path, bytes, idx)) = load_system_cjk(true) {
            let resolved_idx = if ttc_has_face_index(&bytes, idx) { idx } else { 0 };
            tracing::info!("Mapped Semibold system CJK font: {path} (face index {resolved_idx})");
            fonts.font_data.insert(
                "system_cjk_semibold".to_owned(),
                to_font_data(bytes, idx, egui::FontTweak::default()),
            );
            semibold_family.push("system_cjk_semibold".to_owned());
        }
        // Always fall back to regular family for any glyph not covered by Semibold faces
        for name in &regular_family {
            if !semibold_family.contains(name) {
                semibold_family.push(name.clone());
            }
        }
    } else {
        // Lightweight embedded font + OS-mapped full CJK fallback
        fonts.font_data.insert(
            "noto_sc_subset".to_owned(),
            Arc::new(egui::FontData::from_static(NOTO_SC_SUBSET)),
        );
        regular_family.push("noto_sc_subset".to_owned());
        if let Some((path, bytes, idx)) = load_system_cjk(false) {
            tracing::info!("Mapped fallback system CJK font: {path}");
            fonts.font_data.insert(
                "system_cjk_fallback".to_owned(),
                to_font_data(bytes, idx, egui::FontTweak::default()),
            );
            regular_family.push("system_cjk_fallback".to_owned());
        }
        semibold_family = regular_family.clone();
    }

    tracing::info!(
        "Installed font stacks: regular={:?}, semibold={:?}",
        regular_family,
        semibold_family
    );
    fonts
        .families
        .insert(egui::FontFamily::Proportional, regular_family.clone());
    fonts
        .families
        .insert(egui::FontFamily::Monospace, regular_family);
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), semibold_family);
    ctx.set_fonts(fonts);
}
