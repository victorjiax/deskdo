use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    ZhCn,
    EnUs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemePreset {
    System,
    #[default]
    Dark,
    Light,
    Midnight,
    Forest,
    Rose,
    Paper,
}

impl ThemePreset {
    pub const ALL: &'static [ThemePreset] = &[
        ThemePreset::System,
        ThemePreset::Dark,
        ThemePreset::Light,
        ThemePreset::Midnight,
        ThemePreset::Forest,
        ThemePreset::Rose,
        ThemePreset::Paper,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AccentPreset {
    #[default]
    Emerald,
    Ocean,
    Amber,
    Coral,
    Violet,
    Slate,
    Wallpaper,
}

impl AccentPreset {
    pub const ALL: &'static [AccentPreset] = &[
        AccentPreset::Emerald,
        AccentPreset::Ocean,
        AccentPreset::Amber,
        AccentPreset::Coral,
        AccentPreset::Violet,
        AccentPreset::Slate,
        AccentPreset::Wallpaper,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DesktopCalendarViewMode {
    #[default]
    Month,
    Week,
    Day,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetConfig {
    /// Whether the DeskCal-style Calendar+Tasks desktop widget window is visible.
    pub enabled: bool,
    /// Active view inside the Desktop Calendar Widget (`Month` / `Week` / `Day`).
    pub view_mode: DesktopCalendarViewMode,
    /// Lock widget position and size to prevent accidental dragging.
    pub locked: bool,
    /// Keep widget pinned below all normal windows (Win32 desktop layer).
    pub pin_to_desktop: bool,
    /// Make widget click-through when locked (Windows only).
    pub click_through_when_locked: bool,
    /// Hide the top title/action bar for a minimal calendar-only look.
    pub hide_top_bar: bool,
    /// Auto-hide top bar until mouse hovers near the widget header.
    pub hover_reveal_top_bar: bool,
    /// Show the inline tasks panel inside the desktop widget.
    pub show_tasks: bool,
    /// Background opacity in 0.30..=1.0.
    pub opacity: f32,
    /// Font scale in 0.85..=1.35.
    pub font_scale: f32,
    /// Saved window position (x, y) in logical pixels.
    pub pos: [f32; 2],
    /// Saved window size (width, height) in logical pixels.
    pub size: [f32; 2],
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            view_mode: DesktopCalendarViewMode::Month,
            locked: false,
            pin_to_desktop: true,
            click_through_when_locked: false,
            hide_top_bar: false,
            hover_reveal_top_bar: false,
            show_tasks: true,
            opacity: 0.92,
            font_scale: 1.0,
            pos: [1080.0, 50.0],
            size: [360.0, 610.0],
        }
    }
}

/// Independent configuration for the Four-Quadrant (Eisenhower Matrix) desktop widget.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QuadrantWidgetConfig {
    pub enabled: bool,
    pub locked: bool,
    pub pin_to_desktop: bool,
    pub click_through_when_locked: bool,
    pub hide_top_bar: bool,
    pub hover_reveal_top_bar: bool,
    pub opacity: f32,
    pub font_scale: f32,
    pub pos: [f32; 2],
    pub size: [f32; 2],
}

impl Default for QuadrantWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            locked: false,
            pin_to_desktop: true,
            click_through_when_locked: false,
            hide_top_bar: false,
            hover_reveal_top_bar: false,
            opacity: 0.92,
            font_scale: 1.0,
            pos: [610.0, 50.0],
            size: [450.0, 520.0],
        }
    }
}

/// Taskbar Calendar Flyout configuration (replaces or complements Windows taskbar clock calendar).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarCalendarConfig {
    /// Enable the bottom-right Taskbar Calendar Flyout (Calendar + Today's Tasks + Pomodoro + Weather).
    pub enabled: bool,
    /// Experimental: intercept clicks on the Windows taskbar bottom-right clock area to open DeskDo's Calendar Flyout.
    pub intercept_windows_clock: bool,
    /// Clicking the DeskDo tray icon toggles the Calendar Flyout instead of opening the full main window.
    pub tray_click_opens_flyout: bool,
    /// Global shortcut to toggle the Taskbar Calendar Flyout (default "Alt+C").
    pub toggle_hotkey: String,
}

impl Default for TaskbarCalendarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            intercept_windows_clock: false,
            tray_click_opens_flyout: false,
            toggle_hotkey: "Alt+C".to_string(),
        }
    }
}

