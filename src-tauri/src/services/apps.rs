//! Windows top-level application window enumeration, pinned/unpinned reconciliation,
//! icon enrichment, and launch-or-focus execution.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

use once_cell::sync::Lazy;

use crate::models::{AppConfig, AppItem, AppsState, PinnedAppConfig, Wing};
use crate::win32::icons::extract_icon_data_url;

static LNK_EXE_CACHE: Lazy<Mutex<HashMap<String, Option<String>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

/// Extract and cache the target `.exe` filename from a Windows `.lnk` file's raw bytes.
fn extract_lnk_target_exe_key(lnk_path: &str) -> Option<String> {
    let cache_key = lnk_path.to_ascii_lowercase();
    if let Ok(c) = LNK_EXE_CACHE.lock() {
        if let Some(found) = c.get(&cache_key) {
            return found.clone();
        }
    }

    let resolved = std::fs::read(lnk_path).ok().and_then(|bytes| {
        // Scan ASCII and UTF-16LE slices for `<name>.exe`
        let mut exes: Vec<String> = Vec::new();
        let ascii: String = bytes
            .iter()
            .map(|&b| if (0x20..=0x7E).contains(&b) { b as char } else { '\n' })
            .collect();
        let mut u16s = Vec::with_capacity(bytes.len() / 2);
        for p in bytes.chunks_exact(2) {
            u16s.push(u16::from_le_bytes([p[0], p[1]]));
        }
        let utf16 = String::from_utf16_lossy(&u16s);

        for text in [&ascii, &utf16] {
            for line in text.split(['\n', '\r', '\0']) {
                let lower = line.to_ascii_lowercase();
                if let Some(pos) = lower.find(".exe") {
                    let prefix = &line[..pos + 4];
                    let base = prefix
                        .rsplit(['\\', '/', ' ', '"'])
                        .next()
                        .unwrap_or("")
                        .trim();
                    if base.len() > 4 {
                        exes.push(normalized_exe_key(base));
                    }
                }
            }
        }
        // Prefer real app exe over Squirrel `update.exe` (e.g. Discord.exe)
        exes.iter()
            .find(|e| e.as_str() != "update.exe")
            .cloned()
            .or_else(|| exes.into_iter().next())
    });

    if let Ok(mut c) = LNK_EXE_CACHE.lock() {
        c.insert(cache_key, resolved.clone());
    }
    resolved
}

/// Snapshot of a visible top-level desktop window that belongs on the taskbar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningWindow {
    pub hwnd: u64,
    pub title: String,
    pub exe_path: String,
    pub exe_name_lower: String,
    pub is_focused: bool,
    pub class_name: String,
}

/// Normalize an executable path or command name to its lowercase stem/filename for matching.
pub fn normalized_exe_key(exe_path: &str) -> String {
    let trimmed = exe_path.trim().trim_matches('"');
    let file_name = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed)
        .to_ascii_lowercase();

    match file_name.as_str() {
        "wt.exe" | "windowsterminal.exe" => "windowsterminal.exe".to_string(),
        "code.exe" | "code - insiders.exe" => "code.exe".to_string(),
        _ => file_name,
    }
}

/// Derive a clean human-readable app display name from an executable path or window title.
pub fn friendly_app_name(exe_path: &str, window_title: &str) -> String {
    let key = normalized_exe_key(exe_path);
    match key.as_str() {
        "explorer.exe" => "File Explorer".to_string(),
        "chrome.exe" => "Chrome".to_string(),
        "msedge.exe" => "Edge".to_string(),
        "brave.exe" => "Brave".to_string(),
        "firefox.exe" => "Firefox".to_string(),
        "windowsterminal.exe" => "Terminal".to_string(),
        "powershell.exe" | "pwsh.exe" => "PowerShell".to_string(),
        "code.exe" => "VS Code".to_string(),
        "antigravity.exe" => "Antigravity".to_string(),
        "cursor.exe" => "Cursor".to_string(),
        "spotify.exe" => "Spotify".to_string(),
        "notepad.exe" => "Notepad".to_string(),
        "discord.exe" => "Discord".to_string(),
        "slack.exe" => "Slack".to_string(),
        "systemsettings.exe" => "Settings".to_string(),
        "calculatorapp.exe" | "calc.exe" => "Calculator".to_string(),
        _ => {
            let stem = Path::new(exe_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .trim();
            if !stem.is_empty() {
                let mut chars = stem.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                    None => window_title.to_string(),
                }
            } else {
                window_title.to_string()
            }
        }
    }
}

