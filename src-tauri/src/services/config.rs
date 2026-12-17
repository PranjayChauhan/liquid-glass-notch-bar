//! Persistent configuration service (`%APPDATA%\LiquidGlassNotchBar\config.json`)
//! with automatic discovery and import of the user's real Windows 11 taskbar pinned apps
//! (`Taskband\Favorites` + `User Pinned\TaskBar\*.lnk` + `shell:AppsFolder` UWP apps).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::{AppConfig, GlassMode, PinnedAppConfig, Wing};

/// Current config schema version. Incrementing triggers one-time migration of stale default pins.
pub const CURRENT_CONFIG_VERSION: u32 = 2;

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

/// Load `AppConfig` from `%APPDATA%\LiquidGlassNotchBar\config.json`, creating or upgrading
/// with real Windows 11 taskbar pins on first run or schema upgrade.
pub fn load_or_init_config() -> AppConfig {
    let path = default_config_path();
    load_or_init_config_at(&path)
}

/// Persist `AppConfig` to `%APPDATA%\LiquidGlassNotchBar\config.json`.
pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = default_config_path();
    save_config_to_path(&path, cfg)
}

/// Load `AppConfig` from a specific path, creating or migrating defaults if absent or outdated.
pub fn load_or_init_config_at(path: &Path) -> AppConfig {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(mut parsed) = serde_json::from_str::<AppConfig>(&raw) {
            if parsed.config_version >= CURRENT_CONFIG_VERSION {
                return parsed;
            }
            // Upgrade v1 stale 5-app defaults to full Windows 11 taskbar pin sync + theme sync
            let (left_pinned, right_pinned) = discover_windows_taskbar_pins();
            parsed.config_version = CURRENT_CONFIG_VERSION;
            parsed.glass_mode = GlassMode::AutoWindows;
            parsed.left_pinned = left_pinned;
            parsed.right_pinned = right_pinned;
            let _ = save_config_to_path(path, &parsed);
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
        fs::write(path, &json)
            .map_err(|e| format!("Failed to write config {}: {e}", path.display()))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

/// Ordered token extracted from Windows 11 `Taskband\Favorites` binary registry blob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskbandToken {
    Lnk(String),
    Aumid(String),
}

/// Parse UTF-16LE tokens from `HKCU\...\Explorer\Taskband\Favorites` matching `.lnk` shortcuts
/// and UWP `AUMID` identifiers (`Package_13charHash!Entry`), preserving order and deduplicating.
pub fn parse_taskband_favorites_tokens(bytes: &[u8]) -> Vec<TaskbandToken> {
    let mut u16_units = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        u16_units.push(u16::from_le_bytes([pair[0], pair[1]]));
    }
    let text = String::from_utf16_lossy(&u16_units);

    let mut runs: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii() && (ch.is_ascii_alphanumeric() || " _-().!\\:@".contains(ch)) {
            current.push(ch);
        } else if !current.is_empty() {
            if current.trim().len() >= 5 {
                runs.push(current.trim().to_string());
            }
            current.clear();
        }
    }
    if current.trim().len() >= 5 {
        runs.push(current.trim().to_string());
    }

    let mut out: Vec<TaskbandToken> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for run in runs {
        // Extract `<name>.lnk` tokens (trimming any stray path or binary-length prefix)
        if let Some(idx) = run.to_ascii_lowercase().find(".lnk") {
            let candidate = &run[..idx + 4];
            let base = candidate
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(candidate)
                .trim();
            if base.len() > 4 && !base.eq_ignore_ascii_case("desktop.ini") {
                let key = format!("lnk:{}", base.to_ascii_lowercase());
                if seen.insert(key) {
                    out.push(TaskbandToken::Lnk(base.to_string()));
                }
            }
            continue;
        }

        // Extract UWP AUMIDs containing `_<13chars>!<Entry>`
        if let Some(bang) = run.find('!') {
            let pkg = &run[..bang];
            let entry = &run[bang + 1..];
            if !entry.is_empty()
                && entry.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
            {
                if let Some(us) = pkg.rfind('_') {
                    let hash = &pkg[us + 1..];
                    if hash.len() == 13 && hash.chars().all(|c| c.is_ascii_alphanumeric()) {
                        // Trim any leading spaces or garbage chars before package name
                        let clean_pkg = pkg
                            .split(['\\', '/', ' '])
                            .next_back()
                            .unwrap_or(pkg);
                        if clean_pkg.contains('.') || clean_pkg.len() >= 6 {
                            let aumid = format!("{clean_pkg}!{entry}");
                            let key = format!("aumid:{}", aumid.to_ascii_lowercase());
                            if seen.insert(key) {
                                out.push(TaskbandToken::Aumid(aumid));
                            }
                        }
                    }
                }
            }
        }
    }

    out
}

