//! Live AI Coding Agents service (Antigravity, OpenCode, Claude Code, Gemini CLI, Cursor).
//!
//! Combines three real sources of truth:
//! 1. Window auto-detection (`EnumWindows` matching title/exe for live `hwnd` & `windowTitle`)
//! 2. Local HTTP server on `http://127.0.0.1:47821` (`GET /health`, `GET /agents`, `POST /agent-status`)
//! 3. File watcher on `%USERPROFILE%\.liquid-notch\agents.json`

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use once_cell::sync::Lazy;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::models::{events, AgentAlertPayload, AgentStatus, AlertSeverity, CodingAgent};
use crate::services::apps::RunningWindow;
use crate::AppState;

/// Tracks when an agent was last explicitly updated via HTTP push / simulate / agents.json
/// so automatic local file-activity heuristics yield to explicit hooks for 25 seconds.
static MANUAL_OVERRIDE_MS: Lazy<Mutex<std::collections::HashMap<String, u64>>> =
    Lazy::new(|| Mutex::new(std::collections::HashMap::new()));

/// Number of seconds after the latest file write during which Antigravity/OpenCode counts as actively working.
const AUTO_ACTIVE_WINDOW_SECS: u64 = 18;
/// Manual push grace window before automatic local state detection resumes.
const MANUAL_OVERRIDE_GRACE_MS: u64 = 25_000;

pub const AGENT_HTTP_PORT: u16 = 47821;
pub const AGENT_HTTP_ADDR: &str = "127.0.0.1:47821";

/// Incoming payload accepted by `POST /agent-status` and `%USERPROFILE%\.liquid-notch\agents.json`.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AgentStatusInput {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub status: String,
    #[serde(default, alias = "taskSummary", alias = "task_summary", alias = "summary")]
    pub task_summary: Option<String>,
    #[serde(default, alias = "windowTitle", alias = "window_title")]
    pub window_title: Option<String>,
    #[serde(default)]
    pub hwnd: Option<u64>,
}

/// Wrapper supporting `{ "agents": [...] }`, `[ ... ]`, or a single `{ "id": ... }` JSON file.
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum AgentsJsonPayload {
    Wrapped { agents: Vec<AgentStatusInput> },
    List(Vec<AgentStatusInput>),
    Single(AgentStatusInput),
}

impl AgentsJsonPayload {
    pub fn into_vec(self) -> Vec<AgentStatusInput> {
        match self {
            Self::Wrapped { agents } => agents,
            Self::List(list) => list,
            Self::Single(one) => vec![one],
        }
    }
}

/// Current epoch timestamp in milliseconds.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Path to the optional file-based status bridge: `%USERPROFILE%\.liquid-notch\agents.json`.
pub fn agents_json_path() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile)
                .join(".liquid-notch")
                .join("agents.json");
        }
    }
    PathBuf::from(".liquid-notch").join("agents.json")
}

/// Default initial coding agents list (Antigravity + OpenCode).
pub fn default_agents() -> Vec<CodingAgent> {
    let ts = now_ms();
    vec![
        CodingAgent {
            id: "antigravity".to_string(),
            name: "Antigravity".to_string(),
            status: AgentStatus::Idle,
            task_summary: "Ready for workspace task".to_string(),
            started_at_ms: None,
            updated_at_ms: ts,
            window_title: None,
            hwnd: None,
        },
        CodingAgent {
            id: "opencode".to_string(),
            name: "OpenCode".to_string(),
            status: AgentStatus::Idle,
            task_summary: "Idle".to_string(),
            started_at_ms: None,
            updated_at_ms: ts,
            window_title: None,
            hwnd: None,
        },
    ]
}

/// Parse flexible agent status strings into strongly-typed `AgentStatus`.
pub fn parse_agent_status(raw: &str) -> Option<AgentStatus> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "working" | "running" | "busy" | "active" | "in_progress" => Some(AgentStatus::Working),
        "needs_input" | "needs-input" | "waiting" | "attention" | "blocked" | "input" => {
            Some(AgentStatus::NeedsInput)
        }
        "done" | "complete" | "completed" | "finished" | "success" => Some(AgentStatus::Done),
        "idle" | "ready" | "stopped" | "inactive" => Some(AgentStatus::Idle),
        _ => None,
    }
}

