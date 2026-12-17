<#
.SYNOPSIS
    Push live OpenCode coding-agent status to Liquid Glass Notch Taskbar.

.DESCRIPTION
    Sends an HTTP POST to http://127.0.0.1:47821/agent-status. If the notch bar is not
    currently listening, automatically writes %USERPROFILE%\.liquid-notch\agents.json as a fallback.

.EXAMPLE
    .\integrations\opencode-hook.ps1 -Status working -Summary "Refactoring Win32 acrylic layer"
    .\integrations\opencode-hook.ps1 -Status done -Summary "All unit tests green"
    .\integrations\opencode-hook.ps1 -Status needs_input -Summary "Approve database migration"
#>

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("working", "needs_input", "done", "idle")]
    [string]$Status,

    [Parameter(Mandatory = $false)]
    [string]$Summary = "",

    [Parameter(Mandatory = $false)]
    [string]$AgentId = "opencode",

    [Parameter(Mandatory = $false)]
    [string]$Name = "OpenCode",

    [Parameter(Mandatory = $false)]
    [string]$Endpoint = "http://127.0.0.1:47821/agent-status"
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Summary)) {
    $Summary = switch ($Status) {
        "working"     { "Working on workspace task" }
        "needs_input" { "Waiting for your input" }
        "done"        { "Task completed" }
        "idle"        { "Idle" }
    }
}

$payload = @{
    id          = $AgentId
    name        = $Name
    status      = $Status
    taskSummary = $Summary
} | ConvertTo-Json -Compress

try {
    $null = Invoke-RestMethod -Uri $Endpoint -Method Post -ContentType "application/json" -Body $payload -TimeoutSec 2
    Write-Output "Updated $Name -> $Status ($Summary)"
}
catch {
    $dir = Join-Path $env:USERPROFILE ".liquid-notch"
    if (-not (Test-Path $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    $filePath = Join-Path $dir "agents.json"
    Set-Content -Path $filePath -Value $payload -Encoding UTF8
    Write-Output "HTTP endpoint unavailable; wrote fallback status to $filePath"
}
