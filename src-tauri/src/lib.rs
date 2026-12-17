pub mod models;
pub mod services;
pub mod win32;

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, State};

use crate::models::{
    events, AgentAlertPayload, AgentStatus, AlertSeverity, AppConfig, AppItem, AppsState,
    CodingAgent, MediaState, NotchBoundsPayload, PinnedAppConfig, SystemStatus, ThemeState, Wing,
};

/// Shared managed application state for IPC commands and background services.
pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub apps: Mutex<AppsState>,
    pub system: Mutex<SystemStatus>,
    pub theme: Mutex<ThemeState>,
    pub media: Mutex<MediaState>,
    pub agents: Mutex<Vec<CodingAgent>>,
    pub notch_bounds: Mutex<Option<NotchBoundsPayload>>,
}

impl Default for AppState {
    fn default() -> Self {
        let config = AppConfig::default();
        let left_pinned = config
            .left_pinned
            .iter()
            .map(|p| AppItem {
                id: p.id.clone(),
                name: p.name.clone(),
                exe_path: p.exe_path.clone(),
                args: p.args.clone(),
                icon_data_url: p.icon_data_url.clone(),
                wing: Wing::Left,
                pinned: true,
                running: false,
                focused: false,
                hwnd: None,
            })
            .collect();
        let right_pinned = config
            .right_pinned
            .iter()
            .map(|p| AppItem {
                id: p.id.clone(),
                name: p.name.clone(),
                exe_path: p.exe_path.clone(),
                args: p.args.clone(),
                icon_data_url: p.icon_data_url.clone(),
                wing: Wing::Right,
                pinned: true,
                running: false,
                focused: false,
                hwnd: None,
            })
            .collect();

        let now = now_ms();
        let agents = vec![
            CodingAgent {
                id: "antigravity".to_string(),
                name: "Antigravity".to_string(),
                status: AgentStatus::Idle,
                task_summary: "Waiting for workspace task".to_string(),
                started_at_ms: None,
                updated_at_ms: now,
                window_title: None,
                hwnd: None,
            },
            CodingAgent {
                id: "opencode".to_string(),
                name: "OpenCode".to_string(),
                status: AgentStatus::Idle,
                task_summary: "Idle".to_string(),
                started_at_ms: None,
                updated_at_ms: now,
                window_title: None,
                hwnd: None,
            },
        ];

        Self {
            config: Mutex::new(config),
            apps: Mutex::new(AppsState {
                left_pinned,
                right_pinned,
                unpinned_running: Vec::new(),
            }),
            system: Mutex::new(SystemStatus::default()),
            theme: Mutex::new(ThemeState::default()),
            media: Mutex::new(MediaState::default()),
            agents: Mutex::new(agents),
            notch_bounds: Mutex::new(None),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

// ============================================================================
// Apps & Launcher Commands
// ============================================================================

#[tauri::command]
fn get_apps_state(state: State<'_, AppState>) -> Result<AppsState, String> {
    state
        .apps
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock apps state: {e}"))
}

#[tauri::command]
fn launch_or_focus_app(
    app_id: String,
    exe_path: Option<String>,
    args: Option<Vec<String>>,
    hwnd: Option<u64>,
) -> Result<(), String> {
    let _ = (app_id, exe_path, args, hwnd);
    Ok(())
}

#[tauri::command]
fn pin_app(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    app: PinnedAppConfig,
) -> Result<AppsState, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|e| format!("Failed to lock config: {e}"))?;
    let mut apps = state
        .apps
        .lock()
        .map_err(|e| format!("Failed to lock apps: {e}"))?;

    let target_cfg = match app.wing {
        Wing::Left => &mut cfg.left_pinned,
        Wing::Right => &mut cfg.right_pinned,
    };
    if !target_cfg.iter().any(|p| p.id == app.id) {
        target_cfg.push(app.clone());
    }

    let target_apps = match app.wing {
        Wing::Left => &mut apps.left_pinned,
        Wing::Right => &mut apps.right_pinned,
    };
    if !target_apps.iter().any(|i| i.id == app.id) {
        target_apps.push(AppItem {
            id: app.id.clone(),
            name: app.name,
            exe_path: app.exe_path,
            args: app.args,
            icon_data_url: app.icon_data_url,
            wing: app.wing,
            pinned: true,
            running: false,
            focused: false,
            hwnd: None,
        });
    }
    apps.unpinned_running.retain(|u| u.id != app.id);

    let snapshot = apps.clone();
    let _ = app_handle.emit(events::APPS_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn unpin_app(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    app_id: String,
) -> Result<AppsState, String> {
    let mut cfg = state
        .config
        .lock()
        .map_err(|e| format!("Failed to lock config: {e}"))?;
    let mut apps = state
        .apps
        .lock()
        .map_err(|e| format!("Failed to lock apps: {e}"))?;

    cfg.left_pinned.retain(|p| p.id != app_id);
    cfg.right_pinned.retain(|p| p.id != app_id);
    apps.left_pinned.retain(|i| i.id != app_id);
    apps.right_pinned.retain(|i| i.id != app_id);

    let snapshot = apps.clone();
    let _ = app_handle.emit(events::APPS_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn close_app_window(hwnd: u64) -> Result<(), String> {
    let _ = hwnd;
    Ok(())
}

#[tauri::command]
fn open_start_menu() -> Result<(), String> {
    Ok(())
}

// ============================================================================
// System & Theme Commands
// ============================================================================

#[tauri::command]
fn get_system_status(state: State<'_, AppState>) -> Result<SystemStatus, String> {
    state
        .system
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock system status: {e}"))
}

#[tauri::command]
fn get_theme_state(state: State<'_, AppState>) -> Result<ThemeState, String> {
    state
        .theme
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock theme state: {e}"))
}

#[tauri::command]
fn set_volume(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    percent: u8,
) -> Result<SystemStatus, String> {
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    let clamped = percent.min(100);
    sys.volume_percent = clamped;
    sys.volume_muted = clamped == 0;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_mute(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.volume_muted = !sys.volume_muted;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_mic_mute(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.mic_muted = !sys.mic_muted;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_bluetooth(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.bluetooth_enabled = !sys.bluetooth_enabled;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn open_wifi_settings() -> Result<(), String> {
    Ok(())
}

#[tauri::command]
fn open_notification_center() -> Result<(), String> {
    Ok(())
}

#[tauri::command]
fn open_system_tray() -> Result<(), String> {
    Ok(())
}

// ============================================================================
// Media Commands
// ============================================================================

#[tauri::command]
fn get_media_state(state: State<'_, AppState>) -> Result<MediaState, String> {
    state
        .media
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock media state: {e}"))
}

#[tauri::command]
fn media_play_pause(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<MediaState, String> {
    let mut media = state
        .media
        .lock()
        .map_err(|e| format!("Failed to lock media state: {e}"))?;
    if media.has_session {
        media.playing = !media.playing;
    }
    let snapshot = media.clone();
    let _ = app_handle.emit(events::MEDIA_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn media_next(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<MediaState, String> {
    let media = state
        .media
        .lock()
        .map_err(|e| format!("Failed to lock media state: {e}"))?;
    let snapshot = media.clone();
    let _ = app_handle.emit(events::MEDIA_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn media_previous(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<MediaState, String> {
    let media = state
        .media
        .lock()
        .map_err(|e| format!("Failed to lock media state: {e}"))?;
    let snapshot = media.clone();
    let _ = app_handle.emit(events::MEDIA_UPDATED, &snapshot);
    Ok(snapshot)
}

// ============================================================================
// Coding Agent Commands
// ============================================================================

#[tauri::command]
fn get_coding_agents(state: State<'_, AppState>) -> Result<Vec<CodingAgent>, String> {
    state
        .agents
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock coding agents: {e}"))
}

#[tauri::command]
fn focus_agent_window(agent_id: String, hwnd: Option<u64>) -> Result<(), String> {
    let _ = (agent_id, hwnd);
    Ok(())
}

#[tauri::command]
fn simulate_agent_state(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    status: AgentStatus,
    task_summary: Option<String>,
) -> Result<Vec<CodingAgent>, String> {
    let mut agents = state
        .agents
        .lock()
        .map_err(|e| format!("Failed to lock coding agents: {e}"))?;

    let ts = now_ms();
    let mut matched: Option<CodingAgent> = None;

    for agent in agents.iter_mut() {
        if agent.id == agent_id {
            agent.status = status;
            if let Some(ref summary) = task_summary {
                agent.task_summary = summary.clone();
            }
            if status == AgentStatus::Working && agent.started_at_ms.is_none() {
                agent.started_at_ms = Some(ts);
            }
            agent.updated_at_ms = ts;
            matched = Some(agent.clone());
            break;
        }
    }

    if matched.is_none() {
        let created = CodingAgent {
            id: agent_id.clone(),
            name: agent_id,
            status,
            task_summary: task_summary.unwrap_or_else(|| "Simulated agent task".to_string()),
            started_at_ms: if status == AgentStatus::Working {
                Some(ts)
            } else {
                None
            },
            updated_at_ms: ts,
            window_title: None,
            hwnd: None,
        };
        matched = Some(created.clone());
        agents.push(created);
    }

    let snapshot = agents.clone();
    let _ = app_handle.emit(events::AGENTS_UPDATED, &snapshot);

    if let Some(agent) = matched {
        if matches!(status, AgentStatus::Done | AgentStatus::NeedsInput) {
            let severity = match status {
                AgentStatus::Done => AlertSeverity::Done,
                AgentStatus::NeedsInput => AlertSeverity::NeedsInput,
                _ => AlertSeverity::Info,
            };
            let message = match status {
                AgentStatus::Done => format!("{} finished: {}", agent.name, agent.task_summary),
                AgentStatus::NeedsInput => format!("{} needs your input", agent.name),
                _ => agent.task_summary.clone(),
            };
            let alert = AgentAlertPayload {
                agent_id: agent.id,
                agent_name: agent.name,
                status,
                message,
                severity,
                timestamp_ms: ts,
            };
            let _ = app_handle.emit(events::AGENT_ALERT, &alert);
        }
    }

    Ok(snapshot)
}

// ============================================================================
// Config & Notch Bounds Commands
// ============================================================================

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    state
        .config
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock config: {e}"))
}

#[tauri::command]
fn update_config(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    {
        let mut cfg = state
            .config
            .lock()
            .map_err(|e| format!("Failed to lock config: {e}"))?;
        *cfg = config.clone();
    }
    {
        let mut theme = state
            .theme
            .lock()
            .map_err(|e| format!("Failed to lock theme: {e}"))?;
        theme.glass_mode = config.glass_mode;
        let _ = app_handle.emit(events::THEME_UPDATED, theme.clone());
    }
    Ok(config)
}

#[tauri::command]
fn set_notch_expanded_bounds(
    state: State<'_, AppState>,
    bounds: NotchBoundsPayload,
) -> Result<(), String> {
    let mut slot = state
        .notch_bounds
        .lock()
        .map_err(|e| format!("Failed to lock notch bounds: {e}"))?;
    *slot = Some(bounds);
    Ok(())
}

// ============================================================================
// Application Entrypoint
// ============================================================================

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            // Apps & Launcher
            get_apps_state,
            launch_or_focus_app,
            pin_app,
            unpin_app,
            close_app_window,
            open_start_menu,
            // System & Theme
            get_system_status,
            get_theme_state,
            set_volume,
            toggle_mute,
            toggle_mic_mute,
            toggle_bluetooth,
            open_wifi_settings,
            open_notification_center,
            open_system_tray,
            // Media
            get_media_state,
            media_play_pause,
            media_next,
            media_previous,
            // Coding Agents
            get_coding_agents,
            focus_agent_window,
            simulate_agent_state,
            // Config & Notch Bounds
            get_config,
            update_config,
            set_notch_expanded_bounds,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Liquid Glass Notch Taskbar");
}
