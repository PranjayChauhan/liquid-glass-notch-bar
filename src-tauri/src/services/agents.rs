//! Live AI Coding Agents service — auto-discovers installed desktop & CLI coding agents
//! (Antigravity, OpenCode, Claude Code, Codex, T3 Code, Hermes, Kilo Code, Factory Droid,
//! Pi Agent, Gemini, Cursor, Windsurf, Aider, Goose), extracts their real Windows icons,
//! and tracks live activity via:
//! 1. Local transcript / WAL / session file activity heuristics (zero configuration)
//! 2. Window auto-detection (`EnumWindows` matching title/exe for live `hwnd` & `windowTitle`)
//! 3. Local HTTP server on `http://127.0.0.1:47821` (`GET /health`, `GET /agents`, `POST /agent-status`)
//! 4. File watcher on `%USERPROFILE%\.liquid-notch\agents.json`

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use once_cell::sync::Lazy;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::models::{events, AgentAlertPayload, AgentStatus, AlertSeverity, CodingAgent};
use crate::services::apps::RunningWindow;
use crate::win32::icons::{extract_icon_data_url, extract_shell_item_icon_and_name};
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

/// Find a CLI command in `%APPDATA%\npm` or anywhere on `PATH`.
fn find_cli_on_path(candidates: &[&str]) -> Option<String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let npm_dir = PathBuf::from(&appdata).join("npm");
        if npm_dir.is_dir() {
            dirs.push(npm_dir);
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let home = PathBuf::from(&profile);
        for rel in [".local\\bin", ".cargo\\bin", "scoop\\shims"] {
            let p = home.join(rel);
            if p.is_dir() {
                dirs.push(p);
            }
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for raw in std::env::split_paths(&path_var) {
            if raw.is_dir() && !dirs.iter().any(|d| d == &raw) {
                dirs.push(raw);
            }
        }
    }

    for &cmd in candidates {
        for dir in &dirs {
            for ext in [".exe", ".cmd", ".bat", ""] {
                let candidate = dir.join(format!("{cmd}{ext}"));
                if candidate.is_file() {
                    return Some(cmd.to_string());
                }
            }
        }
    }
    None
}

/// Find the first existing file from a list of candidate paths.
fn first_existing_file(candidates: &[PathBuf]) -> Option<String> {
    candidates
        .iter()
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
}

