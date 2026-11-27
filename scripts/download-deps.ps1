# Tai tu dong cac cong cu phu tro lon (Cloudflare Tunnel + Virtual Display Driver)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$binDir = Join-Path $root "bin"
New-Item -ItemType Directory -Force -Path $binDir | Out-Null

$cfExe = Join-Path $binDir "cloudflared.exe"
if (-not (Test-Path $cfExe)) {
    Write-Host "Dang tai cloudflared.exe..." -ForegroundColor Cyan
    curl.exe -fL "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe" -o $cfExe
}

$vddDir = Join-Path $binDir "VDD-Control"
if (-not (Test-Path $vddDir)) {
    $zipPath = Join-Path $binDir "VDD.Control.25.7.23.zip"
    Write-Host "Dang tai Virtual Display Driver Control..." -ForegroundColor Cyan
    curl.exe -fL "https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/25.7.23/VDD.Control.25.7.23.zip" -o $zipPath
    Expand-Archive -Path $zipPath -DestinationPath $vddDir -Force
    Remove-Item $zipPath -Force
}

Write-Host "Hoan tat! Bay gio ban co the chay StreamDeskIOS.exe." -ForegroundColor Green
