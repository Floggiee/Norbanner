@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0norbanner-game-watch.ps1" -Action toggle
timeout /t 2 /nobreak >nul