/// Search Windows Start Menu / Taskbar shortcuts for a `.lnk` whose filename contains any keyword.
fn find_shortcut_matching(keywords: &[&str]) -> Option<String> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let base = PathBuf::from(appdata);
        dirs.push(
            base.join("Microsoft")
                .join("Internet Explorer")
                .join("Quick Launch")
                .join("User Pinned")
                .join("TaskBar"),
        );
        dirs.push(
            base.join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Ok(progdata) = std::env::var("PROGRAMDATA") {
        dirs.push(
            PathBuf::from(progdata)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("lnk"))
                    .unwrap_or(false)
                {
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if keywords.iter().any(|kw| stem.contains(kw)) {
                        return Some(path.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

/// Automatically discover all installed desktop and CLI AI coding agents on this laptop,
/// extracting real 48x48 Windows icons for desktop / Store apps.
pub fn discover_installed_coding_agents() -> Vec<CodingAgent> {
    let ts = now_ms();
    let profile = std::env::var("USERPROFILE").unwrap_or_default();
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let home = PathBuf::from(&profile);
    let local = PathBuf::from(&local_app);

    let mut discovered: Vec<CodingAgent> = Vec::new();

    let push_agent = |list: &mut Vec<CodingAgent>,
                      id: &str,
                      name: &str,
                      summary: &str,
                      icon_source: Option<&str>,
                      launch_path: Option<String>| {
        if list.iter().any(|a| a.id.eq_ignore_ascii_case(id)) {
            return;
        }
        let icon_data_url = icon_source.and_then(|src| extract_icon_data_url(src, None));
        list.push(CodingAgent {
            id: id.to_string(),
            name: name.to_string(),
            status: AgentStatus::Idle,
            task_summary: summary.to_string(),
            started_at_ms: None,
            updated_at_ms: ts,
            window_title: None,
            hwnd: None,
            icon_data_url,
            launch_path,
        });
    };

    // 1. Antigravity
    let ag_exe = first_existing_file(&[
        local.join("Programs").join("antigravity").join("Antigravity.exe"),
        local.join("Antigravity").join("Antigravity.exe"),
    ])
    .or_else(|| find_shortcut_matching(&["antigravity"]));
    let ag_dir = home.join(".gemini").join("antigravity");
    if ag_exe.is_some() || ag_dir.is_dir() {
        push_agent(
            &mut discovered,
            "antigravity",
            "Antigravity",
            "Installed · Ready",
            ag_exe.as_deref(),
            ag_exe.clone(),
        );
    }

    // 2. OpenCode
    let oc_cli = find_cli_on_path(&["opencode", "opencode2"]);
    let oc_exe = first_existing_file(&[
        local.join("Programs").join("opencode").join("OpenCode.exe"),
        local.join("OpenCode").join("OpenCode.exe"),
    ]);
    let oc_dir = home.join(".local").join("share").join("opencode");
    if oc_cli.is_some() || oc_exe.is_some() || oc_dir.is_dir() {
        let launch = oc_exe
            .clone()
            .or_else(|| oc_cli.as_ref().map(|c| format!("cli:{c}")));
        push_agent(
            &mut discovered,
            "opencode",
            "OpenCode",
            "CLI installed · Ready",
            oc_exe.as_deref(),
            launch,
        );
    }

    // 3. Claude Code (CLI + official Windows Store app icon if installed)
    let claude_cli = find_cli_on_path(&["claude"]);
    let claude_dir = home.join(".claude");
    let claude_uwp = "shell:AppsFolder\\Claude_pzs8sxrjxfjjc!Claude";
    let (claude_uwp_icon, _) = extract_shell_item_icon_and_name(claude_uwp);
    let claude_exe = first_existing_file(&[local.join("AnthropicClaude").join("claude.exe")])
        .or_else(|| find_shortcut_matching(&["claude"]));
    if claude_cli.is_some() || claude_dir.is_dir() || claude_uwp_icon.is_some() || claude_exe.is_some() {
        let icon_url = claude_uwp_icon.or_else(|| {
            claude_exe
                .as_deref()
                .and_then(|p| extract_icon_data_url(p, None))
        });
        let launch = claude_cli
            .as_ref()
            .map(|c| format!("cli:{c}"))
            .or_else(|| claude_exe.clone())
            .or_else(|| Some(claude_uwp.to_string()));
        discovered.push(CodingAgent {
            id: "claude-code".to_string(),
            name: "Claude Code".to_string(),
            status: AgentStatus::Idle,
            task_summary: if claude_cli.is_some() {
                "CLI installed · Ready".to_string()
            } else {
                "Installed · Ready".to_string()
            },
            started_at_ms: None,
            updated_at_ms: ts,
            window_title: None,
            hwnd: None,
            icon_data_url: icon_url,
            launch_path: launch,
        });
    }

    // 4. OpenAI Codex
    let codex_cli = find_cli_on_path(&["codex"]);
    let codex_dir = home.join(".codex");
    if codex_cli.is_some() || codex_dir.is_dir() {
        let launch = codex_cli
            .as_ref()
            .map(|c| format!("cli:{c}"))
            .or_else(|| Some("cli:codex".to_string()));
        push_agent(
            &mut discovered,
            "codex",
            "Codex",
            "Installed · Ready",
            None,
            launch,
        );
    }

    // 5. T3 Code
    let t3_exe = first_existing_file(&[
        local.join("Programs").join("t3code").join("T3 Code (Beta).exe"),
        local.join("Programs").join("t3code").join("T3 Code.exe"),
    ])
    .or_else(|| find_shortcut_matching(&["t3 code"]));
    if t3_exe.is_some() {
        push_agent(
            &mut discovered,
            "t3code",
            "T3 Code",
            "Installed · Ready",
            t3_exe.as_deref(),
            t3_exe.clone(),
        );
    }

    // 6. Hermes Agent
    let hermes_exe = first_existing_file(&[
        local
            .join("hermes")
            .join("hermes-agent")
            .join("apps")
            .join("desktop")
            .join("release")
            .join("win-unpacked")
            .join("Hermes.exe"),
        local.join("Programs").join("hermes").join("Hermes.exe"),
    ])
    .or_else(|| find_shortcut_matching(&["hermes"]));
    let hermes_cli = find_cli_on_path(&["hermes"]).or_else(|| {
        let bin = local.join("hermes").join("bin").join("hermes.exe");
        bin.is_file().then(|| bin.to_string_lossy().to_string())
    });
    let hermes_dir = home.join(".hermes");
    if hermes_exe.is_some() || hermes_cli.is_some() || hermes_dir.is_dir() {
        let launch = hermes_exe.clone().or_else(|| {
            hermes_cli.as_ref().map(|c| {
                if c.contains('\\') {
                    c.clone()
                } else {
                    format!("cli:{c}")
                }
            })
        });
        push_agent(
            &mut discovered,
            "hermes",
            "Hermes",
            "Installed · Ready",
            hermes_exe.as_deref(),
            launch,
        );
    }

    // 7. Gemini / Gemini CLI
    let gemini_exe = first_existing_file(&[
        local.join("Google").join("Gemini").join("Gemini.exe"),
        local.join("Programs").join("gemini").join("Gemini.exe"),
    ])
    .or_else(|| find_shortcut_matching(&["gemini"]));
    let gemini_cli = find_cli_on_path(&["gemini"]);
    if gemini_exe.is_some() || gemini_cli.is_some() {
        let label = if gemini_cli.is_some() && gemini_exe.is_none() {
            "Gemini CLI"
        } else {
            "Gemini"
        };
        let launch = gemini_exe
            .clone()
            .or_else(|| gemini_cli.as_ref().map(|c| format!("cli:{c}")));
        push_agent(
            &mut discovered,
            "gemini-cli",
            label,
            "Installed · Ready",
            gemini_exe.as_deref(),
            launch,
        );
    }

    // 8. Kilo Code
    if let Some(cmd) = find_cli_on_path(&["kilo", "kilocode"]) {
        push_agent(
            &mut discovered,
            "kilo",
            "Kilo Code",
            "CLI installed · Ready",
            None,
            Some(format!("cli:{cmd}")),
        );
    }

    // 9. Factory Droid
    if let Some(cmd) = find_cli_on_path(&["droid"]) {
        push_agent(
            &mut discovered,
            "droid",
            "Factory Droid",
            "CLI installed · Ready",
            None,
            Some(format!("cli:{cmd}")),
        );
    }

    // 10. Pi Agent
    if let Some(cmd) = find_cli_on_path(&["pi"]) {
        push_agent(
            &mut discovered,
            "pi",
            "Pi Agent",
            "CLI installed · Ready",
            None,
            Some(format!("cli:{cmd}")),
        );
    }

    // 11. Cursor
    let cursor_exe = first_existing_file(&[
        local.join("Programs").join("cursor").join("Cursor.exe"),
    ])
    .or_else(|| find_shortcut_matching(&["cursor"]));
    if cursor_exe.is_some() {
        push_agent(
            &mut discovered,
            "cursor",
            "Cursor",
            "Installed · Ready",
            cursor_exe.as_deref(),
            cursor_exe.clone(),
        );
    }

    // 12. Windsurf
    let windsurf_exe = first_existing_file(&[
        local.join("Programs").join("windsurf").join("Windsurf.exe"),
    ])
    .or_else(|| find_shortcut_matching(&["windsurf"]));
    if windsurf_exe.is_some() {
        push_agent(
            &mut discovered,
            "windsurf",
            "Windsurf",
            "Installed · Ready",
            windsurf_exe.as_deref(),
            windsurf_exe.clone(),
        );
    }

    // 13. Aider / Goose / Amp / Cline
    for &(id, name, cmds) in &[
        ("aider", "Aider", &["aider"][..]),
        ("goose", "Goose", &["goose"][..]),
        ("amp", "Amp", &["amp"][..]),
        ("cline", "Cline", &["cline"][..]),
    ] {
        if let Some(cmd) = find_cli_on_path(cmds) {
            push_agent(
                &mut discovered,
                id,
                name,
                "CLI installed · Ready",
                None,
                Some(format!("cli:{cmd}")),
            );
        }
    }

    if discovered.is_empty() {
        push_agent(
            &mut discovered,
            "antigravity",
            "Antigravity",
            "Ready for workspace task",
            None,
            None,
        );
        push_agent(
            &mut discovered,
            "opencode",
            "OpenCode",
            "Idle",
            None,
            None,
        );
    }

    discovered
}

/// Default initial coding agents list — auto-discovers every installed coding agent on this PC.
pub fn default_agents() -> Vec<CodingAgent> {
    discover_installed_coding_agents()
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
        "codex" => "Codex".to_string(),
        "t3code" | "t3-code" => "T3 Code".to_string(),
        "hermes" => "Hermes".to_string(),
        "kilo" | "kilocode" => "Kilo Code".to_string(),
        "droid" | "factory-droid" => "Factory Droid".to_string(),
        "pi" => "Pi Agent".to_string(),
        "gemini" | "gemini-cli" => "Gemini".to_string(),
        "cursor" => "Cursor".to_string(),
        "windsurf" => "Windsurf".to_string(),
        "aider" => "Aider".to_string(),
        "goose" => "Goose".to_string(),
        "amp" => "Amp".to_string(),
        "cline" => "Cline".to_string(),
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
            icon_data_url: None,
            launch_path: None,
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

/// Return age in seconds of the newest file inside a directory (non-recursive).
fn freshest_file_age_in_dir(dir: &Path) -> Option<u64> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut freshest: Option<u64> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(age) = file_mtime_age_secs(&path) {
            freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
        }
    }
    freshest
}

/// Inspect `%USERPROFILE%\.claude` (`history.jsonl`, `sessions/`, `projects/`) to detect
/// live Claude Code CLI/desktop activity.
pub fn detect_claude_activity_age_secs() -> Option<u64> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let root = PathBuf::from(profile).join(".claude");
    if !root.is_dir() {
        return None;
    }
    let mut freshest: Option<u64> = None;
    for candidate in [root.join("history.jsonl"), root.join("stats-cache.json")] {
        if let Some(age) = file_mtime_age_secs(&candidate) {
            freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
        }
    }
    for sub in ["sessions", "projects", "todos"] {
        let sub_dir = root.join(sub);
        if let Some(age) = freshest_file_age_in_dir(&sub_dir) {
            freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
        }
    }
    freshest
}

/// Inspect `%USERPROFILE%\.codex` (`*.sqlite-wal`, `.codex-global-state.json`, `sessions/`)
/// to detect live OpenAI Codex activity.
pub fn detect_codex_activity_age_secs() -> Option<u64> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let root = PathBuf::from(profile).join(".codex");
    if !root.is_dir() {
        return None;
    }
    let mut freshest: Option<u64> = None;
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.ends_with(".sqlite-wal")
                || name.ends_with(".db-wal")
                || name == ".codex-global-state.json"
                || name == "history.jsonl"
            {
                if let Some(age) = file_mtime_age_secs(&path) {
                    freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
                }
            }
        }
    }
    if let Some(age) = freshest_file_age_in_dir(&root.join("sessions")) {
        freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
    }
    freshest
}

