# Firefox Tab Bridge - Native Host Installer
# Run this after building: cargo build --release

$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$exePath = Join-Path $scriptDir "tabs-host\target\release\ff-tabs-host.exe"
$manifestPath = Join-Path $scriptDir "com.ff.tabs.json"

if (-not (Test-Path $exePath)) {
    Write-Host "Error: $exePath not found. Run 'cargo build --release' first." -ForegroundColor Red
    exit 1
}

$manifest = @{
    name = "com.ff.tabs"
    description = "Firefox Tab Bridge Native Host"
    path = $exePath
    type = "stdio"
    allowed_extensions = @("ff-tabs@local")
}

$manifest | ConvertTo-Json | Out-File $manifestPath -Encoding UTF8
Write-Host "Created manifest: $manifestPath" -ForegroundColor Green

$regPath = "HKCU:\Software\Mozilla\NativeMessagingHosts\com.ff.tabs"
New-Item -Path $regPath -Force | Out-Null
Set-ItemProperty -Path $regPath -Name "(Default)" -Value $manifestPath
Write-Host "Registered native host in registry" -ForegroundColor Green

Write-Host "`nInstallation complete!" -ForegroundColor Cyan
