# Rebuild the RELEASE PortBox: stop any running instance, cargo build --release, relaunch.
# Usage: powershell -ExecutionPolicy Bypass -File C:\agent\PortBox\build-release.ps1
# Add -NoRun to rebuild without launching the app afterwards.
param([switch]$NoRun)

$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'target\release\PortBox.exe'

# A running PortBox locks its exe; cargo cannot replace it. Debug and release share the name.
$running = Get-Process PortBox -ErrorAction SilentlyContinue
if ($running) {
  Write-Host ('Stopping running PortBox (PID ' + ($running.Id -join ', ') + ')...')
  $running | Stop-Process -Force
  Start-Sleep -Milliseconds 500
}

Push-Location $PSScriptRoot
try {
  Write-Host 'Building (cargo build --release)...'
  cargo build --release
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit code $LASTEXITCODE)" }
} finally {
  Pop-Location
}

Write-Host 'Build OK.'
if (-not $NoRun) {
  Start-Process -FilePath $exe -WorkingDirectory $PSScriptRoot
  Write-Host "Launched $exe"
}