/// Inspect `%USERPROFILE%\.hermes` to detect live Hermes agent activity.
pub fn detect_hermes_activity_age_secs() -> Option<u64> {
    let profile = std::env::var("USERPROFILE").ok()?;
    let root = PathBuf::from(profile).join(".hermes");
    if !root.is_dir() {
        return None;
    }
    let mut freshest = freshest_file_age_in_dir(&root);
    for sub in ["logs", "sessions", "data"] {
        if let Some(age) = freshest_file_age_in_dir(&root.join(sub)) {
            freshest = Some(freshest.map(|cur| cur.min(age)).unwrap_or(age));
        }
    }
    freshest
}

/// Returns true if an executable path is a generic shell/terminal host rather than a dedicated GUI app.
fn is_generic_terminal_exe(exe_name_lower: &str) -> bool {
    matches!(
        exe_name_lower,
        "windowsterminal.exe"
            | "wt.exe"
            | "pwsh.exe"
            | "powershell.exe"
            | "cmd.exe"
            | "conhost.exe"
            | "mintty.exe"
            | "wezterm-gui.exe"
            | "alacritty.exe"
            | "kitty.exe"
    )
}

/// Canonical tie-breaker order for sorting discovered coding agents.
fn agent_base_order(id: &str) -> usize {
    match id {
        "antigravity" => 0,
        "opencode" => 1,
        "claude-code" => 2,
        "codex" => 3,
        "t3code" => 4,
        "hermes" => 5,
        "gemini-cli" => 6,
        "kilo" => 7,
        "droid" => 8,
        "pi" => 9,
        "cursor" => 10,
        "windsurf" => 11,
        "aider" => 12,
        "goose" => 13,
        "amp" => 14,
        "cline" => 15,
        _ => 50,
    }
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

/// Match open desktop windows AND real live disk/transcript activity across all installed coding agents.
/// Returns `(changed, alerts)` so automatic `Working -> Done` transitions emit the subtle 2-second
/// finish rim glow.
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
                "claude" | "claude-code" => {
                    title_l.contains("claude code")
                        || exe_l.contains("claude")
                        || title_l == "claude"
                        || title_l.ends_with(" - claude")
                }
                "codex" => title_l.contains("codex") || exe_l.contains("codex"),
                "t3code" => title_l.contains("t3 code") || exe_l.contains("t3 code") || exe_l.contains("t3code"),
                "hermes" => title_l.contains("hermes") || exe_l.contains("hermes"),
                "kilo" => title_l.contains("kilo code") || title_l.contains("kilocode") || exe_l.contains("kilo"),
                "droid" => title_l.contains("factory droid") || title_l.starts_with("droid") || exe_l.contains("droid"),
                "pi" => title_l.contains("pi agent") || title_l.starts_with("pi —") || title_l.starts_with("pi - "),
                "gemini" | "gemini-cli" => {
                    exe_l == "gemini.exe"
                        || title_l.contains("gemini cli")
                        || title_l.contains("gemini-cli")
                        || title_l == "gemini"
                }
                "cursor" => exe_l == "cursor.exe" || title_l.ends_with(" - cursor"),
                "windsurf" => exe_l == "windsurf.exe" || title_l.ends_with(" - windsurf"),
                other => title_l.contains(other) || exe_l.contains(other),
            }
        })
    };

    let ag_age = detect_antigravity_activity_age_secs();
    let oc_age = detect_opencode_activity_age_secs();
    let claude_age = detect_claude_activity_age_secs();
    let codex_age = detect_codex_activity_age_secs();
    let hermes_age = detect_hermes_activity_age_secs();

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

        // Backfill real native app icon from a running dedicated GUI window if missing
        if agent.icon_data_url.is_none() {
            if let Some(win) = matched {
                if !is_generic_terminal_exe(&win.exe_name_lower) && !win.exe_path.is_empty() {
                    if let Some(icon) = extract_icon_data_url(&win.exe_path, Some(win.hwnd)) {
                        agent.icon_data_url = Some(icon);
                        changed = true;
                    }
                }
            }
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
            "claude-code" => claude_age,
            "codex" => codex_age,
            "hermes" => hermes_age,
            _ => None,
        };

        let is_cli_backed = matches!(
            agent.id.as_str(),
            "opencode" | "claude-code" | "codex" | "hermes"
        );

        if let Some(age_secs) = live_age_opt {
            let is_open = matched.is_some();
            let is_actively_writing = age_secs <= AUTO_ACTIVE_WINDOW_SECS;

            if is_actively_writing && (is_open || is_cli_backed) {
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
                    "Installed · Ready".to_string()
                };
                if agent.task_summary != next_summary {
                    agent.task_summary = next_summary;
                    changed = true;
                }
            }
        } else if agent.status == AgentStatus::Idle {
            let next_summary = if let Some(w) = matched {
                clean_agent_window_title(&w.title, &agent.name)
            } else if agent.launch_path.as_deref().is_some_and(|p| p.starts_with("cli:")) {
                "CLI installed · Ready".to_string()
            } else {
                "Installed · Ready".to_string()
            };
            if agent.task_summary != next_summary {
                agent.task_summary = next_summary;
                changed = true;
            }
        }
    }

    // Auto-discover any newly opened coding agent window that wasn't present at startup.
    let extra_detectors: &[(&str, &str)] = &[
        ("claude-code", "Claude Code"),
        ("codex", "Codex"),
        ("t3code", "T3 Code"),
        ("hermes", "Hermes"),
        ("gemini-cli", "Gemini"),
        ("kilo", "Kilo Code"),
        ("droid", "Factory Droid"),
        ("pi", "Pi Agent"),
        ("cursor", "Cursor"),
        ("windsurf", "Windsurf"),
    ];
    for &(id, name) in extra_detectors {
        if agents.iter().any(|a| a.id == id) {
            continue;
        }
        if let Some(win) = find_match(id) {
            let icon_data_url = if !is_generic_terminal_exe(&win.exe_name_lower) && !win.exe_path.is_empty() {
                extract_icon_data_url(&win.exe_path, Some(win.hwnd))
            } else {
                None
            };
            agents.push(CodingAgent {
                id: id.to_string(),
                name: name.to_string(),
                status: AgentStatus::Idle,
                task_summary: clean_agent_window_title(&win.title, name),
                started_at_ms: None,
                updated_at_ms: ts,
                window_title: Some(win.title.clone()),
                hwnd: Some(win.hwnd),
                icon_data_url,
                launch_path: (!win.exe_path.is_empty()).then(|| win.exe_path.clone()),
            });
            changed = true;
        }
    }

    // Sort dynamically: active/needs-input -> done -> open window -> installed ready, preserving stable order within each tier.
    let before_order: Vec<String> = agents.iter().map(|a| a.id.clone()).collect();
    agents.sort_by(|a, b| {
        let rank = |ag: &CodingAgent| -> u8 {
            match ag.status {
                AgentStatus::NeedsInput => 0,
                AgentStatus::Working => 1,
                AgentStatus::Done => 2,
                AgentStatus::Idle => {
                    if ag.hwnd.is_some() {
                        3
                    } else {
                        4
                    }
                }
            }
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| agent_base_order(&a.id).cmp(&agent_base_order(&b.id)))
            .then_with(|| a.name.cmp(&b.name))
    });
    let after_order: Vec<String> = agents.iter().map(|a| a.id.clone()).collect();
    if before_order != after_order {
        changed = true;
    }

    (changed, alerts)
}