/// Clean human-friendly display name for taskbar shortcuts.
fn clean_pin_display_name(raw: &str) -> String {
    match raw.trim() {
        "Opera GX Browser" => "Opera GX".to_string(),
        "Visual Studio Code" => "VS Code".to_string(),
        "Telegram Desktop" => "Telegram".to_string(),
        "T3 Code (Beta)" => "T3 Code".to_string(),
        other => other.to_string(),
    }
}

fn slug_id(prefix: &str, text: &str) -> String {
    let cleaned: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}-{trimmed}")
    }
}

/// Discover the user's real Windows 11 taskbar pinned apps in order and split them evenly
/// across the Left and Right wings.
pub fn discover_windows_taskbar_pins() -> (Vec<PinnedAppConfig>, Vec<PinnedAppConfig>) {
    let mut ordered_pins = discover_windows_pins_raw();
    if ordered_pins.is_empty() {
        return build_fallback_wings();
    }

    // Deduplicate by lowercase ID or exe_path while keeping exact order
    let mut seen_ids = HashSet::new();
    ordered_pins.retain(|p| seen_ids.insert(p.id.clone()));

    let mid = ordered_pins.len().div_ceil(2);
    let mut left = Vec::with_capacity(mid);
    let mut right = Vec::with_capacity(ordered_pins.len() - mid);

    for (idx, mut pin) in ordered_pins.into_iter().enumerate() {
        if idx < mid {
            pin.wing = Wing::Left;
            left.push(pin);
        } else {
            pin.wing = Wing::Right;
            right.push(pin);
        }
    }

    (left, right)
}

#[cfg(windows)]
fn read_taskband_favorites_bytes() -> Option<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_VALUE_TYPE,
    };

    let subkey_w = crate::win32::to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband");
    let value_w = crate::win32::to_wide("Favorites");

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }

        let mut size: u32 = 0;
        let mut reg_type = REG_VALUE_TYPE(0);
        let q1 = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut reg_type),
            None,
            Some(&mut size),
        );
        if q1.is_err() || size == 0 {
            let _ = RegCloseKey(hkey);
            return None;
        }

        let mut buf = vec![0u8; size as usize];
        let q2 = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if q2.is_ok() {
            buf.truncate(size as usize);
            Some(buf)
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn discover_windows_pins_raw() -> Vec<PinnedAppConfig> {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    if appdata.trim().is_empty() {
        return Vec::new();
    }
    let pin_dir = PathBuf::from(&appdata)
        .join("Microsoft")
        .join("Internet Explorer")
        .join("Quick Launch")
        .join("User Pinned")
        .join("TaskBar");

    // Map lowercase .lnk filenames -> actual PathBuf on disk
    let mut lnk_map: HashMap<String, PathBuf> = HashMap::new();
    let mut disk_lnks: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(&pin_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false)
            {
                if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                    lnk_map.insert(fname.to_ascii_lowercase(), path.clone());
                    disk_lnks.push(path);
                }
            }
        }
    }
    disk_lnks.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let mut pins: Vec<PinnedAppConfig> = Vec::new();
    let mut consumed_lnks: HashSet<String> = HashSet::new();

    // 1. Walk Taskband\Favorites in exact Windows 11 taskbar order
    if let Some(bytes) = read_taskband_favorites_bytes() {
        let tokens = parse_taskband_favorites_tokens(&bytes);
        for tok in tokens {
            match tok {
                TaskbandToken::Lnk(raw_name) => {
                    // Handle occasional 1-char binary prefix before shortcut filename
                    let lower = raw_name.to_ascii_lowercase();
                    let matched_path = lnk_map.get(&lower).cloned().or_else(|| {
                        if raw_name.len() > 5 {
                            lnk_map.get(&raw_name[1..].to_ascii_lowercase()).cloned()
                        } else {
                            None
                        }
                    });

                    if let Some(path) = matched_path {
                        if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
                            consumed_lnks.insert(fname.to_ascii_lowercase());
                        }
                        if let Some(pin) = build_lnk_pin(&path) {
                            pins.push(pin);
                        }
                    }
                }
                TaskbandToken::Aumid(aumid) => {
                    // Skip Explorer AUMID if File Explorer.lnk is already in User Pinned
                    if aumid.eq_ignore_ascii_case("Microsoft.Windows.Explorer") {
                        continue;
                    }
                    let shell_path = format!("shell:AppsFolder\\{aumid}");
                    let (icon_url, disp_name) =
                        crate::win32::icons::extract_shell_item_icon_and_name(&shell_path);
                    if icon_url.is_some() || disp_name.is_some() {
                        let name = disp_name.unwrap_or_else(|| {
                            aumid
                                .split(['.', '_', '!'])
                                .nth(1)
                                .unwrap_or(&aumid)
                                .to_string()
                        });
                        let id = if aumid.to_ascii_lowercase().contains("windowsterminal") {
                            "terminal".to_string()
                        } else if aumid.to_ascii_lowercase().contains("immersivecontrolpanel") {
                            "settings".to_string()
                        } else {
                            slug_id("uwp", &name)
                        };
                        pins.push(PinnedAppConfig {
                            id,
                            name,
                            exe_path: shell_path,
                            args: None,
                            wing: Wing::Left,
                            icon_data_url: icon_url,
                        });
                    }
                }
            }
        }
    }

    // 2. Append any remaining pinned .lnk shortcuts not already in Taskband order
    for path in disk_lnks {
        if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
            if !consumed_lnks.contains(&fname.to_ascii_lowercase()) {
                if let Some(pin) = build_lnk_pin(&path) {
                    pins.push(pin);
                }
            }
        }
    }

    pins
}

