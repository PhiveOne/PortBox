@echo off
rem Rebuild the DEBUG PortBox by running build-debug.ps1 from this file's folder.
rem Any arguments (e.g. -NoRun) typed after the file are passed through to the script.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-debug.ps1" %*
if errorlevel 1 pause