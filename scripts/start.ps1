$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

$root = Split-Path -Parent $PSScriptRoot
Write-Host "1. Building UI..." -ForegroundColor Cyan
Push-Location (Join-Path $root "ui")
if (-not (Test-Path "node_modules")) {
    npm install
}
npm run build
Pop-Location

Write-Host "2. Building standalone native Chess4Fun desktop app..." -ForegroundColor Cyan
Push-Location (Join-Path $root "engine")
cargo build --release --features desktop --bin Chess4Fun
$dll = Get-ChildItem "target\release\build" -Recurse -Filter "WebView2Loader.dll" | Where-Object { $_.FullName -like "*\x64\*" } | Select-Object -First 1
if ($dll) {
    Copy-Item $dll.FullName "target\release\WebView2Loader.dll" -Force
}
Write-Host "3. Launching Chess4Fun..." -ForegroundColor Green
Start-Process ".\target\release\Chess4Fun.exe"
Pop-Location