/// Zero-API-key Open-Meteo weather widget configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherConfig {
    pub enabled: bool,
    /// When true, resolves city automatically via IP geolocation (falls back to manual city if set).
    pub auto_location: bool,
    pub city_name: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub use_fahrenheit: bool,
    pub show_in_main_window: bool,
    pub show_in_flyout: bool,
    pub show_in_desktop_widget: bool,
}

impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_location: true,
            city_name: String::new(),
            latitude: None,
            longitude: None,
            use_fahrenheit: false,
            show_in_main_window: true,
            show_in_flyout: true,
            show_in_desktop_widget: true,
        }
    }
}

/// Read-only `.ics` (iCalendar) subscription feed (e.g. Outlook, Google, holidays, team schedule).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct IcsSubscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub color_hex: String,
    pub enabled: bool,
}

impl Default for IcsSubscription {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            url: String::new(),
            color_hex: "#0078D4".to_string(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutConfig {
    pub quick_add_global: String,
    pub toggle_main_global: String,
    pub quick_add_in_app: String,
    pub search_in_app: String,
    pub command_palette_in_app: String,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        Self {
            quick_add_global: "Ctrl+Alt+N".to_string(),
            toggle_main_global: "Ctrl+Alt+D".to_string(),
            quick_add_in_app: "Ctrl+N".to_string(),
            search_in_app: "Ctrl+F".to_string(),
            command_palette_in_app: "Ctrl+K".to_string(),
        }
    }
}

/// Where the native embedded taskbar capsule docks inside the Windows taskbar (`Shell_TrayWnd`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TaskbarCapsuleDock {
    /// Embedded just to the left of the Windows system tray (`TrayNotifyWnd`).
    #[default]
    TrayLeft,
    /// Embedded on the far left of the Windows taskbar (ideal for Win11 centered taskbar).
    TaskbarLeft,
}

/// Optional embedded rolling capsule pill docked directly inside the Windows taskbar (`Shell_TrayWnd`).
/// Cycles between live Weather, next Today Task/Event, and active Pomodoro Focus countdown.
/// Disabled by default (0 extra RAM when disabled).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarCapsuleConfig {
    pub enabled: bool,
    pub dock: TaskbarCapsuleDock,
    /// Horizontal fine-tune offset in logical pixels (-240..=240).
    pub offset_x: i32,
    pub show_weather: bool,
    pub show_tasks: bool,
    pub show_focus: bool,
    /// Rotation interval in seconds (3..=60, default 8).
    pub rotate_secs: u64,
}

impl Default for TaskbarCapsuleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            dock: TaskbarCapsuleDock::TrayLeft,
            offset_x: 0,
            show_weather: true,
            show_tasks: true,
            show_focus: true,
            rotate_secs: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateConfig {
    /// Whether to automatically check GitHub Releases shortly after startup.
    pub auto_check_on_startup: bool,
    /// Whether to route GitHub download (and fallback check) through `github_proxy_url`.
    pub use_github_proxy: bool,
    /// GitHub download mirror / proxy prefix (default `"https://gh-proxy.com/"`).
    /// Leave blank or disable `use_github_proxy` to download directly from GitHub.
    pub github_proxy_url: String,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            auto_check_on_startup: true,
            use_github_proxy: true,
            github_proxy_url: crate::updater::DEFAULT_GITHUB_PROXY.to_string(),
        }
    }
}

/// Windows 11 22H2+ native DWM backdrop preference (0 KB heap RAM; Win10 gracefully falls back to Solid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum WindowBackdrop {
    #[default]
    Solid,
    Mica,
    Acrylic,
}

impl WindowBackdrop {
    pub fn dwm_mode(self) -> u8 {
        match self {
            Self::Solid => 0,
            Self::Mica => 1,
            Self::Acrylic => 2,
        }
    }

    pub fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::Solid, true) => "标准柔光",
            (Self::Solid, false) => "Solid",
            (Self::Mica, true) => "Win11 云母",
            (Self::Mica, false) => "Mica",
            (Self::Acrylic, true) => "亚克力磨砂",
            (Self::Acrylic, false) => "Acrylic",
        }
    }
}

/// Optional visual grouping mode for the main Task List view (0 KB extra RAM).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TaskGroupMode {
    #[default]
    None,
    DueBucket,
    Priority,
    Quadrant,
}