/// Focus a coding agent's open desktop window, or launch it if closed and installed.
pub fn focus_agent(
    agent_id: &str,
    hwnd: Option<u64>,
    agents: &[CodingAgent],
    windows: &[RunningWindow],
) -> Result<(), String> {
    let matched_agent = agents.iter().find(|a| a.id.eq_ignore_ascii_case(agent_id));
    let target_hwnd = hwnd
        .or_else(|| matched_agent.and_then(|a| a.hwnd))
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

    if let Some(h) = target_hwnd {
        return crate::win32::focus_window_hwnd(h, false);
    }

    if let Some(launch) = matched_agent.and_then(|a| a.launch_path.as_deref()) {
        if let Some(cli_cmd) = launch.strip_prefix("cli:") {
            let args = format!("pwsh -NoExit -Command {cli_cmd}");
            if crate::win32::shell_execute_open("wt.exe", Some(&args)).is_ok() {
                return Ok(());
            }
            return crate::win32::shell_execute_open(
                "pwsh.exe",
                Some(&format!("-NoExit -Command {cli_cmd}")),
            );
        }
        if launch.to_ascii_lowercase().starts_with("shell:") {
            return crate::win32::shell_execute_open("explorer.exe", Some(launch));
        }
        return crate::win32::shell_execute_open(launch, None);
    }

    Err(format!("No open window or launch path found for coding agent '{agent_id}'"))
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
