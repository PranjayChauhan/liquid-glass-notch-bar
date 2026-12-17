//! Persistent configuration service (`%APPDATA%\LiquidGlassNotchBar\config.json`)
//! with smart auto-detection of installed Windows apps for initial pinned wings.

use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{AppConfig, GlassMode, PinnedAppConfig, Wing};

/// Return the default configuration file path: `%APPDATA%\LiquidGlassNotchBar\config.json`.
pub fn default_config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            return PathBuf::from(appdata)
                .join("LiquidGlassNotchBar")
                .join("config.json");
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile)
                .join(".liquid-notch")
                .join("config.json");
        }
    }
    PathBuf::from("liquid-glass-notch-config.json")
}

/// Load `AppConfig` from `%APPDATA%\LiquidGlassNotchBar\config.json`, creating smart defaults
/// on first run if the file does not exist yet.
pub fn load_or_init_config() -> AppConfig {
    let path = default_config_path();
    load_or_init_config_at(&path)
}

/// Persist `AppConfig` to `%APPDATA%\LiquidGlassNotchBar\config.json`.
pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = default_config_path();
    save_config_to_path(&path, cfg)
}

/// Load `AppConfig` from a specific path, creating smart defaults if absent or unreadable.
pub fn load_or_init_config_at(path: &Path) -> AppConfig {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<AppConfig>(&raw) {
            return parsed;
        }
    }
    let defaults = build_smart_default_config();
    let _ = save_config_to_path(path, &defaults);
    defaults
}

/// Persist `AppConfig` to a specific path atomically (writes `.tmp` then replaces).
pub fn save_config_to_path(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config directory {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize AppConfig: {e}"))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, &json)
        .map_err(|e| format!("Failed to write temp config {}: {e}", tmp_path.display()))?;

    if fs::rename(&tmp_path, path).is_err() {
        // Fallback for Windows overwrite semantics if target exists.
        fs::write(path, &json)
            .map_err(|e| format!("Failed to write config {}: {e}", path.display()))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

/// Probe the local Windows system for actually installed apps to construct clean default wings.
pub fn build_smart_default_config() -> AppConfig {
    let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let app_data = std::env::var("APPDATA").unwrap_or_default();

    let mut left_pinned = Vec::new();
    let mut right_pinned = Vec::new();

    // Left 1: File Explorer
    left_pinned.push(PinnedAppConfig {
        id: "explorer".to_string(),
        name: "File Explorer".to_string(),
        exe_path: "C:\\Windows\\explorer.exe".to_string(),
        args: None,
        wing: Wing::Left,
        icon_data_url: None,
    });

    // Left 2: Primary browser (Chrome -> Edge -> Brave -> Firefox)
    let browser_candidates = [
        (
            "chrome",
            "Chrome",
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".to_string(),
        ),
        (
            "chrome",
            "Chrome",
            "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe".to_string(),
        ),
        (
            "chrome",
            "Chrome",
            format!("{local_app_data}\\Google\\Chrome\\Application\\chrome.exe"),
        ),
        (
            "edge",
            "Edge",
            "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe".to_string(),
        ),
        (
            "edge",
            "Edge",
            "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe".to_string(),
        ),
        (
            "brave",
            "Brave",
            "C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe".to_string(),
        ),
        (
            "firefox",
            "Firefox",
            "C:\\Program Files\\Mozilla Firefox\\firefox.exe".to_string(),
        ),
    ];
    if let Some((id, name, path)) = find_first_existing(&browser_candidates) {
        left_pinned.push(PinnedAppConfig {
            id: id.to_string(),
            name: name.to_string(),
            exe_path: path,
            args: None,
            wing: Wing::Left,
            icon_data_url: None,
        });
    }

    // Left 3: Windows Terminal or PowerShell
    let terminal_candidates = [
        (
            "terminal",
            "Terminal",
            format!("{local_app_data}\\Microsoft\\WindowsApps\\wt.exe"),
        ),
        (
            "powershell",
            "PowerShell",
            "C:\\Program Files\\PowerShell\\7\\pwsh.exe".to_string(),
        ),
        (
            "powershell",
            "PowerShell",
            "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe".to_string(),
        ),
    ];
    if let Some((id, name, path)) = find_first_existing(&terminal_candidates) {
        left_pinned.push(PinnedAppConfig {
            id: id.to_string(),
            name: name.to_string(),
            exe_path: path,
            args: None,
            wing: Wing::Left,
            icon_data_url: None,
        });
    } else {
        left_pinned.push(PinnedAppConfig {
            id: "terminal".to_string(),
            name: "Terminal".to_string(),
            exe_path: "wt.exe".to_string(),
            args: None,
            wing: Wing::Left,
            icon_data_url: None,
        });
    }

    // Right 1: Code Editor (Antigravity / VS Code / Cursor)
    let editor_candidates = [
        (
            "antigravity",
            "Antigravity",
            format!("{local_app_data}\\Programs\\Antigravity\\Antigravity.exe"),
        ),
        (
            "vscode",
            "VS Code",
            format!("{local_app_data}\\Programs\\Microsoft VS Code\\Code.exe"),
        ),
        (
            "vscode",
            "VS Code",
            "C:\\Program Files\\Microsoft VS Code\\Code.exe".to_string(),
        ),
        (
            "cursor",
            "Cursor",
            format!("{local_app_data}\\Programs\\cursor\\Cursor.exe"),
        ),
    ];
    if let Some((id, name, path)) = find_first_existing(&editor_candidates) {
        right_pinned.push(PinnedAppConfig {
            id: id.to_string(),
            name: name.to_string(),
            exe_path: path,
            args: None,
            wing: Wing::Right,
            icon_data_url: None,
        });
    }

    // Right 2: Spotify or Windows Settings / Notepad
    let media_candidates = [
        ("spotify", "Spotify", format!("{app_data}\\Spotify\\Spotify.exe")),
        (
            "spotify",
            "Spotify",
            format!("{local_app_data}\\Microsoft\\WindowsApps\\Spotify.exe"),
        ),
        (
            "notepad",
            "Notepad",
            "C:\\Windows\\System32\\notepad.exe".to_string(),
        ),
    ];
    if let Some((id, name, path)) = find_first_existing(&media_candidates) {
        right_pinned.push(PinnedAppConfig {
            id: id.to_string(),
            name: name.to_string(),
            exe_path: path,
            args: None,
            wing: Wing::Right,
            icon_data_url: None,
        });
    } else {
        right_pinned.push(PinnedAppConfig {
            id: "settings".to_string(),
            name: "Settings".to_string(),
            exe_path: "ms-settings:".to_string(),
            args: None,
            wing: Wing::Right,
            icon_data_url: None,
        });
    }

    AppConfig {
        glass_mode: GlassMode::LightLocked,
        hide_native_taskbar: true,
        show_start_button: true,
        finish_glow_enabled: true,
        left_pinned,
        right_pinned,
    }
}

fn find_first_existing<'a>(
    candidates: &'a [(&'a str, &'a str, String)],
) -> Option<(&'a str, &'a str, String)> {
    for (id, name, path) in candidates {
        if !path.is_empty() && Path::new(path).exists() {
            return Some((*id, *name, path.clone()));
        }
    }
    None
}
