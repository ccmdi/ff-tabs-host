# Firefox Tab Bridge - Native Host Uninstaller

$regPath = "HKCU:\Software\Mozilla\NativeMessagingHosts\com.ff.tabs"

if (Test-Path $regPath) {
    Remove-Item -Path $regPath -Force
    Write-Host "Removed registry entry" -ForegroundColor Green
} else {
    Write-Host "Registry entry not found" -ForegroundColor Yellow
}

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$manifestPath = Join-Path $scriptDir "com.ff.tabs.json"

if (Test-Path $manifestPath) {
    Remove-Item $manifestPath -Force
    Write-Host "Removed manifest file" -ForegroundColor Green
}

Write-Host "Uninstall complete" -ForegroundColor Cyan