/// Parse raw JSON bytes into a list of `AgentStatusInput` updates.
pub fn parse_agent_payload_json(body: &str) -> Result<Vec<AgentStatusInput>, String> {
    let parsed: AgentsJsonPayload =
        serde_json::from_str(body).map_err(|e| format!("Invalid agent JSON payload: {e}"))?;
    let list = parsed.into_vec();
    if list.is_empty() {
        return Err("Agent JSON payload contained no entries".to_string());
    }
    for entry in &list {
        if entry.id.trim().is_empty() {
            return Err("Agent entry is missing a non-empty 'id'".to_string());
        }
        if parse_agent_status(&entry.status).is_none() {
            return Err(format!("Unsupported agent status '{}'", entry.status));
        }
    }
    Ok(list)
}

/// Canonical display name for known agent IDs.
pub fn canonical_agent_name(id: &str, provided: Option<&str>) -> String {
    if let Some(name) = provided {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    match id.trim().to_ascii_lowercase().as_str() {
        "antigravity" => "Antigravity".to_string(),
        "opencode" => "OpenCode".to_string(),
        "claude" | "claude-code" => "Claude Code".to_string(),
        "gemini" | "gemini-cli" => "Gemini CLI".to_string(),
        "cursor" => "Cursor".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => "Agent".to_string(),
            }
        }
    }
}

/// Apply an incoming status update to the tracked agents list.
///
/// Returns `Some(AgentAlertPayload)` whenever an agent transitions into `Done` or `NeedsInput`
/// (or always on `Done`/`NeedsInput` when `force_alert == true`).
pub fn apply_agent_update(
    agents: &mut Vec<CodingAgent>,
    input: AgentStatusInput,
    ts_ms: u64,
    force_alert: bool,
) -> Result<Option<AgentAlertPayload>, String> {
    let id = input.id.trim().to_ascii_lowercase();
    if id.is_empty() {
        return Err("Agent id must not be empty".to_string());
    }
    if let Ok(mut map) = MANUAL_OVERRIDE_MS.lock() {
        map.insert(id.clone(), ts_ms);
    }
    let next_status = parse_agent_status(&input.status)
        .ok_or_else(|| format!("Unknown agent status '{}'", input.status))?;

    let display_name = canonical_agent_name(&id, input.name.as_deref());

    let mut prev_status: Option<AgentStatus> = None;
    let mut updated_agent: Option<CodingAgent> = None;

    for agent in agents.iter_mut() {
        if agent.id.eq_ignore_ascii_case(&id) {
            prev_status = Some(agent.status);
            if input.name.is_some() {
                agent.name = display_name.clone();
            }
            agent.status = next_status;
            if let Some(ref summary) = input.task_summary {
                agent.task_summary = summary.clone();
            }
            if let Some(ref wt) = input.window_title {
                agent.window_title = Some(wt.clone());
            }
            if let Some(h) = input.hwnd {
                agent.hwnd = Some(h);
            }
            match next_status {
                AgentStatus::Working => {
                    if prev_status != Some(AgentStatus::Working) || agent.started_at_ms.is_none() {
                        agent.started_at_ms = Some(ts_ms);
                    }
                }
                AgentStatus::Idle => {
                    agent.started_at_ms = None;
                }
                AgentStatus::Done | AgentStatus::NeedsInput => {}
            }
            agent.updated_at_ms = ts_ms;
            updated_agent = Some(agent.clone());
            break;
        }
    }

    if updated_agent.is_none() {
        let created = CodingAgent {
            id: id.clone(),
            name: display_name,
            status: next_status,
            task_summary: input
                .task_summary
                .unwrap_or_else(|| default_summary_for_status(next_status).to_string()),
            started_at_ms: if next_status == AgentStatus::Working {
                Some(ts_ms)
            } else {
                None
            },
            updated_at_ms: ts_ms,
            window_title: input.window_title,
            hwnd: input.hwnd,
        };
        updated_agent = Some(created.clone());
        agents.push(created);
    }

    let agent = updated_agent.expect("agent created or updated");
    let transitioned_into_alert = matches!(next_status, AgentStatus::Done | AgentStatus::NeedsInput)
        && (force_alert || prev_status != Some(next_status));

    if transitioned_into_alert {
        let (severity, message) = match next_status {
            AgentStatus::Done => (
                AlertSeverity::Done,
                format!("{} finished: {}", agent.name, agent.task_summary),
            ),
            AgentStatus::NeedsInput => (
                AlertSeverity::NeedsInput,
                format!("{} needs your input", agent.name),
            ),
            _ => (AlertSeverity::Info, agent.task_summary.clone()),
        };

        return Ok(Some(AgentAlertPayload {
            agent_id: agent.id,
            agent_name: agent.name,
            status: next_status,
            message,
            severity,
            timestamp_ms: ts_ms,
        }));
    }

    Ok(None)
}