impl TaskGroupMode {
    pub fn label(self, is_zh: bool) -> &'static str {
        match (self, is_zh) {
            (Self::None, true) => "不分组",
            (Self::None, false) => "Flat",
            (Self::DueBucket, true) => "按日期",
            (Self::DueBucket, false) => "By Date",
            (Self::Priority, true) => "按优先级",
            (Self::Priority, false) => "By Priority",
            (Self::Quadrant, true) => "按四象限",
            (Self::Quadrant, false) => "By Quadrant",
        }
    }
}

/// Optional WebDAV (JSON snapshot) / CalDAV (two-way calendar) sync configuration (0 KB RAM when disabled).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DavConfig {
    pub enabled: bool,
    /// `"webdav"` (JSON snapshot: Jianguoyun / Nextcloud / Synology) or `"caldav"` (iCloud / Nextcloud calendar)
    pub mode: String,
    pub server_url: String,
    pub username: String,
    /// Never serialized to plaintext `config.json`; stored via Windows Credential Manager (DPAPI).
    /// Still deserialized on load so legacy plaintext configs migrate automatically once.
    #[serde(default, skip_serializing)]
    pub password: String,
    /// Optional calendar display color for CalDAV events
    pub color_hex: String,
}

impl Default for DavConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: "webdav".to_string(),
            server_url: String::new(),
            username: String::new(),
            password: String::new(),
            color_hex: "#8B5CF6".to_string(),
        }
    }
}

/// Optional localhost-only REST API & MCP JSON-RPC 2.0 server (`127.0.0.1`).
/// Disabled by default (0 KB RAM); when enabled allows local AI assistants & scripts to read/write DeskDo.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalApiConfig {
    pub enabled: bool,
    pub port: u16,
    pub auth_token: String,
}

impl Default for LocalApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 4836,
            auth_token: format!("dk_{}", uuid::Uuid::new_v4().simple()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: Language,
    pub theme: ThemePreset,
    pub accent: AccentPreset,
    pub window_backdrop: WindowBackdrop,
    pub task_group_mode: TaskGroupMode,
    /// User-resizable right inspector / calendar agenda panel width (260..520 logical px).
    pub detail_drawer_width: f32,
    pub sidebar_collapsed: bool,
    /// Show the compact Today Overview card (progress bar, next event, focus total) in the left sidebar.
    pub show_sidebar_today_overview: bool,
    /// Optional: when opening/clicking a task, automatically focus & highlight its parent list in the sidebar.
    pub link_task_open_to_list: bool,
    pub start_with_windows: bool,
    /// When false (default), clicking Close on taskbar or window cleanly quits the entire app.
    /// Users can opt in to hide to system tray instead.
    pub minimize_to_tray_on_close: bool,
    pub auto_sync_interval_secs: u64,
    /// One-time migration marker so v0.1–v0.7.2 configs using the old 5-minute (300s) default
    /// upgrade once to the calmer 30-minute (1800s) interval while preserving custom user choices.
    #[serde(default)]
    pub sync_interval_v073_migrated: bool,
    pub enable_desktop_reminders: bool,
    /// Play a subtle native Windows system chime on reminder notifications and Pomodoro completion.
    pub enable_reminder_sound: bool,
    pub reminder_lead_minutes: i64,
    /// Optional Stretchly-style eye-care / posture break reminder (0 extra windows).
    pub eye_care_enabled: bool,
    pub eye_care_interval_mins: u32,
    pub show_completed_tasks: bool,
    pub week_starts_monday: bool,
    /// Show offline Chinese lunar dates, festivals & 24 solar terms on calendar views.
    pub show_lunar_calendar: bool,
    /// Show offline China statutory holiday Rest (休) / Workday (班) micro-badges on calendar cells.
    pub show_holiday_badges: bool,
    /// Show ISO week numbers (`W01`–`W53`) along the left edge of the Main Calendar month grid.
    pub show_iso_week_numbers: bool,
    /// Daily Pomodoro focus session target shown as a progress ring in Focus view.
    pub daily_focus_goal_pomodoros: u32,
    /// Show the compact always-on-top floating Mini Pomodoro bar.
    pub show_mini_pomodoro_widget: bool,
    /// Saved screen position `[x, y]` for the floating Mini Pomodoro bar.
    pub mini_pomodoro_pos: [f32; 2],
    /// Load native Windows Segoe UI + Microsoft YaHei UI TrueType fonts for crisp HiDPI rendering.
    /// Defaults to true on Windows; falls back to embedded lightweight Noto Sans SC subset.
    pub use_full_system_font: bool,
    /// One-time migration marker so v0.1–v0.5 configs with `use_full_system_font: false` upgrade once
    /// to crisp system-mapped fonts (0 KB private heap RAM) while still letting users opt back out.
    #[serde(default)]
    pub font_v2_migrated: bool,
    /// Main window opacity (0.50 = translucent .. 1.0 = fully opaque).
    pub main_window_opacity: f32,
    /// User-adjustable UI zoom factor (0.85 .. 1.30, default 1.0) for crystal-clear readability on any DPI.
    pub ui_zoom: f32,
    pub google_client_id: String,
    pub google_client_secret: String,
    /// Optional HTTP/HTTPS proxy URL (e.g. "http://127.0.0.1:7890").
    /// When empty, DeskDo automatically reads the Windows System Proxy (WinINET) and env vars.
    pub proxy_url: String,
    /// Optional personal Google API reverse-proxy mirror (e.g. Cloudflare Worker `https://gapi.example.com`)
    /// used automatically as a fallback when direct/system-proxy Google access fails.
    #[serde(default)]
    pub google_api_mirror_url: String,
    pub calendar_read_only: bool,
    /// Remembered default writable calendar ID for Quick Add / Desktop Widget / Flyout
    /// (empty = auto-pick primary Google calendar or CalDAV when Google is unavailable).
    #[serde(default)]
    pub default_calendar_id: String,
    pub hidden_calendar_ids: HashSet<String>,
    /// Optional user-defined `#RRGGBB` color overrides keyed by `calendar_id` (Google Calendar ID or `ics:<id>`).
    pub calendar_color_overrides: std::collections::HashMap<String, String>,
    pub ics_subscriptions: Vec<IcsSubscription>,
    pub dav: DavConfig,
    pub local_api: LocalApiConfig,
    pub widget: WidgetConfig,
    pub quadrant_widget: QuadrantWidgetConfig,
    pub taskbar_calendar: TaskbarCalendarConfig,
    pub taskbar_capsule: TaskbarCapsuleConfig,
    pub weather: WeatherConfig,
    pub shortcuts: ShortcutConfig,
    pub update: UpdateConfig,
}

