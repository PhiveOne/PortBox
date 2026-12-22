@echo off
setlocal EnableExtensions
rem =============================================================
rem  rebuild.bat - build PortBox.exe again and start it
rem    rebuild               compile PortBox again (libraries are kept)
rem    rebuild full          delete everything built and start over
rem    rebuild [full] -NoRun do not start PortBox afterwards
rem  build-release.bat compiles only what changed.
rem  Quit any running game first: PortBox is closed for the build.
rem =============================================================

cd /d "%~dp0"
if not exist "Cargo.toml" (echo ERROR: Cargo.toml is not beside this file. & goto :fail)

set "FULL="
set "NORUN="
:args
if "%~1"=="" goto :ready
if /i "%~1"=="full" (set "FULL=1") else if /i "%~1"=="-NoRun" (set "NORUN=-NoRun") else (
    echo Unknown option: %~1
    echo Usage: rebuild [full] [-NoRun]
    goto :fail
)
shift
goto :args

:ready
where cargo >nul 2>nul
if errorlevel 1 (echo ERROR: cargo was not found. Install Rust from https://rustup.rs & goto :fail)

rem --- close this folder's PortBox: a running program cannot be replaced (the one in ..\portbox is left alone) ---
set "PB_DIR=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-Process PortBox -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($env:PB_DIR, 'OrdinalIgnoreCase') } | Stop-Process -Force -PassThru | Wait-Process -Timeout 10"

rem --- delete what was built; data\ and PortBox.exe itself are not touched ---
if defined FULL (
    echo Deleting everything built ...
    cargo clean
) else (
    echo Deleting PortBox's own build ...
    cargo clean --release -p portbox
)
if errorlevel 1 (echo ERROR: could not delete the old build. & goto :fail)

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-release.ps1" %NORUN%
if errorlevel 1 (echo. & echo REBUILD FAILED. The old PortBox.exe is still in place. & goto :fail)

echo.
echo Done: %~dp0PortBox.exe
endlocal & exit /b 0

:fail
echo.
pause
endlocal & exit /b 1
