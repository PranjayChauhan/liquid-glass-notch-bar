<#
.SYNOPSIS
    Push live Antigravity coding-agent status to Liquid Glass Notch Taskbar.

.DESCRIPTION
    Sends an HTTP POST to http://127.0.0.1:47821/agent-status. Falls back to writing
    %USERPROFILE%\.liquid-notch\agents.json if the notch bar HTTP server is offline.

.EXAMPLE
    .\integrations\antigravity-status.ps1 -Status working -Summary "Building Tauri v2 release bundle"
    .\integrations\antigravity-status.ps1 -Status done -Summary "Build and QA verified"
#>

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("working", "needs_input", "done", "idle")]
    [string]$Status,

    [Parameter(Mandatory = $false)]
    [string]$Summary = "",

    [Parameter(Mandatory = $false)]
    [string]$Endpoint = "http://127.0.0.1:47821/agent-status"
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($Summary)) {
    $Summary = switch ($Status) {
        "working"     { "Working on active task" }
        "needs_input" { "Needs your decision" }
        "done"        { "Task finished" }
        "idle"        { "Ready for workspace task" }
    }
}

$payload = @{
    id          = "antigravity"
    name        = "Antigravity"
    status      = $Status
    taskSummary = $Summary
} | ConvertTo-Json -Compress

try {
    $null = Invoke-RestMethod -Uri $Endpoint -Method Post -ContentType "application/json" -Body $payload -TimeoutSec 2
    Write-Output "Updated Antigravity -> $Status ($Summary)"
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
