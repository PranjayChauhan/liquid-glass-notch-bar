pub mod models;
pub mod services;
pub mod win32;

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

use crate::models::{
    events, AgentStatus, AppConfig, AppsState, CodingAgent, FullscreenChangedPayload, MediaState,
    NotchBoundsPayload, PinnedAppConfig, SystemStatus, ThemeState, Wing,
};
use crate::services::agents::{
    apply_agent_update, default_agents, focus_agent, now_ms, spawn_agent_http_server,
    spawn_agents_file_watcher, sync_agent_windows, AgentStatusInput,
};
use crate::services::apps::{enumerate_taskbar_windows, launch_or_focus, reconcile_apps_state};
use crate::services::config::{discover_windows_taskbar_pins, load_or_init_config, save_config};
use crate::services::media::{execute_media_action, read_media_state, MediaAction};
use crate::services::system::{
    open_notification_center as sys_open_notification_center,
    open_system_tray as sys_open_system_tray, open_wifi_settings as sys_open_wifi_settings,
    read_system_status, read_theme_state, set_master_volume, toggle_bluetooth_radio,
    toggle_master_mute, toggle_mic_mute as sys_toggle_mic_mute,
};
use crate::win32::appbar::{
    apply_notch_window_bounds, detect_fullscreen_active, register_top_appbar,
    set_window_fullscreen_hidden, sync_cursor_clickthrough, unregister_top_appbar,
    FULLSCREEN_AUTOHIDE_ENABLED, TOP_BAR_LOGICAL_HEIGHT,
};
use crate::win32::taskbar_hide::{
    install_panic_restore_hook, restore_native_taskbar_unconditional, set_native_taskbar_visible,
    toggle_native_taskbar, TaskbarGuard,
};
use crate::win32::vibrancy::{apply_window_acrylic_tint, configure_top_bar_window};

/// Shared managed application state for IPC commands and background services.
pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub apps: Mutex<AppsState>,
    pub system: Mutex<SystemStatus>,
    pub theme: Mutex<ThemeState>,
    pub media: Mutex<MediaState>,
    pub agents: Mutex<Vec<CodingAgent>>,
    pub notch_bounds: Mutex<Option<NotchBoundsPayload>>,
    pub main_hwnd: AtomicIsize,
}

impl AppState {
    fn initialize() -> Self {
        let config = load_or_init_config();
        let initial_windows = enumerate_taskbar_windows(None);
        let apps = reconcile_apps_state(&config, &initial_windows);
        let theme = read_theme_state(config.glass_mode);
        let system = read_system_status(false);
        let media = read_media_state();
        let mut agents = default_agents();
        let _ = sync_agent_windows(&mut agents, &initial_windows);

        Self {
            config: Mutex::new(config),
            apps: Mutex::new(apps),
            system: Mutex::new(system),
            theme: Mutex::new(theme),
            media: Mutex::new(media),
            agents: Mutex::new(agents),
            notch_bounds: Mutex::new(None),
            main_hwnd: AtomicIsize::new(0),
        }
    }

