use serde::{Deserialize, Serialize};

/// Event channel names emitted from Rust to the frontend.
pub mod events {
    pub const APPS_UPDATED: &str = "apps-updated";
    pub const SYSTEM_UPDATED: &str = "system-updated";
    pub const THEME_UPDATED: &str = "theme-updated";
    pub const MEDIA_UPDATED: &str = "media-updated";
    pub const AGENTS_UPDATED: &str = "agents-updated";
    pub const AGENT_ALERT: &str = "agent-alert";
    pub const FULLSCREEN_CHANGED: &str = "fullscreen-changed";
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Wing {
    Left,
    Right,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum GlassMode {
    LightLocked,
    AutoWindows,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Working,
    NeedsInput,
    Done,
    Idle,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AlertSeverity {
    Done,
    NeedsInput,
    Info,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppItem {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_data_url: Option<String>,
    pub wing: Wing,
    pub pinned: bool,
    pub running: bool,
    pub focused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hwnd: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppsState {
    pub left_pinned: Vec<AppItem>,
    pub right_pinned: Vec<AppItem>,
    pub unpinned_running: Vec<AppItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThemeState {
    pub is_dark: bool,
    pub accent_hex: String,
    pub accent_rgb: [u8; 3],
    pub glass_mode: GlassMode,
}

impl Default for ThemeState {
    fn default() -> Self {
        Self {
            is_dark: false,
            accent_hex: "#0078D4".to_string(),
            accent_rgb: [0, 120, 212],
            glass_mode: GlassMode::LightLocked,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub wifi_connected: bool,
    pub wifi_ssid: String,
    pub wifi_bars: u8,
    pub bluetooth_enabled: bool,
    pub battery_percent: u8,
    pub battery_charging: bool,
    pub battery_present: bool,
    pub volume_percent: u8,
    pub volume_muted: bool,
    pub mic_muted: bool,
    pub fullscreen_active: bool,
}

impl Default for SystemStatus {
    fn default() -> Self {
        Self {
            wifi_connected: true,
            wifi_ssid: "Connected".to_string(),
            wifi_bars: 3,
            bluetooth_enabled: true,
            battery_percent: 100,
            battery_charging: false,
            battery_present: false,
            volume_percent: 65,
            volume_muted: false,
            mic_muted: false,
            fullscreen_active: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub playing: bool,
    pub has_session: bool,
    pub title: String,
    pub artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_art_data_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dominant_color_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CodingAgent {
    pub id: String,
    pub name: String,
    pub status: AgentStatus,
    pub task_summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
    pub updated_at_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hwnd: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_data_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PinnedAppConfig {
    pub id: String,
    pub name: String,
    pub exe_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub wing: Wing,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_data_url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default)]
    pub config_version: u32,
    pub glass_mode: GlassMode,
    pub hide_native_taskbar: bool,
    pub show_start_button: bool,
    pub finish_glow_enabled: bool,
    pub left_pinned: Vec<PinnedAppConfig>,
    pub right_pinned: Vec<PinnedAppConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            config_version: 2,
            glass_mode: GlassMode::AutoWindows,
            hide_native_taskbar: true,
            show_start_button: true,
            finish_glow_enabled: true,
            left_pinned: vec![
                PinnedAppConfig {
                    id: "explorer".to_string(),
                    name: "File Explorer".to_string(),
                    exe_path: "C:\\Windows\\explorer.exe".to_string(),
                    args: None,
                    wing: Wing::Left,
                    icon_data_url: None,
                },
                PinnedAppConfig {
                    id: "terminal".to_string(),
                    name: "Terminal".to_string(),
                    exe_path: "wt.exe".to_string(),
                    args: None,
                    wing: Wing::Left,
                    icon_data_url: None,
                },
            ],
            right_pinned: vec![PinnedAppConfig {
                id: "settings".to_string(),
                name: "Settings".to_string(),
                exe_path: "ms-settings:".to_string(),
                args: None,
                wing: Wing::Right,
                icon_data_url: None,
            }],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NotchBoundsPayload {
    pub expanded: bool,
    pub window_height: f64,
    #[serde(default)]
    pub cutout_width: Option<f64>,
    #[serde(default)]
    pub pill_width: Option<f64>,
    pub hit_rects: Vec<HitRect>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentAlertPayload {
    pub agent_id: String,
    pub agent_name: String,
    pub status: AgentStatus,
    pub message: String,
    pub severity: AlertSeverity,
    pub timestamp_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FullscreenChangedPayload {
    pub fullscreen_active: bool,
}
