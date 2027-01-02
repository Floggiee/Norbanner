@echo off
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0norbanner-game-watch.ps1" -Action toggle
if errorlevel 1 (
    echo.
    echo Failed to toggle Norbanner game watcher ^(exit code %errorlevel%^).
    pause
    exit /b %errorlevel%
)
timeout /t 2 /nobreak >nul