fn default_summary_for_status(status: AgentStatus) -> &'static str {
    match status {
        AgentStatus::Working => "Working on workspace task",
        AgentStatus::NeedsInput => "Waiting for your approval",
        AgentStatus::Done => "Task completed",
        AgentStatus::Idle => "Idle",
    }
}

/// Return age in seconds of a file's last modification time, if readable.
fn file_mtime_age_secs(path: &std::path::Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let elapsed = SystemTime::now().duration_since(modified).ok()?;
    Some(elapsed.as_secs())
}

/// Inspect `%USERPROFILE%\.gemini\antigravity` (`conversations\*.db-wal` + matching
/// `brain\<id>\.system_generated\logs\transcript.jsonl`) to detect real live Antigravity activity
/// with zero user configuration. Returns the age in seconds of the freshest activity write.
pub fn detect_antigravity_activity_age_secs() -> Option<u64> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let ag_root = PathBuf::from(profile).join(".gemini").join("antigravity");
    let conv_dir = ag_root.join("conversations");

    let mut freshest_age: Option<u64> = None;
    let mut freshest_conv_id: Option<String> = None;

    if let Ok(entries) = std::fs::read_dir(&conv_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !(name.ends_with(".db-wal") || name.ends_with(".db") || name.ends_with(".pb")) {
                continue;
            }
            if let Some(age) = file_mtime_age_secs(&path) {
                if freshest_age.map(|cur| age < cur).unwrap_or(true) {
                    freshest_age = Some(age);
                    let id = name
                        .trim_end_matches(".db-wal")
                        .trim_end_matches(".db")
                        .trim_end_matches(".pb")
                        .to_string();
                    freshest_conv_id = Some(id);
                }
            }
        }
    }

    if let Some(conv_id) = freshest_conv_id {
        let transcript = ag_root
            .join("brain")
            .join(conv_id)
            .join(".system_generated")
            .join("logs")
            .join("transcript.jsonl");
        if let Some(t_age) = file_mtime_age_secs(&transcript) {
            freshest_age = Some(freshest_age.map(|cur| cur.min(t_age)).unwrap_or(t_age));
        }
    }

    freshest_age
}

/// Inspect `%USERPROFILE%\.local\share\opencode` (`opencode.db-wal` and `opencode.log`) to detect
/// live OpenCode execution with zero user configuration.
pub fn detect_opencode_activity_age_secs() -> Option<u64> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let oc_dir = PathBuf::from(profile)
        .join(".local")
        .join("share")
        .join("opencode");
    let mut freshest: Option<u64> = None;
    for fname in ["opencode.db-wal", "opencode.log", "opencode.db"] {
        if let Some(age) = file_mtime_age_secs(&oc_dir.join(fname)) {
            freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
        }
    }
    freshest
}

/// Clean an Antigravity or terminal window title into a crisp short task label.
fn clean_agent_window_title(raw: &str, agent_name: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return format!("{agent_name} workspace");
    }
    // Strip trailing " - Antigravity" / " — Antigravity" suffix if present
    for sep in [" — ", " - "] {
        if let Some((head, tail)) = trimmed.rsplit_once(sep) {
            if tail.eq_ignore_ascii_case(agent_name) && !head.trim().is_empty() {
                return head.trim().to_string();
            }
        }
    }
    trimmed.to_string()
}

