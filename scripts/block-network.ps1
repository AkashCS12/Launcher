<#
.SYNOPSIS
Adds Windows Firewall rules that block VI.exe (the game runtime) from the network.
.DESCRIPTION
VI.exe already keeps the title on loopback. These rules are a second line of defence, for
example against a runtime DLL you imported. Loopback traffic is not filtered by Windows
Firewall, so local features keep working. VI-Launcher.exe is left alone by default because it
downloads runtimes from their official vendors. Pass -IncludeLauncher to block it too, then use
Import file on the Runtimes page instead of Install.
.PARAMETER Destination
Directory containing VI.exe. Defaults to the parent of the scripts directory.
.PARAMETER IncludeLauncher
Also block VI-Launcher.exe.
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
    [switch]$IncludeLauncher,
    [switch]$Remove
)

$ErrorActionPreference = 'Stop'
$group = 'VI Launcher'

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
$programs = @('VI.exe')
if ($IncludeLauncher) { $programs += 'VI-Launcher.exe' }
foreach ($name in $programs) {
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