/// Minimum allowed main-window opacity so users can never accidentally render the app invisible.
pub const MAIN_WINDOW_OPACITY_MIN: f32 = 0.50;
/// Minimum allowed desktop-widget opacity so text and controls always remain legible and clickable.
pub const WIDGET_OPACITY_MIN: f32 = 0.30;
/// Minimum logical size `[width, height]` for the Desktop Calendar Widget so top bar, calendar grid,
/// agenda list, and pinned quick-add bar remain clearly visible without occlusion.
pub const CALENDAR_WIDGET_MIN_SIZE: [f32; 2] = [320.0, 380.0];
/// Minimum logical size `[width, height]` for the Four-Quadrant Desktop Widget so all 4 quadrant
/// headers and task lists stay readable without crowding.
pub const QUADRANT_WIDGET_MIN_SIZE: [f32; 2] = [360.0, 360.0];

impl AppConfig {
    /// Clamps persisted numeric ranges (opacity, zoom, font scale, widget min sizes, sync interval)
    /// so upgrading from an older version or editing config.json manually can never break layout.
    pub fn sanitize(&mut self) {
        self.main_window_opacity = if self.main_window_opacity.is_finite() {
            self.main_window_opacity.clamp(MAIN_WINDOW_OPACITY_MIN, 1.0)
        } else {
            1.0
        };
        self.ui_zoom = if self.ui_zoom.is_finite() {
            self.ui_zoom.clamp(0.85, 1.30)
        } else {
            1.0
        };
        self.widget.opacity = if self.widget.opacity.is_finite() {
            self.widget.opacity.clamp(WIDGET_OPACITY_MIN, 1.0)
        } else {
            0.90
        };
        self.widget.font_scale = if self.widget.font_scale.is_finite() {
            self.widget.font_scale.clamp(0.85, 1.35)
        } else {
            1.0
        };
        self.widget.size[0] = if self.widget.size[0].is_finite() {
            self.widget.size[0].clamp(CALENDAR_WIDGET_MIN_SIZE[0], 1600.0)
        } else {
            360.0
        };
        self.widget.size[1] = if self.widget.size[1].is_finite() {
            self.widget.size[1].clamp(CALENDAR_WIDGET_MIN_SIZE[1], 1400.0)
        } else {
            610.0
        };
        self.quadrant_widget.opacity = if self.quadrant_widget.opacity.is_finite() {
            self.quadrant_widget.opacity.clamp(WIDGET_OPACITY_MIN, 1.0)
        } else {
            0.90
        };
        self.quadrant_widget.font_scale = if self.quadrant_widget.font_scale.is_finite() {
            self.quadrant_widget.font_scale.clamp(0.85, 1.35)
        } else {
            1.0
        };
        self.quadrant_widget.size[0] = if self.quadrant_widget.size[0].is_finite() {
            self.quadrant_widget.size[0].clamp(QUADRANT_WIDGET_MIN_SIZE[0], 1600.0)
        } else {
            450.0
        };
        self.quadrant_widget.size[1] = if self.quadrant_widget.size[1].is_finite() {
            self.quadrant_widget.size[1].clamp(QUADRANT_WIDGET_MIN_SIZE[1], 1400.0)
        } else {
            520.0
        };
        self.taskbar_capsule.rotate_secs = self.taskbar_capsule.rotate_secs.clamp(3, 60);
        self.taskbar_capsule.offset_x = self.taskbar_capsule.offset_x.clamp(-240, 240);
        self.daily_focus_goal_pomodoros = self.daily_focus_goal_pomodoros.clamp(1, 24);
        self.eye_care_interval_mins = self.eye_care_interval_mins.clamp(15, 120);
        if self.local_api.port < 1024 {
            self.local_api.port = 4836;
        }
        if self.local_api.auth_token.trim().is_empty() {
            self.local_api.auth_token = format!("dk_{}", uuid::Uuid::new_v4().simple());
        }
        if !self.font_v2_migrated {
            if cfg!(windows) {
                self.use_full_system_font = true;
            }
            self.font_v2_migrated = true;
        }
        if !self.sync_interval_v073_migrated {
            if self.auto_sync_interval_secs == 300 {
                self.auto_sync_interval_secs = 1800;
            }
            self.sync_interval_v073_migrated = true;
        }
        if self.auto_sync_interval_secs > 0 {
            self.auto_sync_interval_secs = self.auto_sync_interval_secs.clamp(60, 3600);
        }
        self.detail_drawer_width = if self.detail_drawer_width.is_finite() {
            self.detail_drawer_width.clamp(260.0, 520.0)
        } else {
            332.0
        };
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::ZhCn,
            theme: ThemePreset::Dark,
            accent: AccentPreset::Emerald,
            window_backdrop: WindowBackdrop::Solid,
            task_group_mode: TaskGroupMode::None,
            detail_drawer_width: 332.0,
            sidebar_collapsed: false,
            show_sidebar_today_overview: true,
            link_task_open_to_list: false,
            start_with_windows: false,
            minimize_to_tray_on_close: false,
            auto_sync_interval_secs: 1800,
            sync_interval_v073_migrated: true,
            enable_desktop_reminders: true,
            enable_reminder_sound: true,
            reminder_lead_minutes: 10,
            eye_care_enabled: false,
            eye_care_interval_mins: 45,
            show_completed_tasks: false,
            week_starts_monday: true,
            show_lunar_calendar: true,
            show_holiday_badges: true,
            show_iso_week_numbers: false,
            daily_focus_goal_pomodoros: 4,
            show_mini_pomodoro_widget: false,
            mini_pomodoro_pos: [1040.0, 24.0],
            use_full_system_font: cfg!(windows),
            font_v2_migrated: true,
            main_window_opacity: 1.0,
            ui_zoom: 1.0,
            google_client_id: std::env::var("DESKDO_GOOGLE_CLIENT_ID").unwrap_or_default(),
            google_client_secret: std::env::var("DESKDO_GOOGLE_CLIENT_SECRET").unwrap_or_default(),
            proxy_url: String::new(),
            google_api_mirror_url: String::new(),
            calendar_read_only: false,
            default_calendar_id: String::new(),
            hidden_calendar_ids: HashSet::new(),
            calendar_color_overrides: std::collections::HashMap::new(),
            ics_subscriptions: Vec::new(),
            dav: DavConfig::default(),
            local_api: LocalApiConfig::default(),
            widget: WidgetConfig::default(),
            quadrant_widget: QuadrantWidgetConfig::default(),
            taskbar_calendar: TaskbarCalendarConfig::default(),
            taskbar_capsule: TaskbarCapsuleConfig::default(),
            weather: WeatherConfig::default(),
            shortcuts: ShortcutConfig::default(),
            update: UpdateConfig::default(),
        }
    }
}