/// Check if a pinned configuration matches a live running window.
fn pinned_matches_window(pin: &PinnedAppConfig, win: &RunningWindow) -> bool {
    let win_key = normalized_exe_key(&win.exe_path);

    if pin.exe_path.to_ascii_lowercase().ends_with(".lnk") {
        if let Some(target_key) = extract_lnk_target_exe_key(&pin.exe_path) {
            if target_key == win_key {
                return true;
            }
        }
        if pin.id == "explorer" && (win.class_name == "CabinetWClass" || win_key == "explorer.exe") {
            return true;
        }
        // Fallback name match (e.g., Discord -> Discord.exe, Antigravity -> Antigravity.exe)
        let pin_stem = pin.name.to_ascii_lowercase().replace(' ', "");
        let win_stem = win_key.trim_end_matches(".exe").replace(' ', "");
        if !pin_stem.is_empty() && pin_stem == win_stem {
            return true;
        }
        return false;
    }

    if pin.exe_path.to_ascii_lowercase().starts_with("shell:appsfolder\\") {
        let aumid = pin.exe_path[17..].to_ascii_lowercase();
        let mapped_exe = if aumid.contains("windowsterminal") {
            Some("windowsterminal.exe")
        } else if aumid.contains("whatsapp") {
            Some("whatsapp.exe")
        } else if aumid.contains("windowsstore") {
            Some("winstore.app.exe")
        } else if aumid.contains("immersivecontrolpanel") {
            Some("systemsettings.exe")
        } else if aumid.contains("windowsalarms") {
            Some("time.exe")
        } else if aumid.contains("livelywallpaper") {
            Some("lively.exe")
        } else if aumid.contains("samsungnotes") {
            Some("samsungnotes.exe")
        } else if aumid.contains("yourphone") {
            Some("phoneexperiencehost.exe")
        } else if aumid.contains("windowsnotepad") {
            Some("notepad.exe")
        } else if aumid.starts_with("claude_") {
            Some("claude.exe")
        } else {
            None
        };
        if let Some(expected) = mapped_exe {
            if win_key == expected {
                return true;
            }
        }
        let pin_stem = pin.name.to_ascii_lowercase().replace(' ', "");
        let win_stem = win_key.trim_end_matches(".exe").replace(' ', "");
        return !pin_stem.is_empty() && (win_stem == pin_stem || win.title.to_ascii_lowercase().contains(&pin.name.to_ascii_lowercase()));
    }

    let pin_key = normalized_exe_key(&pin.exe_path);
    if !pin_key.is_empty() && pin_key == win_key {
        return true;
    }
    if pin.exe_path.eq_ignore_ascii_case("ms-settings:")
        && win_key == "systemsettings.exe"
    {
        return true;
    }
    // Special case: File Explorer windows use `CabinetWClass` even if exe is `explorer.exe`.
    if pin.id == "explorer" && win.class_name == "CabinetWClass" {
        return true;
    }
    false
}

