@echo off
setlocal
title MiPC - primer arranque
cd /d "%~dp0"

rem Comprobaciones previas: si falta algo, explicarlo en vez de fallar en silencio.
if not exist "%~dp0scripts\primer-arranque.ps1" (
  echo ERROR: falta scripts\primer-arranque.ps1 en "%~dp0"
  echo.
  echo  1. Descomprime el ZIP completo de la release en una carpeta.
  echo  2. No ejecutes este .bat desde dentro del ZIP sin descomprimir.
  echo  3. Vuelve a intentarlo desde la carpeta descomprimida.
  pause
  exit /b 1
)
if not exist "%~dp0mipc.exe" if not exist "%~dp0target\release\mipc.exe" (
  echo ERROR: falta mipc.exe en "%~dp0"
  echo Descarga el ZIP completo de la release o compila con cargo build --release.
  pause
  exit /b 1
)
if not exist "%~dp0frontend\dist\index.html" (
  echo ERROR: falta frontend\dist\index.html en "%~dp0"
  echo Descarga el ZIP completo de la release, que ya incluye el frontend compilado.
  pause
  exit /b 1
)

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\primer-arranque.ps1"
set "mipc_rc=%errorlevel%"
if "%mipc_rc%" neq "0" echo.
if "%mipc_rc%" neq "0" echo MiPC termino con errores ^(codigo %mipc_rc%^). Revisa los mensajes de arriba.
pause
exit /b %mipc_rc%
