<#
.SYNOPSIS
    Launch Liquid Glass Notch Taskbar (optimized release binary).

.DESCRIPTION
    Starts the standalone Liquid Glass Notch Taskbar Windows desktop shell.
    Automatically hides the native Windows bottom taskbar (restoring it on exit/panic/tray quit)
    unless -KeepNativeTaskbar is passed.

.EXAMPLE
    .\scripts\run-notch-bar.ps1
    .\scripts\run-notch-bar.ps1 -KeepNativeTaskbar
#>

[CmdletBinding()]
param(
    [switch]$KeepNativeTaskbar
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$releaseExe = Join-Path $repoRoot "src-tauri\target\release\liquid-glass-notch-bar.exe"
$debugExe = Join-Path $repoRoot "src-tauri\target\debug\liquid-glass-notch-bar.exe"

$exePath = if (Test-Path $releaseExe) {
    $releaseExe
} elseif (Test-Path $debugExe) {
    $debugExe
} else {
    throw "No compiled binary found. Run 'npx tauri build --no-bundle' in $repoRoot first."
}

# Stop any running instance cleanly so single-instance guard & work-area state reset smoothly.
$existing = Get-Process -Name "liquid-glass-notch-bar" -ErrorAction SilentlyContinue
if ($existing) {
    Write-Host "Stopping existing Liquid Glass Notch Taskbar instance..." -ForegroundColor Yellow
    $existing | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 350
}

$argsList = @()
if ($KeepNativeTaskbar) {
    $env:LIQUID_NOTCH_KEEP_TASKBAR = "1"
    $argsList += "--keep-native-taskbar"
    Write-Host "Launching Liquid Glass Notch Taskbar (Safe Mode — keeping native Windows taskbar)..." -ForegroundColor Cyan
} else {
    Remove-Item Env:LIQUID_NOTCH_KEEP_TASKBAR -ErrorAction SilentlyContinue
    Write-Host "Launching Liquid Glass Notch Taskbar..." -ForegroundColor Cyan
    Write-Host "Tip: Right-click the system tray icon -> 'Restore Native Taskbar & Quit', or run .\scripts\restore-taskbar.ps1 anytime." -ForegroundColor DarkGray
}

$cmdLine = "`"$exePath`""
if ($argsList.Count -gt 0) { $cmdLine += " " + ($argsList -join " ") }
# Launch fully detached (survives the parent shell/terminal closing)
[void](Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmdLine; CurrentDirectory = (Split-Path $exePath) })
