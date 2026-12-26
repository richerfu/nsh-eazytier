#Requires -RunAsAdministrator
<#
.SYNOPSIS
    Installs, starts, stops, or uninstalls the EasyTier GUI background Windows Service.
.EXAMPLE
    .\install-service.ps1 -Action Install -BinaryPath "C:\Program Files\EasyTier\easytier-core.exe"
    .\install-service.ps1 -Action Uninstall
#>
param(
    [ValidateSet("Install", "Start", "Stop", "Uninstall", "Status")]
    [string]$Action = "Status",
    [string]$ServiceName = "EasyTierGuiService",
    [string]$BinaryPath = "easytier-core.exe",
    [string]$ConfigDir = "$env:ProgramData\EasyTier\profiles",
    [string]$RpcPortal = "127.0.0.1:15888",
    [string]$LogDir = "$env:ProgramData\EasyTier\logs"
)

$ErrorActionPreference = "Stop"

switch ($Action) {
    "Install" {
        New-Item -ItemType Directory -Force -Path $ConfigDir | Out-Null
        New-Item -ItemType Directory -Force -Path $LogDir | Out-Null
        $binArgs = "`"$BinaryPath`" --config-dir `"$ConfigDir`" --rpc-portal $RpcPortal --file-log-dir `"$LogDir`""
        if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
            Stop-Service -Name $ServiceName -Force -ErrorAction SilentlyContinue
            sc.exe delete $ServiceName | Out-Null
            Start-Sleep -Seconds 1
        }
        New-Service -Name $ServiceName `
            -BinaryPathName $binArgs `
            -DisplayName "EasyTier Mesh VPN Service" `
            -Description "Runs EasyTier virtual mesh networks in the background with WinTUN privileges." `
            -StartupType Automatic | Out-Null
        Start-Service -Name $ServiceName
        Write-Host "Installed and started $ServiceName ($RpcPortal)."
    }
    "Start" {
        Start-Service -Name $ServiceName
    }
    "Stop" {
        Stop-Service -Name $ServiceName -Force
    }
    "Uninstall" {
        if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
            Stop-Service -Name $ServiceName -Force -ErrorAction SilentlyContinue
            sc.exe delete $ServiceName | Out-Null
            Write-Host "Removed $ServiceName."
        }
    }
    "Status" {
        Get-Service -Name $ServiceName -ErrorAction SilentlyContinue | Format-Table Name, Status, StartType
    }
}
