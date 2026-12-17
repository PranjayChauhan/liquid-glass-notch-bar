<#
.SYNOPSIS
    Launch Liquid Glass Notch Taskbar in Safe Preview Mode (keeps the native Windows taskbar visible).

.DESCRIPTION
    Sets LIQUID_NOTCH_KEEP_TASKBAR=1 and passes --keep-native-taskbar so you can preview the
    top Liquid Glass Notch Bar alongside your normal Windows taskbar without hiding it.

.EXAMPLE
    .\scripts\run-safe-preview.ps1
#>

[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

& (Join-Path $PSScriptRoot "run-notch-bar.ps1") -KeepNativeTaskbar