/// Combine persisted `AppConfig` pinned wings with live enumerated desktop windows into `AppsState`.
pub fn reconcile_apps_state(config: &AppConfig, windows: &[RunningWindow]) -> AppsState {
    let mut matched_window_indices: HashSet<usize> = HashSet::new();

    let build_pinned_list =
        |pins: &[PinnedAppConfig], wing: Wing, matched: &mut HashSet<usize>| -> Vec<AppItem> {
            pins.iter()
                .map(|pin| {
                    let mut best_match: Option<(usize, &RunningWindow)> = None;
                    for (idx, win) in windows.iter().enumerate() {
                        if pinned_matches_window(pin, win) {
                            matched.insert(idx);
                            if best_match.is_none() || win.is_focused {
                                best_match = Some((idx, win));
                            }
                        }
                    }

                    let (running, focused, hwnd, icon_exe) = match best_match {
                        Some((_, w)) => (true, w.is_focused, Some(w.hwnd), w.exe_path.as_str()),
                        None => (false, false, None, pin.exe_path.as_str()),
                    };

                    let icon_data_url = pin
                        .icon_data_url
                        .clone()
                        .or_else(|| extract_icon_data_url(icon_exe, hwnd));

                    AppItem {
                        id: pin.id.clone(),
                        name: pin.name.clone(),
                        exe_path: pin.exe_path.clone(),
                        args: pin.args.clone(),
                        icon_data_url,
                        wing,
                        pinned: true,
                        running,
                        focused,
                        hwnd,
                    }
                })
                .collect()
        };

    let left_pinned = build_pinned_list(&config.left_pinned, Wing::Left, &mut matched_window_indices);
    let right_pinned = build_pinned_list(&config.right_pinned, Wing::Right, &mut matched_window_indices);

    // Group remaining unpinned running windows by normalized exe key so multiple windows of
    // the same app appear as one clean icon (preferring the focused window's HWND).
    let mut unpinned_running: Vec<AppItem> = Vec::new();
    let mut seen_unpinned_keys: Vec<String> = Vec::new();

    for (idx, win) in windows.iter().enumerate() {
        if matched_window_indices.contains(&idx) {
            continue;
        }
        let key = if !win.exe_path.is_empty() {
            normalized_exe_key(&win.exe_path)
        } else {
            format!("hwnd:{}", win.hwnd)
        };

        if let Some(pos) = seen_unpinned_keys.iter().position(|k| k == &key) {
            if win.is_focused {
                unpinned_running[pos].focused = true;
                unpinned_running[pos].hwnd = Some(win.hwnd);
            }
            continue;
        }

        seen_unpinned_keys.push(key.clone());
        let icon_data_url = extract_icon_data_url(&win.exe_path, Some(win.hwnd));
        let display_name = friendly_app_name(&win.exe_path, &win.title);
        let id = format!(
            "unpinned-{}",
            key.replace(".exe", "")
                .replace(|c: char| !c.is_ascii_alphanumeric(), "-")
        );

        unpinned_running.push(AppItem {
            id,
            name: display_name,
            exe_path: win.exe_path.clone(),
            args: None,
            icon_data_url,
            wing: Wing::Right,
            pinned: false,
            running: true,
            focused: win.is_focused,
            hwnd: Some(win.hwnd),
        });
    }

    AppsState {
        left_pinned,
        right_pinned,
        unpinned_running,
    }
}

/// Launch an application or focus/toggle-minimize its running window.
pub fn launch_or_focus(
    app_id: &str,
    exe_path: Option<&str>,
    args: Option<&[String]>,
    hwnd: Option<u64>,
    current_apps: &AppsState,
) -> Result<(), String> {
    // 1. Resolve target HWND from parameter or current apps snapshot.
    let target_hwnd = hwnd.or_else(|| {
        current_apps
            .left_pinned
            .iter()
            .chain(current_apps.right_pinned.iter())
            .chain(current_apps.unpinned_running.iter())
            .find(|item| item.id == app_id)
            .and_then(|item| item.hwnd)
    });

    if let Some(h) = target_hwnd {
        if crate::win32::focus_window_hwnd(h, true).is_ok() {
            return Ok(());
        }
    }

    // 2. Otherwise launch the executable or shell URI.
    let resolved_path = exe_path
        .map(|s| s.to_string())
        .or_else(|| {
            current_apps
                .left_pinned
                .iter()
                .chain(current_apps.right_pinned.iter())
                .chain(current_apps.unpinned_running.iter())
                .find(|item| item.id == app_id)
                .map(|item| item.exe_path.clone())
        })
        .unwrap_or_default();

    if resolved_path.is_empty() {
        return Err(format!("No executable path available for app '{app_id}'"));
    }

    let joined_args = args.map(|list| list.join(" "));

    if resolved_path.to_ascii_lowercase().starts_with("shell:") {
        return crate::win32::shell_execute_open("explorer.exe", Some(&resolved_path));
    }

    if resolved_path.contains("://")
        || resolved_path.starts_with("ms-")
        || resolved_path.to_ascii_lowercase().ends_with(".lnk")
    {
        return crate::win32::shell_execute_open(&resolved_path, joined_args.as_deref());
    }

    let mut cmd = Command::new(&resolved_path);
    if let Some(arg_list) = args {
        cmd.args(arg_list);
    }

    match cmd.spawn() {
        Ok(_) => Ok(()),
        Err(_) => crate::win32::shell_execute_open(&resolved_path, joined_args.as_deref()),
    }
}

