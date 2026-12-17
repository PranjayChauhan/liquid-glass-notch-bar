<#
.SYNOPSIS
    Emergency safety script to restore the native Windows taskbar on primary and secondary monitors.

.DESCRIPTION
    Locates Shell_TrayWnd (primary taskbar) and all Shell_SecondaryTrayWnd windows (multi-monitor taskbars)
    and restores them immediately via ShowWindow(SW_SHOW) + UpdateWindow.
    Safe to run at any time even if Liquid Glass Notch Taskbar is not running.

.EXAMPLE
    pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\restore-taskbar.ps1
#>

[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$win32Type = @"
using System;
using System.Runtime.InteropServices;

public static class LiquidNotchTaskbarRestore {
    public const int SW_SHOW = 5;

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowW(string lpClassName, string lpWindowName);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr FindWindowExW(IntPtr hWndParent, IntPtr hWndChildAfter, string lpszClass, string lpszWindow);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool UpdateWindow(IntPtr hWnd);

    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll", SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    public static extern bool SystemParametersInfoW(uint uiAction, uint uiParam, ref RECT pvParam, uint fWinIni);

    public const uint SPI_SETWORKAREA = 0x002F;
    public const uint SPI_GETWORKAREA = 0x0030;
    public const uint SPIF_SENDCHANGE = 0x0002;
}
"@

if (-not ("LiquidNotchTaskbarRestore" -as [type])) {
    Add-Type -TypeDefinition $win32Type -Language CSharp
}

$restoredCount = 0

$primary = [LiquidNotchTaskbarRestore]::FindWindowW("Shell_TrayWnd", $null)
if ($primary -ne [IntPtr]::Zero) {
    [void][LiquidNotchTaskbarRestore]::ShowWindow($primary, [LiquidNotchTaskbarRestore]::SW_SHOW)
    [void][LiquidNotchTaskbarRestore]::UpdateWindow($primary)
    $restoredCount++
}

$prev = [IntPtr]::Zero
while ($true) {
    $secondary = [LiquidNotchTaskbarRestore]::FindWindowExW([IntPtr]::Zero, $prev, "Shell_SecondaryTrayWnd", $null)
    if ($secondary -eq [IntPtr]::Zero) {
        break
    }
    [void][LiquidNotchTaskbarRestore]::ShowWindow($secondary, [LiquidNotchTaskbarRestore]::SW_SHOW)
    [void][LiquidNotchTaskbarRestore]::UpdateWindow($secondary)
    $restoredCount++
    $prev = $secondary
}

# Restore original primary monitor work area from backup or Shell_TrayWnd geometry
$backupPath = Join-Path $env:APPDATA "LiquidGlassNotchBar\workarea_backup.json"
$waRect = New-Object LiquidNotchTaskbarRestore+RECT
$restoredWorkArea = $false

if (Test-Path $backupPath) {
    try {
        $json = Get-Content $backupPath -Raw | ConvertFrom-Json
        $waRect.Left = [int]$json.left
        $waRect.Top = [int]$json.top
        $waRect.Right = [int]$json.right
        $waRect.Bottom = [int]$json.bottom
        if ($waRect.Right -gt $waRect.Left -and $waRect.Bottom -gt $waRect.Top) {
            [void][LiquidNotchTaskbarRestore]::SystemParametersInfoW(
                [LiquidNotchTaskbarRestore]::SPI_SETWORKAREA,
                0,
                [ref]$waRect,
                [LiquidNotchTaskbarRestore]::SPIF_SENDCHANGE
            )
            $restoredWorkArea = $true
        }
        Remove-Item $backupPath -Force -ErrorAction SilentlyContinue
    } catch {
        Remove-Item $backupPath -Force -ErrorAction SilentlyContinue
    }
}

if (-not $restoredWorkArea -and $primary -ne [IntPtr]::Zero) {
    $curWa = New-Object LiquidNotchTaskbarRestore+RECT
    $trayRc = New-Object LiquidNotchTaskbarRestore+RECT
    if ([LiquidNotchTaskbarRestore]::SystemParametersInfoW([LiquidNotchTaskbarRestore]::SPI_GETWORKAREA, 0, [ref]$curWa, 0) -and
        [LiquidNotchTaskbarRestore]::GetWindowRect($primary, [ref]$trayRc)) {
        if ($trayRc.Top -le 4) {
            $curWa.Top = $trayRc.Bottom
        } elseif ($trayRc.Bottom -gt $curWa.Bottom) {
            $curWa.Top = 0
            $curWa.Bottom = $trayRc.Top
        }
        [void][LiquidNotchTaskbarRestore]::SystemParametersInfoW(
            [LiquidNotchTaskbarRestore]::SPI_SETWORKAREA,
            0,
            [ref]$curWa,
            [LiquidNotchTaskbarRestore]::SPIF_SENDCHANGE
        )
    }
}

Write-Host "Restored $restoredCount native Windows taskbar window(s) and desktop work area." -ForegroundColor Green
