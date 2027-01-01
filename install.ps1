$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$apiUrl = "https://api.github.com/repos/chupuka/CastHyast/releases/latest"
$installDir = Join-Path $env:LOCALAPPDATA "CastHyast"
$exePath = Join-Path $installDir "cast-hyast.exe"
$headers = @{ "User-Agent" = "CastHyast-Installer" }

$release = Invoke-RestMethod -Uri $apiUrl -Headers $headers
$asset = $release.assets | Where-Object { $_.name -eq "cast-hyast.exe" } | Select-Object -First 1

if (-not $asset) {
    throw "Asset cast-hyast.exe was not found in the latest release."
}

New-Item -ItemType Directory -Path $installDir -Force | Out-Null
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $exePath -Headers $headers -UseBasicParsing

$installDir = [System.IO.Path]::GetFullPath($installDir).TrimEnd('\')
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$entries = @($userPath -split ";" | ForEach-Object { $_.Trim().TrimEnd('\') } | Where-Object { $_ })

if ($entries -notcontains $installDir) {
    $newUserPath = if ($userPath) { "$($userPath.TrimEnd(';'));$installDir" } else { $installDir }
    [Environment]::SetEnvironmentVariable("Path", $newUserPath, "User")
}

$currentEntries = @($env:Path -split ";" | ForEach-Object { $_.Trim().TrimEnd('\') } | Where-Object { $_ })
if ($currentEntries -notcontains $installDir) {
    $env:Path = "$env:Path;$installDir"
}

Write-Host ""
Write-Host "Installed: $exePath" -ForegroundColor Green
Write-Host ""
Write-Host "Launch now:"
Write-Host "  & `"$exePath`""
Write-Host ""
Write-Host "After restarting the terminal, run from anywhere:"
Write-Host "  cast-hyast"
Write-Host ""
Write-Host "Default hotkey: Alt + V. Config: %APPDATA%\CastHyast\config.json"