    fn our_hwnd_u64(&self) -> Option<u64> {
        let raw = self.main_hwnd.load(Ordering::SeqCst);
        if raw != 0 {
            Some(raw as usize as u64)
        } else {
            None
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::initialize()
    }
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
    state: State<'_, AppState>,
    app_id: String,
    exe_path: Option<String>,
    args: Option<Vec<String>>,
    hwnd: Option<u64>,
) -> Result<(), String> {
    let snapshot = state
        .apps
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock apps state: {e}"))?;

    launch_or_focus(
        &app_id,
        exe_path.as_deref(),
        args.as_deref(),
        hwnd,
        &snapshot,
    )
}

#[tauri::command]
fn pin_app(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    app: PinnedAppConfig,
) -> Result<AppsState, String> {
    let updated_cfg = {
        let mut cfg = state
            .config
            .lock()
            .map_err(|e| format!("Failed to lock config: {e}"))?;

        // Prevent duplicate pinning across wings.
        cfg.left_pinned.retain(|p| p.id != app.id);
        cfg.right_pinned.retain(|p| p.id != app.id);

        match app.wing {
            Wing::Left => cfg.left_pinned.push(app),
            Wing::Right => cfg.right_pinned.push(app),
        }

        let cloned = cfg.clone();
        let _ = save_config(&cloned);
        cloned
    };

    let windows = enumerate_taskbar_windows(state.our_hwnd_u64());
    let next_apps = reconcile_apps_state(&updated_cfg, &windows);
    {
        let mut apps = state
            .apps
            .lock()
            .map_err(|e| format!("Failed to lock apps: {e}"))?;
        *apps = next_apps.clone();
    }

    let _ = app_handle.emit(events::APPS_UPDATED, &next_apps);
    Ok(next_apps)
}

#[tauri::command]
fn unpin_app(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    app_id: String,
) -> Result<AppsState, String> {
    let updated_cfg = {
        let mut cfg = state
            .config
            .lock()
            .map_err(|e| format!("Failed to lock config: {e}"))?;
        cfg.left_pinned.retain(|p| p.id != app_id);
        cfg.right_pinned.retain(|p| p.id != app_id);
        let cloned = cfg.clone();
        let _ = save_config(&cloned);
        cloned
    };

    let windows = enumerate_taskbar_windows(state.our_hwnd_u64());
    let next_apps = reconcile_apps_state(&updated_cfg, &windows);
    {
        let mut apps = state
            .apps
            .lock()
            .map_err(|e| format!("Failed to lock apps: {e}"))?;
        *apps = next_apps.clone();
    }

    let _ = app_handle.emit(events::APPS_UPDATED, &next_apps);
    Ok(next_apps)
}

#[tauri::command]
fn sync_windows_taskbar_pins(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppsState, String> {
    let (left_pinned, right_pinned) = discover_windows_taskbar_pins();
    let updated_cfg = {
        let mut cfg = state
            .config
            .lock()
            .map_err(|e| format!("Failed to lock config: {e}"))?;
        cfg.left_pinned = left_pinned;
        cfg.right_pinned = right_pinned;
        let cloned = cfg.clone();
        let _ = save_config(&cloned);
        cloned
    };

    let windows = enumerate_taskbar_windows(state.our_hwnd_u64());
    let next_apps = reconcile_apps_state(&updated_cfg, &windows);
    if let Ok(mut apps) = state.apps.lock() {
        *apps = next_apps.clone();
    }
    let _ = app_handle.emit(events::APPS_UPDATED, &next_apps);
    Ok(next_apps)
}

#[tauri::command]
fn close_app_window(hwnd: u64) -> Result<(), String> {
    crate::win32::close_window_hwnd(hwnd)
}

#[tauri::command]
fn open_start_menu() -> Result<(), String> {
    crate::win32::trigger_start_menu()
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
    let (clamped, muted) = set_master_volume(percent)?;
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.volume_percent = clamped;
    sys.volume_muted = muted;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_mute(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let muted = toggle_master_mute()?;
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.volume_muted = muted;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_mic_mute(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let mic_muted = sys_toggle_mic_mute()?;
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.mic_muted = mic_muted;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_bluetooth(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemStatus, String> {
    let enabled = toggle_bluetooth_radio()?;
    let mut sys = state
        .system
        .lock()
        .map_err(|e| format!("Failed to lock system status: {e}"))?;
    sys.bluetooth_enabled = enabled;
    let snapshot = sys.clone();
    let _ = app_handle.emit(events::SYSTEM_UPDATED, &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn open_wifi_settings() -> Result<(), String> {
    sys_open_wifi_settings()
}

#[tauri::command]
fn open_notification_center() -> Result<(), String> {
    sys_open_notification_center()
}

#[tauri::command]
fn open_system_tray() -> Result<(), String> {
    sys_open_system_tray()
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
    let next = execute_media_action(MediaAction::PlayPause).unwrap_or_else(|_| {
        state
            .media
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    });
    if let Ok(mut slot) = state.media.lock() {
        *slot = next.clone();
    }
    let _ = app_handle.emit(events::MEDIA_UPDATED, &next);
    Ok(next)
}

#[tauri::command]
fn media_next(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<MediaState, String> {
    let next = execute_media_action(MediaAction::Next).unwrap_or_else(|_| {
        state
            .media
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    });
    if let Ok(mut slot) = state.media.lock() {
        *slot = next.clone();
    }
    let _ = app_handle.emit(events::MEDIA_UPDATED, &next);
    Ok(next)
}

#[tauri::command]
fn media_previous(
    app_handle: AppHandle,
    state: State<'_, AppState>,
) -> Result<MediaState, String> {
    let next = execute_media_action(MediaAction::Previous).unwrap_or_else(|_| {
        state
            .media
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    });
    if let Ok(mut slot) = state.media.lock() {
        *slot = next.clone();
    }
    let _ = app_handle.emit(events::MEDIA_UPDATED, &next);
    Ok(next)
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
fn focus_agent_window(
    state: State<'_, AppState>,
    agent_id: String,
    hwnd: Option<u64>,
) -> Result<(), String> {
    let agents_snapshot = state
        .agents
        .lock()
        .map(|g| g.clone())
        .map_err(|e| format!("Failed to lock coding agents: {e}"))?;
    let windows = enumerate_taskbar_windows(state.our_hwnd_u64());
    focus_agent(&agent_id, hwnd, &agents_snapshot, &windows)
}

#[tauri::command]
fn simulate_agent_state(
    app_handle: AppHandle,
    state: State<'_, AppState>,
    agent_id: String,
    status: AgentStatus,
    task_summary: Option<String>,
) -> Result<Vec<CodingAgent>, String> {
    let status_str = match status {
        AgentStatus::Working => "working",
        AgentStatus::NeedsInput => "needs_input",
        AgentStatus::Done => "done",
        AgentStatus::Idle => "idle",
    };

    let ts = now_ms();
    let input = AgentStatusInput {
        id: agent_id,
        name: None,
        status: status_str.to_string(),
        task_summary,
        window_title: None,
        hwnd: None,
    };

    let (snapshot, alert) = {
        let mut agents = state
            .agents
            .lock()
            .map_err(|e| format!("Failed to lock coding agents: {e}"))?;
        let alert = apply_agent_update(&mut agents, input, ts, true)?;
        (agents.clone(), alert)
    };

    let _ = app_handle.emit(events::AGENTS_UPDATED, &snapshot);
    if let Some(payload) = alert {
        let _ = app_handle.emit(events::AGENT_ALERT, &payload);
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
    let prev_hide = {
        let mut cfg = state
            .config
            .lock()
            .map_err(|e| format!("Failed to lock config: {e}"))?;
        let prev = cfg.hide_native_taskbar;
        *cfg = config.clone();
        prev
    };

    let _ = save_config(&config);

    if prev_hide != config.hide_native_taskbar {
        let _ = set_native_taskbar_visible(!config.hide_native_taskbar);
    }

    {
        let next_theme = read_theme_state(config.glass_mode);
        let hwnd = state.main_hwnd.load(Ordering::SeqCst);
        let is_dark_glass = config.glass_mode == crate::models::GlassMode::AutoWindows && next_theme.is_dark;
        let _ = apply_window_acrylic_tint(hwnd, is_dark_glass);
        let mut theme = state
            .theme
            .lock()
            .map_err(|e| format!("Failed to lock theme: {e}"))?;
        *theme = next_theme.clone();
        let _ = app_handle.emit(events::THEME_UPDATED, next_theme);
    }

    // Reconcile pinned apps in case pins were changed via config update.
    let windows = enumerate_taskbar_windows(state.our_hwnd_u64());
    let next_apps = reconcile_apps_state(&config, &windows);
    if let Ok(mut apps) = state.apps.lock() {
        if *apps != next_apps {
            *apps = next_apps.clone();
            let _ = app_handle.emit(events::APPS_UPDATED, &next_apps);
        }
    }

    Ok(config)
}

#[tauri::command]
fn set_notch_expanded_bounds(
    state: State<'_, AppState>,
    bounds: NotchBoundsPayload,
) -> Result<(), String> {
    let hwnd = state.main_hwnd.load(Ordering::SeqCst);
    {
        let mut slot = state
            .notch_bounds
            .lock()
            .map_err(|e| format!("Failed to lock notch bounds: {e}"))?;
        *slot = Some(bounds.clone());
    }
    apply_notch_window_bounds(hwnd, &bounds)
}

// ============================================================================
// Background Services & Tray Menu
// ============================================================================

fn setup_tray_icon(app: &tauri::App) -> tauri::Result<()> {
    let toggle_item =
        MenuItem::with_id(app, "toggle-taskbar", "Toggle Native Taskbar", true, None::<&str>)?;
    let reset_pos_item =
        MenuItem::with_id(app, "reset-position", "Reset Window Position", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(
        app,
        "restore-and-quit",
        "Restore Native Taskbar & Quit",
        true,
        None::<&str>,
    )?;

    let menu = Menu::with_items(app, &[&toggle_item, &reset_pos_item, &sep, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Liquid Glass Notch Taskbar")
        .on_menu_event(|app_handle, event| match event.id().as_ref() {
            "toggle-taskbar" => {
                let _ = toggle_native_taskbar();
            }
            "reset-position" => {
                let state = app_handle.state::<AppState>();
                let hwnd = state.main_hwnd.load(Ordering::SeqCst);
                let _ = register_top_appbar(hwnd, TOP_BAR_LOGICAL_HEIGHT);
                set_window_fullscreen_hidden(hwnd, false);
            }
            "restore-and-quit" => {
                unregister_top_appbar();
                restore_native_taskbar_unconditional();
                app_handle.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let _tray = builder.build(app)?;
    Ok(())
}

fn spawn_background_services(app_handle: AppHandle) {
    // 1. Live Coding Agents HTTP server (127.0.0.1:47821) & ~/.liquid-notch/agents.json watcher
    spawn_agent_http_server(app_handle.clone());
    spawn_agents_file_watcher(app_handle.clone());

    // 2. Window enumeration & agent window matching (~800ms)
    {
        let handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let state = handle.state::<AppState>();
                let our_hwnd = state.our_hwnd_u64();
                let cfg_snapshot = state.config.lock().map(|g| g.clone()).ok();

                if let Some(cfg) = cfg_snapshot {
                    let result = tokio::task::spawn_blocking(move || {
                        let windows = enumerate_taskbar_windows(our_hwnd);
                        let apps = reconcile_apps_state(&cfg, &windows);
                        (windows, apps)
                    })
                    .await;

                    if let Ok((windows, next_apps)) = result {
                        let apps_changed = state
                            .apps
                            .lock()
                            .map(|mut cur| {
                                if *cur != next_apps {
                                    *cur = next_apps.clone();
                                    true
                                } else {
                                    false
                                }
                            })
                            .unwrap_or(false);
                        if apps_changed {
                            let _ = handle.emit(events::APPS_UPDATED, &next_apps);
                        }

                        let agent_sync = state
                            .agents
                            .lock()
                            .ok()
                            .map(|mut list| {
                                let (changed, alerts) = sync_agent_windows(&mut list, &windows);
                                (changed.then(|| list.clone()), alerts)
                            });
                        if let Some((maybe_snapshot, alerts)) = agent_sync {
                            if let Some(snapshot) = maybe_snapshot {
                                let _ = handle.emit(events::AGENTS_UPDATED, &snapshot);
                            }
                            for alert in alerts {
                                let _ = handle.emit(events::AGENT_ALERT, &alert);
                            }
                        }
                    }
                }

                tokio::time::sleep(Duration::from_millis(1500)).await;
            }
        });
    }

    // 3. Fullscreen detector loop (skipped when FULLSCREEN_AUTOHIDE_ENABLED is false)
    if FULLSCREEN_AUTOHIDE_ENABLED {
        let handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            let mut prev_fullscreen = false;
            loop {
                let state = handle.state::<AppState>();
                let raw_hwnd = state.main_hwnd.load(Ordering::SeqCst);
                let our_hwnd = if raw_hwnd != 0 { Some(raw_hwnd) } else { None };

                let is_fs = tokio::task::spawn_blocking(move || detect_fullscreen_active(our_hwnd))
                    .await
                    .unwrap_or(false);

                if is_fs != prev_fullscreen {
                    prev_fullscreen = is_fs;
                    let _ = handle.emit(
                        events::FULLSCREEN_CHANGED,
                        FullscreenChangedPayload {
                            fullscreen_active: is_fs,
                        },
                    );
                    if let Ok(mut sys) = state.system.lock() {
                        sys.fullscreen_active = is_fs;
                        let _ = handle.emit(events::SYSTEM_UPDATED, sys.clone());
                    }

                    if is_fs {
                        tokio::time::sleep(Duration::from_millis(160)).await;
                        set_window_fullscreen_hidden(raw_hwnd, true);
                    } else {
                        set_window_fullscreen_hidden(raw_hwnd, false);
                    }
                }

                tokio::time::sleep(Duration::from_millis(600)).await;
            }
        });
    }

    // 3b. Lightweight click-through cursor monitor (only active while expanded card is open)
    {
        let handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let state = handle.state::<AppState>();
                let raw_hwnd = state.main_hwnd.load(Ordering::SeqCst);
                let is_expanded = sync_cursor_clickthrough(raw_hwnd);
                let delay = if is_expanded {
                    Duration::from_millis(45)
                } else {
                    Duration::from_millis(180)
                };
                tokio::time::sleep(delay).await;
            }
        });
    }

    // 4. System telemetry & Windows Theme / Accent watcher (~3000ms, never spams SPI_SETWORKAREA)
    {
        let handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let state = handle.state::<AppState>();
                let glass_mode = state
                    .config
                    .lock()
                    .map(|g| g.glass_mode)
                    .unwrap_or(crate::models::GlassMode::AutoWindows);
                let fs_active = state
                    .system
                    .lock()
                    .map(|g| g.fullscreen_active)
                    .unwrap_or(false);

                let polled = tokio::task::spawn_blocking(move || {
                    let theme = read_theme_state(glass_mode);
                    let sys = read_system_status(fs_active);
                    (theme, sys)
                })
                .await;

                if let Ok((next_theme, next_sys)) = polled {
                    let theme_changed = state
                        .theme
                        .lock()
                        .map(|mut cur| {
                            if *cur != next_theme {
                                *cur = next_theme.clone();
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if theme_changed {
                        let _ = handle.emit(events::THEME_UPDATED, &next_theme);
                    }

                    let sys_changed = state
                        .system
                        .lock()
                        .map(|mut cur| {
                            if *cur != next_sys {
                                *cur = next_sys.clone();
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if sys_changed {
                        let _ = handle.emit(events::SYSTEM_UPDATED, &next_sys);
                    }
                }

                tokio::time::sleep(Duration::from_millis(3000)).await;
            }
        });
    }

    // 5. Media SMTC watcher (~1500ms)
    {
        let handle = app_handle.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let next_media = tokio::task::spawn_blocking(read_media_state)
                    .await
                    .unwrap_or_default();
                let state = handle.state::<AppState>();
                let changed = state
                    .media
                    .lock()
                    .map(|mut cur| {
                        if *cur != next_media {
                            *cur = next_media.clone();
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
                if changed {
                    let _ = handle.emit(events::MEDIA_UPDATED, &next_media);
                }

                tokio::time::sleep(Duration::from_millis(1500)).await;
            }
        });
    }
}

// ============================================================================
// Application Entrypoint
// ============================================================================

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !crate::win32::acquire_single_instance_mutex() {
        return;
    }

    // Always install panic restore hook BEFORE touching native taskbar visibility.
    install_panic_restore_hook();
    let _taskbar_guard = TaskbarGuard;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(AppState::initialize())
        .setup(|app| {
            let _ = setup_tray_icon(app);

            if let Some(window) = app.get_webview_window("main") {
                #[cfg(windows)]
                let raw_hwnd: isize = window
                    .hwnd()
                    .map(|h| h.0 as isize)
                    .unwrap_or(0);
                #[cfg(not(windows))]
                let raw_hwnd: isize = 0;

                let state = app.state::<AppState>();
                state.main_hwnd.store(raw_hwnd, Ordering::SeqCst);

                let _ = configure_top_bar_window(raw_hwnd);
                let is_dark_glass = {
                    let gm = state
                        .config
                        .lock()
                        .map(|c| c.glass_mode)
                        .unwrap_or(crate::models::GlassMode::AutoWindows);
                    let th = state.theme.lock().map(|t| t.is_dark).unwrap_or(false);
                    gm == crate::models::GlassMode::AutoWindows && th
                };
                let _ = apply_window_acrylic_tint(raw_hwnd, is_dark_glass);
                let _ = register_top_appbar(raw_hwnd, TOP_BAR_LOGICAL_HEIGHT);

                let should_hide = state
                    .config
                    .lock()
                    .map(|c| c.hide_native_taskbar)
                    .unwrap_or(true);
                if should_hide {
                    let _ = set_native_taskbar_visible(false);
                }
            }

            spawn_background_services(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Apps & Launcher
            get_apps_state,
            launch_or_focus_app,
            pin_app,
            unpin_app,
            sync_windows_taskbar_pins,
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
        .build(tauri::generate_context!())
        .expect("error while building Liquid Glass Notch Taskbar");

    app.run(|_app_handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            unregister_top_appbar();
            restore_native_taskbar_unconditional();
        }
    });
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AlertSeverity, GlassMode, HitRect};
    use crate::services::agents::{parse_agent_payload_json, parse_http_request};
    use crate::services::apps::RunningWindow;
    use crate::services::config::{load_or_init_config_at, save_config_to_path};
    use crate::services::media::{
        detect_image_mime, extract_dominant_color_from_rgba, friendly_source_app,
    };
    use crate::services::system::{dwm_dword_to_rgb_hex, signal_quality_to_bars};
    use crate::win32::appbar::{compute_physical_hit_regions, is_rect_covering_monitor};
    use crate::win32::icons::{encode_rgba_to_png, rgba_to_data_url};

    #[test]
    fn config_persistence_round_trip() {
        let unique = format!(
            "liquid-notch-test-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(unique);

        let mut cfg = AppConfig::default();
        cfg.glass_mode = GlassMode::AutoWindows;
        cfg.hide_native_taskbar = false;
        cfg.show_start_button = false;
        cfg.left_pinned.push(PinnedAppConfig {
            id: "custom-app".to_string(),
            name: "Custom App".to_string(),
            exe_path: "C:\\Tools\\custom.exe".to_string(),
            args: Some(vec!["--flag".to_string()]),
            wing: Wing::Left,
            icon_data_url: None,
        });

        save_config_to_path(&path, &cfg).expect("save config should succeed");
        let loaded = load_or_init_config_at(&path);
        assert_eq!(loaded, cfg);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wifi_signal_quality_maps_strictly_to_0_through_3_bars() {
        assert_eq!(signal_quality_to_bars(0), 0);
        assert_eq!(signal_quality_to_bars(1), 1);
        assert_eq!(signal_quality_to_bars(33), 1);
        assert_eq!(signal_quality_to_bars(34), 2);
        assert_eq!(signal_quality_to_bars(66), 2);
        assert_eq!(signal_quality_to_bars(67), 3);
        assert_eq!(signal_quality_to_bars(100), 3);
        assert_eq!(signal_quality_to_bars(140), 3);
    }

    #[test]
    fn dwm_accent_dword_decodes_abgr_to_rgb_hex() {
        // Windows DWM AccentColor 0xFFD47800 => R=0x00, G=0x78, B=0xD4 (#0078D4)
        let (rgb, hex) = dwm_dword_to_rgb_hex(0xFFD4_7800);
        assert_eq!(rgb, [0, 120, 212]);
        assert_eq!(hex, "#0078D4");
    }

    #[test]
    fn dominant_color_prefers_vibrant_pixels_over_gray_background() {
        let mut rgba = Vec::new();
        // 10 neutral gray pixels + 6 vibrant sky-blue pixels (#38BDF8 -> 56, 189, 248)
        for _ in 0..10 {
            rgba.extend_from_slice(&[240, 240, 240, 255]);
        }
        for _ in 0..6 {
            rgba.extend_from_slice(&[56, 189, 248, 255]);
        }
        let hex = extract_dominant_color_from_rgba(&rgba).expect("should extract color");
        assert_eq!(hex, "#38BDF8");
    }

    #[test]
    fn dominant_color_falls_back_on_monochrome_and_handles_empty() {
        assert_eq!(extract_dominant_color_from_rgba(&[]), None);
        let mono = [120u8, 120, 120, 255, 120, 120, 120, 255];
        assert_eq!(
            extract_dominant_color_from_rgba(&mono),
            Some("#787878".to_string())
        );
    }

    #[test]
    fn png_encoder_produces_valid_png_and_data_url() {
        let rgba = [
            255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let png = encode_rgba_to_png(2, 2, &rgba).expect("valid 2x2 PNG");
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");

        let url = rgba_to_data_url(2, 2, &rgba).expect("data url");
        assert!(url.starts_with("data:image/png;base64,"));
        assert_eq!(detect_image_mime(&png), "image/png");
    }

    #[test]
    fn agent_payload_parsing_and_alert_transitions() {
        let json = r#"{
            "id": "opencode",
            "name": "OpenCode",
            "status": "working",
            "taskSummary": "Building Win32 vibrancy layer"
        }"#;
        let updates = parse_agent_payload_json(json).expect("parse single payload");
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].id, "opencode");

        let mut agents = default_agents();

        // Transition idle -> working: no alert
        let alert1 = apply_agent_update(&mut agents, updates[0].clone(), 1_000, false)
            .expect("apply working");
        assert!(alert1.is_none());
        let oc = agents.iter().find(|a| a.id == "opencode").unwrap();
        assert_eq!(oc.status, AgentStatus::Working);
        assert_eq!(oc.started_at_ms, Some(1_000));

        // Transition working -> done: emits Done alert
        let done_input = parse_agent_payload_json(
            r#"{"id":"opencode","status":"done","task_summary":"Tests green"}"#,
        )
        .unwrap()
        .remove(0);
        let alert2 = apply_agent_update(&mut agents, done_input.clone(), 2_500, false)
            .expect("apply done")
            .expect("must emit Done alert on transition");
        assert_eq!(alert2.severity, AlertSeverity::Done);
        assert!(alert2.message.contains("Tests green"));

        // Duplicate done -> done without force_alert: no duplicate alert spam
        let alert3 = apply_agent_update(&mut agents, done_input, 3_000, false).expect("repeat");
        assert!(alert3.is_none());

        // Transition done -> needs_input: emits NeedsInput alert
        let ni_input = parse_agent_payload_json(
            r#"{"id":"opencode","status":"needs-input","taskSummary":"Approve migration"}"#,
        )
        .unwrap()
        .remove(0);
        let alert4 = apply_agent_update(&mut agents, ni_input, 4_000, false)
            .expect("apply needs_input")
            .expect("must emit NeedsInput alert");
        assert_eq!(alert4.severity, AlertSeverity::NeedsInput);
    }

    #[test]
    fn http_request_parser_extracts_method_path_and_body() {
        let req = b"POST /agent-status?src=hook HTTP/1.1\r\nHost: 127.0.0.1:47821\r\nContent-Length: 27\r\n\r\n{\"id\":\"opencode\",\"status\":\"done\"}";
        let (method, path, body) = parse_http_request(req).expect("valid HTTP request");
        assert_eq!(method, "POST");
        assert_eq!(path, "/agent-status");
        assert!(body.contains("\"opencode\""));
    }

    #[test]
    fn hit_rect_region_scaling_and_fullscreen_bounds_logic() {
        let bounds = NotchBoundsPayload {
            expanded: true,
            window_height: 310.0,
            cutout_width: Some(200.0),
            pill_width: Some(176.0),
            hit_rects: vec![
                HitRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1920.0,
                    height: 40.0,
                },
                HitRect {
                    x: 755.0,
                    y: 46.0,
                    width: 410.0,
                    height: 224.0,
                },
            ],
        };

        let (height_px, regions) = compute_physical_hit_regions(&bounds, 2880, 1.5);
        assert_eq!(height_px, 465);
        assert_eq!(regions.len(), 2);
        // Top strip has crisp 0px radius; expanded notch card has rounded corners.
        assert_eq!(regions[0].rounded_radius, 0);
        assert_eq!(regions[0].right, 2880);
        assert!(regions[1].rounded_radius > 0);
        assert_eq!(regions[1].left, 1132);

        // Normal maximized window under our 40px AppBar is NOT fullscreen.
        assert!(!is_rect_covering_monitor(0, 40, 1920, 1080, 0, 0, 1920, 1080));
        // Borderless fullscreen YouTube/game IS fullscreen.
        assert!(is_rect_covering_monitor(0, 0, 1920, 1080, 0, 0, 1920, 1080));
    }

    #[test]
    fn taskband_favorites_parser_decodes_ordered_lnk_and_uwp_aumids() {
        use crate::services::config::{parse_taskband_favorites_tokens, TaskbandToken};
        let sample = "junk\0File Explorer.lnk\0\0Opera GX Browser.lnk\0\0Microsoft.WindowsStore_8wekyb3d8bbwe!App\0\05319275A.WhatsAppDesktop_cv1g1gvanyjgm!App\0\0File Explorer.lnk";
        let utf16_bytes: Vec<u8> = sample
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        let tokens = parse_taskband_favorites_tokens(&utf16_bytes);
        assert_eq!(
            tokens,
            vec![
                TaskbandToken::Lnk("File Explorer.lnk".to_string()),
                TaskbandToken::Lnk("Opera GX Browser.lnk".to_string()),
                TaskbandToken::Aumid("Microsoft.WindowsStore_8wekyb3d8bbwe!App".to_string()),
                TaskbandToken::Aumid("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".to_string()),
            ]
        );
    }

    #[test]
    fn reconcile_apps_matches_pinned_and_surfaces_unpinned() {
        let cfg = AppConfig::default();
        let windows = vec![
            RunningWindow {
                hwnd: 101,
                title: "Windows PowerShell".to_string(),
                exe_path: "C:\\Program Files\\WindowsApps\\WindowsTerminal.exe".to_string(),
                exe_name_lower: "windowsterminal.exe".to_string(),
                is_focused: true,
                class_name: "CASCADIA_HOSTING_WINDOW_CLASS".to_string(),
            },
            RunningWindow {
                hwnd: 202,
                title: "Untitled - Notepad".to_string(),
                exe_path: "C:\\Windows\\System32\\notepad.exe".to_string(),
                exe_name_lower: "notepad.exe".to_string(),
                is_focused: false,
                class_name: "Notepad".to_string(),
            },
        ];

        let state = reconcile_apps_state(&cfg, &windows);
        let term = state
            .left_pinned
            .iter()
            .find(|a| a.id == "terminal")
            .expect("terminal pinned");
        assert!(term.running);
        assert!(term.focused);
        assert_eq!(term.hwnd, Some(101));

        assert_eq!(state.unpinned_running.len(), 1);
        assert_eq!(state.unpinned_running[0].name, "Notepad");
        assert_eq!(state.unpinned_running[0].hwnd, Some(202));
        assert_eq!(friendly_source_app("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), Some("Spotify".to_string()));
    }
}
