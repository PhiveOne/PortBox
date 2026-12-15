# Rebuild the DEBUG PortBox: stop any running instance, cargo build, relaunch.
# Usage: powershell -ExecutionPolicy Bypass -File C:\agent\PortBox\build-debug.ps1
# Add -NoRun to rebuild without launching the app afterwards.
param([switch]$NoRun)

$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot 'target\debug\PortBox.exe'

# A running PortBox locks the exe; cargo cannot replace it.
$running = Get-Process PortBox -ErrorAction SilentlyContinue
if ($running) {
  Write-Host ('Stopping running PortBox (PID ' + ($running.Id -join ', ') + ')...')
  $running | Stop-Process -Force
  Start-Sleep -Milliseconds 500
}

Push-Location $PSScriptRoot
try {
  Write-Host 'Building (cargo build)...'
  cargo build
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit code $LASTEXITCODE)" }
} finally {
  Pop-Location
}

Write-Host 'Build OK.'
if (-not $NoRun) {
  Start-Process -FilePath $exe -WorkingDirectory $PSScriptRoot
  Write-Host "Launched $exe"
}