/// Match open desktop windows AND real live disk/transcript activity for Antigravity, OpenCode,
/// Claude Code, and Gemini CLI. Returns `(changed, alerts)` so automatic `Working -> Done`
/// transitions emit the subtle 2-second finish rim glow.
pub fn sync_agent_windows(
    agents: &mut Vec<CodingAgent>,
    windows: &[RunningWindow],
) -> (bool, Vec<AgentAlertPayload>) {
    let mut changed = false;
    let mut alerts: Vec<AgentAlertPayload> = Vec::new();
    let ts = now_ms();

    let find_match = |agent_id: &str| -> Option<&RunningWindow> {
        let needle_id = agent_id.to_ascii_lowercase();
        windows.iter().find(|w| {
            let title_l = w.title.to_ascii_lowercase();
            let exe_l = w.exe_name_lower.as_str();
            match needle_id.as_str() {
                "antigravity" => title_l.contains("antigravity") || exe_l.contains("antigravity"),
                "opencode" => title_l.contains("opencode") || exe_l.contains("opencode"),
                "claude" | "claude-code" => title_l.contains("claude code") || exe_l.contains("claude"),
                "gemini" | "gemini-cli" => title_l.contains("gemini cli") || title_l.contains("gemini-cli"),
                "cursor" => exe_l == "cursor.exe" || title_l.ends_with(" - cursor"),
                other => title_l.contains(other) || exe_l.contains(other),
            }
        })
    };

    let ag_age = detect_antigravity_activity_age_secs();
    let oc_age = detect_opencode_activity_age_secs();

    for agent in agents.iter_mut() {
        let matched = find_match(&agent.id);
        let next_hwnd = matched.map(|w| w.hwnd);
        let next_title = matched.map(|w| w.title.clone());
        if agent.hwnd != next_hwnd {
            agent.hwnd = next_hwnd;
            changed = true;
        }
        if agent.window_title != next_title {
            agent.window_title = next_title;
            changed = true;
        }

        // Skip automatic status inference if an explicit hook/simulation updated this agent recently
        let has_manual_override = MANUAL_OVERRIDE_MS
            .lock()
            .ok()
            .and_then(|m| m.get(&agent.id).copied())
            .map(|last_ts| ts.saturating_sub(last_ts) < MANUAL_OVERRIDE_GRACE_MS)
            .unwrap_or(false);
        if has_manual_override {
            continue;
        }

        let live_age_opt = match agent.id.as_str() {
            "antigravity" => ag_age,
            "opencode" => oc_age,
            _ => None,
        };

        if let Some(age_secs) = live_age_opt {
            let is_open = matched.is_some();
            let is_actively_writing = age_secs <= AUTO_ACTIVE_WINDOW_SECS;

            if is_actively_writing && (is_open || agent.id == "opencode") {
                let summary = matched
                    .map(|w| clean_agent_window_title(&w.title, &agent.name))
                    .unwrap_or_else(|| "Active coding session".to_string());
                if agent.status != AgentStatus::Working {
                    agent.status = AgentStatus::Working;
                    agent.started_at_ms = Some(ts.saturating_sub(age_secs * 1000));
                    agent.updated_at_ms = ts;
                    changed = true;
                }
                if agent.task_summary != summary {
                    agent.task_summary = summary;
                    changed = true;
                }
            } else if agent.status == AgentStatus::Working {
                // Transitioned from Working -> Done (trigger 2s emerald finish rim glow!)
                agent.status = AgentStatus::Done;
                agent.updated_at_ms = ts;
                let summary = matched
                    .map(|w| clean_agent_window_title(&w.title, &agent.name))
                    .unwrap_or_else(|| "Finished task".to_string());
                agent.task_summary = summary.clone();
                changed = true;
                alerts.push(AgentAlertPayload {
                    agent_id: agent.id.clone(),
                    agent_name: agent.name.clone(),
                    status: AgentStatus::Done,
                    message: format!("{} finished: {}", agent.name, summary),
                    severity: AlertSeverity::Done,
                    timestamp_ms: ts,
                });
            } else if agent.status == AgentStatus::Done && age_secs > 60 {
                // Calmly settle back to Idle after 60s
                agent.status = AgentStatus::Idle;
                agent.started_at_ms = None;
                agent.updated_at_ms = ts;
                changed = true;
            } else if agent.status == AgentStatus::Idle {
                let next_summary = if let Some(w) = matched {
                    clean_agent_window_title(&w.title, &agent.name)
                } else {
                    "Not running".to_string()
                };
                if agent.task_summary != next_summary {
                    agent.task_summary = next_summary;
                    changed = true;
                }
            }
        } else if agent.status == AgentStatus::Idle {
            let next_summary = if let Some(w) = matched {
                clean_agent_window_title(&w.title, &agent.name)
            } else {
                "Not running".to_string()
            };
            if agent.task_summary != next_summary {
                agent.task_summary = next_summary;
                changed = true;
            }
        }
    }

    // Auto-discover additional coding agent windows (Claude Code / Gemini CLI) if open.
    let extra_detectors: &[(&str, &str)] = &[
        ("claude-code", "Claude Code"),
        ("gemini-cli", "Gemini CLI"),
    ];
    for &(id, name) in extra_detectors {
        if agents.iter().any(|a| a.id == id) {
            continue;
        }
        if let Some(win) = find_match(id) {
            agents.push(CodingAgent {
                id: id.to_string(),
                name: name.to_string(),
                status: AgentStatus::Working,
                task_summary: clean_agent_window_title(&win.title, name),
                started_at_ms: Some(ts),
                updated_at_ms: ts,
                window_title: Some(win.title.clone()),
                hwnd: Some(win.hwnd),
            });
            changed = true;
        }
    }

    (changed, alerts)
}

