# Live AI Coding Agent Integrations

Liquid Glass Notch Taskbar automatically discovers open **Antigravity**, **OpenCode**, **Claude Code**, **Gemini CLI**, and **Cursor** windows so clicking any agent card in the Notch focuses its window immediately.

To stream rich live statuses (`working`, `needs_input`, `done`, `idle`) and trigger the **2-second subtle glass rim finish glow**, use either the **local HTTP endpoint** or the **JSON status file**.

---

## 1. Local HTTP Endpoint (`http://127.0.0.1:47821`)

| Method | Path | Description |
| :--- | :--- | :--- |
| `GET` | `/health` | Returns `200 OK` with `{ "status": "ok", "service": "liquid-glass-notch-bar", "port": 47821 }` |
| `GET` | `/agents` | Returns the live JSON array of tracked coding agents |
| `POST` | `/agent-status` | Updates one or more agents and triggers `agent-alert` on transitions into `done` or `needs_input` |

### JSON Body Schema (`POST /agent-status`)

```json
{
  "id": "opencode",
  "name": "OpenCode",
  "status": "working",
  "taskSummary": "Implementing Windows SMTC album art extraction"
}
```

Valid `status` values:
- `"working"` (aliases: `"running"`, `"busy"`, `"active"`)
- `"needs_input"` (aliases: `"needs-input"`, `"waiting"`, `"attention"`) — triggers warm amber 2s rim glow
- `"done"` (aliases: `"completed"`, `"finished"`) — triggers emerald/accent 2s rim glow
- `"idle"` (aliases: `"ready"`)

### Quick `curl` Test

```bash
curl -X POST http://127.0.0.1:47821/agent-status \
  -H "Content-Type: application/json" \
  -d '{"id":"opencode","name":"OpenCode","status":"done","taskSummary":"All tests passed"}'
```

---

## 2. PowerShell Helper Scripts

### OpenCode Hook (`integrations/opencode-hook.ps1`)

```powershell
# Mark task started
.\integrations\opencode-hook.ps1 -Status working -Summary "Refactoring API layer"

# Ask for user approval (triggers amber rim glow)
.\integrations\opencode-hook.ps1 -Status needs_input -Summary "Approve schema migration"

# Mark task finished (triggers emerald rim glow)
.\integrations\opencode-hook.ps1 -Status done -Summary "Migration and tests passed"
```

### Antigravity Status (`integrations/antigravity-status.ps1`)

```powershell
.\integrations\antigravity-status.ps1 -Status working -Summary "Running full-stack QA verification"
.\integrations\antigravity-status.ps1 -Status done -Summary "Verification complete"
```

---

## 3. File-Based Bridge (`%USERPROFILE%\.liquid-notch\agents.json`)

If a tool or hook prefers writing a file instead of making an HTTP call, write a single agent object, a JSON array, or `{ "agents": [...] }` to:

```text
%USERPROFILE%\.liquid-notch\agents.json
```

Example:

```json
{
  "agents": [
    {
      "id": "antigravity",
      "name": "Antigravity",
      "status": "working",
      "taskSummary": "Polishing Liquid Glass top bar"
    },
    {
      "id": "opencode",
      "name": "OpenCode",
      "status": "idle",
      "taskSummary": "Ready"
    }
  ]
}
```

The backend watches this file automatically and updates the Notch within 1 second.
