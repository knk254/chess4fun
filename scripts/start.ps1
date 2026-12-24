$ErrorActionPreference = "Stop"
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

$root = Split-Path -Parent $PSScriptRoot
Write-Host "1. Building Rust engine (release + LTO + target-cpu=native)..." -ForegroundColor Cyan
Push-Location (Join-Path $root "engine")
cargo build --release
Pop-Location

Write-Host "2. Building Interactive Web UI..." -ForegroundColor Cyan
Push-Location (Join-Path $root "ui")
if (-not (Test-Path "node_modules")) {
    npm install
}
npm run build
Write-Host "3. Starting Chess4Fun Studio at http://127.0.0.1:3456 ..." -ForegroundColor Green
node server.mjs
Pop-Location
