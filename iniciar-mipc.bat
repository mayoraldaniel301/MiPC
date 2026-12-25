@echo off
cd /d %~dp0
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\primer-arranque.ps1
pause
