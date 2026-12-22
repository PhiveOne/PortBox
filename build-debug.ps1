# Rebuild the DEBUG PortBox (egui): stop this folder's running instance, cargo build, relaunch.
# Usage: powershell -ExecutionPolicy Bypass -File C:\agent\portbox_r\build-debug.ps1
# Add -NoRun to rebuild without launching the app afterwards.
# Needs Rust 1.95 or newer, and Visual Studio's C++ tools with CMake (SDL2, for the controllers, is compiled in).
param([switch]$NoRun)

$ErrorActionPreference = 'Stop'
# SDL2's build files predate CMake 4; this lets CMake 4 take them (a plain cargo build needs it set too).
$env:CMAKE_POLICY_VERSION_MINIMUM = '3.5'
$exe = Join-Path $PSScriptRoot 'target\debug\PortBox.exe'

# A running PortBox locks its exe; only the one of this folder is stopped, not the WebView2 PortBox.
$running = Get-Process PortBox -ErrorAction SilentlyContinue | Where-Object { $_.Path -like (Join-Path $PSScriptRoot '*') }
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
