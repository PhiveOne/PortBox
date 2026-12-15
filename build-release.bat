@echo off
rem Rebuild the RELEASE PortBox by running build-release.ps1 from this file's folder.
rem Any arguments (e.g. -NoRun) typed after the file are passed through to the script.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-release.ps1" %*
if errorlevel 1 pause