<#
.SYNOPSIS
Adds Windows Firewall rules that block vodka.exe and vodka-launcher.exe from the network.
.DESCRIPTION
Neither program needs the internet: the launcher has no network code and vodka.exe keeps the
title on loopback. These rules are a second line of defence, for example against a runtime DLL
you imported. Loopback traffic is not filtered by Windows Firewall, so local features keep working.
The launcher's web view runs in msedgewebview2.exe, which these rules do not cover; its content
policy already allows local pages only.
.PARAMETER Destination
Directory containing vodka.exe. Defaults to the parent of the scripts directory.
.PARAMETER Remove
Removes the rules this script created.
.EXAMPLE
.\scripts\block-network.ps1
.EXAMPLE
.\scripts\block-network.ps1 -Remove
#>
#Requires -RunAsAdministrator
[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$Destination,
    [switch]$Remove
)

$ErrorActionPreference = 'Stop'
$group = 'VI Launcher (offline)'

$existing = @(Get-NetFirewallRule -Group $group -ErrorAction SilentlyContinue)
if ($existing.Count -and $PSCmdlet.ShouldProcess($group, 'Remove existing firewall rules')) {
    $existing | Remove-NetFirewallRule
}
if ($Remove) {
    Write-Host "Removed $($existing.Count) firewall rule(s) in '$group'."
    return
}

if (-not $Destination) { $Destination = Join-Path $PSScriptRoot '..' }
$Destination = (Resolve-Path -LiteralPath $Destination).Path

$added = 0
foreach ($name in 'vodka.exe', 'vodka-launcher.exe') {
    $program = Join-Path $Destination $name
    if (-not (Test-Path -LiteralPath $program -PathType Leaf)) {
        Write-Warning "$program not found; skipped."
        continue
    }
    foreach ($direction in 'Outbound', 'Inbound') {
        if ($PSCmdlet.ShouldProcess($program, "Block $direction")) {
            New-NetFirewallRule -DisplayName "VI Launcher: block $name ($direction)" -Group $group `
                -Direction $direction -Program $program -Action Block -Profile Any | Out-Null
            $added++
        }
    }
}
Write-Host "Added $added firewall rule(s) in '$group'. Run with -Remove to undo."
