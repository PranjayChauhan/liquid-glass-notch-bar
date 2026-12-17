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

Write-Host "Restored $restoredCount native Windows taskbar window(s)." -ForegroundColor Green