/// Focus a coding agent's associated desktop window.
pub fn focus_agent(
    agent_id: &str,
    hwnd: Option<u64>,
    agents: &[CodingAgent],
    windows: &[RunningWindow],
) -> Result<(), String> {
    let target_hwnd = hwnd
        .or_else(|| {
            agents
                .iter()
                .find(|a| a.id.eq_ignore_ascii_case(agent_id))
                .and_then(|a| a.hwnd)
        })
        .or_else(|| {
            let needle = agent_id.to_ascii_lowercase();
            windows
                .iter()
                .find(|w| {
                    w.title.to_ascii_lowercase().contains(&needle)
                        || w.exe_name_lower.contains(&needle)
                })
                .map(|w| w.hwnd)
        });

    match target_hwnd {
        Some(h) => crate::win32::focus_window_hwnd(h, false),
        None => Err(format!("No open window found for coding agent '{agent_id}'")),
    }
}

/// Spawn the local HTTP server (`127.0.0.1:47821`) accepting coding agent status pushes.
pub fn spawn_agent_http_server(app_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let listener = match TcpListener::bind(AGENT_HTTP_ADDR).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[agents-http] Failed to bind {AGENT_HTTP_ADDR}: {e}");
                return;
            }
        };

        loop {
            match listener.accept().await {
                Ok((stream, _peer)) => {
                    let handle = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = handle_http_connection(stream, handle).await;
                    });
                }
                Err(_) => {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            }
        }
    });
}

/// Parse an HTTP/1.1 request line, headers, and body cleanly.
pub fn parse_http_request(raw: &[u8]) -> Option<(String, String, String)> {
    let header_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..header_end]).ok()?;
    let mut lines = head.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let path = parts.next()?.split('?').next().unwrap_or("/").to_string();

    let body_bytes = &raw[header_end + 4..];
    let body = String::from_utf8_lossy(body_bytes).to_string();
    Some((method, path, body))
}