#[cfg(not(windows))]
fn discover_windows_pins_raw() -> Vec<PinnedAppConfig> {
    Vec::new()
}

#[cfg(windows)]
fn build_lnk_pin(path: &Path) -> Option<PinnedAppConfig> {
    let stem = path.file_stem().and_then(|s| s.to_str())?.trim();
    if stem.is_empty() {
        return None;
    }
    let display = clean_pin_display_name(stem);
    let id = if stem.eq_ignore_ascii_case("File Explorer") {
        "explorer".to_string()
    } else if stem.eq_ignore_ascii_case("Antigravity") {
        "antigravity".to_string()
    } else if stem.eq_ignore_ascii_case("Visual Studio Code") {
        "vscode".to_string()
    } else {
        slug_id("pin", &display)
    };
    let full_str = path.to_string_lossy().to_string();
    let (icon_url, _) = crate::win32::icons::extract_shell_item_icon_and_name(&full_str);

    Some(PinnedAppConfig {
        id,
        name: display,
        exe_path: full_str,
        args: None,
        wing: Wing::Left,
        icon_data_url: icon_url,
    })
}

/// Probe the local Windows system for pinned apps (Taskband + User Pinned) or smart fallbacks.
pub fn build_smart_default_config() -> AppConfig {
    let (left_pinned, right_pinned) = discover_windows_taskbar_pins();
    AppConfig {
        config_version: CURRENT_CONFIG_VERSION,
        glass_mode: GlassMode::AutoWindows,
        hide_native_taskbar: true,
        show_start_button: true,
        finish_glow_enabled: true,
        left_pinned,
        right_pinned,
    }
}

fn build_fallback_wings() -> (Vec<PinnedAppConfig>, Vec<PinnedAppConfig>) {
    let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let app_data = std::env::var("APPDATA").unwrap_or_default();

    let mut left_pinned = vec![PinnedAppConfig {
        id: "explorer".to_string(),
        name: "File Explorer".to_string(),
        exe_path: "C:\\Windows\\explorer.exe".to_string(),
        args: None,
        wing: Wing::Left,
        icon_data_url: None,
    }];

    let browser_candidates = [
        (
            "chrome",
            "Chrome",
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe".to_string(),
        ),
        (
            "edge",
            "Edge",
            "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe".to_string(),
        ),
        (
            "brave",
            "Brave",
            "C:\\Program Files\\BraveSoftware\\Brave-Browser\\Application\\brave.exe".to_string(),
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

    left_pinned.push(PinnedAppConfig {
        id: "terminal".to_string(),
        name: "Terminal".to_string(),
        exe_path: "wt.exe".to_string(),
        args: None,
        wing: Wing::Left,
        icon_data_url: None,
    });

    let mut right_pinned = Vec::new();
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

    let media_candidates = [
        ("spotify", "Spotify", format!("{app_data}\\Spotify\\Spotify.exe")),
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
    }

    (left_pinned, right_pinned)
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
