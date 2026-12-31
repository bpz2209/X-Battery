@echo off
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -STA -File "%~dp0esc66-panel.ps1" %*
if errorlevel 1 pause
endlocal