async fn handle_http_connection(
    mut stream: TcpStream,
    app_handle: AppHandle,
) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    let mut expected_total: Option<usize> = None;

    loop {
        let n = match tokio::time::timeout(
            std::time::Duration::from_millis(1500),
            stream.read(&mut chunk),
        )
        .await
        {
            Ok(Ok(0)) => break,
            Ok(Ok(n)) => n,
            _ => break,
        };
        buf.extend_from_slice(&chunk[..n]);

        if expected_total.is_none() {
            if let Some(header_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&buf[..header_end]);
                let content_len = headers
                    .lines()
                    .find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            v.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                expected_total = Some(header_end + 4 + content_len);
            }
        }

        if let Some(target) = expected_total {
            if buf.len() >= target {
                break;
            }
        }
        if buf.len() > 256 * 1024 {
            break;
        }
    }

    let Some((method, path, body)) = parse_http_request(&buf) else {
        write_http_response(
            &mut stream,
            "400 Bad Request",
            r#"{"error":"Malformed HTTP request"}"#,
        )
        .await?;
        return Ok(());
    };

    match (method.as_str(), path.as_str()) {
        ("OPTIONS", _) => {
            let resp = concat!(
                "HTTP/1.1 204 No Content\r\n",
                "Access-Control-Allow-Origin: *\r\n",
                "Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n",
                "Access-Control-Allow-Headers: Content-Type\r\n",
                "Connection: close\r\n\r\n"
            );
            stream.write_all(resp.as_bytes()).await?;
        }
        ("GET", "/health") => {
            let payload = format!(
                r#"{{"status":"ok","service":"liquid-glass-notch-bar","port":{AGENT_HTTP_PORT}}}"#
            );
            write_http_response(&mut stream, "200 OK", &payload).await?;
        }
        ("GET", "/agents") => {
            let state = app_handle.state::<AppState>();
            let snapshot = state
                .agents
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            let json = serde_json::to_string(&snapshot).unwrap_or_else(|_| "[]".to_string());
            write_http_response(&mut stream, "200 OK", &json).await?;
        }
        ("POST", "/agent-status") => match parse_agent_payload_json(&body) {
            Ok(updates) => {
                let state = app_handle.state::<AppState>();
                let ts = now_ms();
                let mut alerts = Vec::new();
                let snapshot = {
                    let Ok(mut agents) = state.agents.lock() else {
                        write_http_response(
                            &mut stream,
                            "500 Internal Server Error",
                            r#"{"error":"Failed to lock agent state"}"#,
                        )
                        .await?;
                        return Ok(());
                    };
                    for upd in updates {
                        if let Ok(Some(alert)) = apply_agent_update(&mut agents, upd, ts, false) {
                            alerts.push(alert);
                        }
                    }
                    agents.clone()
                };

                let _ = app_handle.emit(events::AGENTS_UPDATED, &snapshot);
                for alert in alerts {
                    let _ = app_handle.emit(events::AGENT_ALERT, &alert);
                }

                let resp_json =
                    serde_json::to_string(&snapshot).unwrap_or_else(|_| "[]".to_string());
                write_http_response(&mut stream, "200 OK", &resp_json).await?;
            }
            Err(err) => {
                let escaped = serde_json::to_string(&err).unwrap_or_else(|_| "\"invalid\"".to_string());
                write_http_response(
                    &mut stream,
                    "400 Bad Request",
                    &format!(r#"{{"error":{escaped}}}"#),
                )
                .await?;
            }
        },
        _ => {
            write_http_response(&mut stream, "404 Not Found", r#"{"error":"Not found"}"#).await?;
        }
    }

    Ok(())
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    body: &str,
) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: application/json\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await
}

/// Spawn a lightweight file watcher polling `%USERPROFILE%\.liquid-notch\agents.json`.
pub fn spawn_agents_file_watcher(app_handle: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let path = agents_json_path();
        let mut last_modified: Option<SystemTime> = None;

        loop {
            if let Ok(meta) = std::fs::metadata(&path) {
                if let Ok(modified) = meta.modified() {
                    if last_modified != Some(modified) {
                        last_modified = Some(modified);
                        if let Ok(raw) = std::fs::read_to_string(&path) {
                            if let Ok(updates) = parse_agent_payload_json(&raw) {
                                let state = app_handle.state::<AppState>();
                                let ts = now_ms();
                                let mut alerts = Vec::new();
                                let snapshot = {
                                    if let Ok(mut agents) = state.agents.lock() {
                                        for upd in updates {
                                            if let Ok(Some(alert)) =
                                                apply_agent_update(&mut agents, upd, ts, false)
                                            {
                                                alerts.push(alert);
                                            }
                                        }
                                        Some(agents.clone())
                                    } else {
                                        None
                                    }
                                };

                                if let Some(snap) = snapshot {
                                    let _ = app_handle.emit(events::AGENTS_UPDATED, &snap);
                                    for alert in alerts {
                                        let _ = app_handle.emit(events::AGENT_ALERT, &alert);
                                    }
                                }
                            }
                        }
                    }
                }
            }

            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });
}