/// Enumerate all visible, non-cloaked top-level desktop windows that belong on a taskbar.
#[cfg(windows)]
pub fn enumerate_taskbar_windows(exclude_hwnd: Option<u64>) -> Vec<RunningWindow> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongPtrW,
        GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, GWL_EXSTYLE, GW_OWNER,
        WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    struct EnumCtx {
        exclude_hwnd: Option<u64>,
        foreground: HWND,
        results: Vec<RunningWindow>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut EnumCtx);
        let hwnd_val = hwnd.0 as usize as u64;

        if ctx.exclude_hwnd == Some(hwnd_val) {
            return BOOL(1);
        }
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return BOOL(1);
        }

        // Skip cloaked windows (suspended UWP apps & other virtual desktops).
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return BOOL(1);
        }

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let is_tool = (ex_style & WS_EX_TOOLWINDOW.0) != 0;
        let is_app = (ex_style & WS_EX_APPWINDOW.0) != 0;
        let is_noactivate = (ex_style & WS_EX_NOACTIVATE.0) != 0;
        if (is_tool && !is_app) || is_noactivate {
            return BOOL(1);
        }

        let owner = GetWindow(hwnd, GW_OWNER).unwrap_or_default();
        if !owner.is_invalid() && !is_app {
            return BOOL(1);
        }

        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        let class_name = if class_len > 0 {
            String::from_utf16_lossy(&class_buf[..class_len as usize])
        } else {
            String::new()
        };

        if matches!(
            class_name.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "XamlExplorerHostIslandWindow"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
        ) {
            return BOOL(1);
        }

        let mut title_buf = vec![0u16; (title_len as usize) + 1];
        let copied = GetWindowTextW(hwnd, &mut title_buf);
        let title = String::from_utf16_lossy(&title_buf[..copied as usize]);
        if title.trim().is_empty() {
            return BOOL(1);
        }

        let exe_path = resolve_window_exe_path(hwnd, &class_name).unwrap_or_default();
        let exe_name_lower = Path::new(&exe_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        // Ignore invisible shell hosts and our own binary if title matched.
        if matches!(
            exe_name_lower.as_str(),
            "textinputhost.exe" | "shellexperiencehost.exe" | "searchhost.exe" | "startmenuexperiencehost.exe"
        ) {
            return BOOL(1);
        }

        ctx.results.push(RunningWindow {
            hwnd: hwnd_val,
            title,
            exe_path,
            exe_name_lower,
            is_focused: hwnd == ctx.foreground,
            class_name,
        });

        BOOL(1)
    }

    let mut ctx = EnumCtx {
        exclude_hwnd,
        foreground: unsafe { GetForegroundWindow() },
        results: Vec::new(),
    };

    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }

    ctx.results
}

#[cfg(not(windows))]
pub fn enumerate_taskbar_windows(_exclude_hwnd: Option<u64>) -> Vec<RunningWindow> {
    Vec::new()
}

/// Resolve the real executable path for a top-level window, unwrapping UWP `ApplicationFrameWindow`
/// child processes so Store apps (Settings, Calculator, Spotify, etc.) report their true binary.
#[cfg(windows)]
fn resolve_window_exe_path(
    hwnd: windows::Win32::Foundation::HWND,
    class_name: &str,
) -> Option<String> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetWindowThreadProcessId};

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return None;
    }

    let path = query_process_exe_path(pid);
    let is_uwp_frame = class_name == "ApplicationFrameWindow"
        || path
            .as_deref()
            .map(|p| p.to_ascii_lowercase().ends_with("applicationframehost.exe"))
            .unwrap_or(false);

    if is_uwp_frame {
        struct ChildCtx {
            host_pid: u32,
            real_pid: Option<u32>,
        }
        unsafe extern "system" fn child_proc(child: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut ChildCtx);
            let mut child_pid: u32 = 0;
            GetWindowThreadProcessId(child, Some(&mut child_pid));
            if child_pid != 0 && child_pid != ctx.host_pid {
                ctx.real_pid = Some(child_pid);
                return BOOL(0);
            }
            BOOL(1)
        }

        let mut cctx = ChildCtx {
            host_pid: pid,
            real_pid: None,
        };
        unsafe {
            let _ = EnumChildWindows(hwnd, Some(child_proc), LPARAM(&mut cctx as *mut _ as isize));
        }
        if let Some(real_pid) = cctx.real_pid {
            if let Some(real_path) = query_process_exe_path(real_pid) {
                return Some(real_path);
            }
        }
    }

    path
}

#[cfg(windows)]
fn query_process_exe_path(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if ok && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}
