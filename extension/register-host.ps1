# Register native messaging host for Firefox on Windows
$manifestPath = "$PSScriptRoot\com.ff.tabs.json"

# Firefox uses registry
$regPath = "HKCU:\SOFTWARE\Mozilla\NativeMessagingHosts\com.ff.tabs"

# Create the registry key
New-Item -Path $regPath -Force | Out-Null
Set-ItemProperty -Path $regPath -Name "(Default)" -Value $manifestPath

Write-Host "Registered native messaging host for Firefox"
Write-Host "Manifest: $manifestPath"
