# MiPC - primer arranque (Windows). Ejecutar desde la carpeta de MiPC.
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
Write-Host "== MiPC: primer arranque ==" -ForegroundColor Cyan
if (-not (Get-Command tailscale -ErrorAction SilentlyContinue)) {
  Write-Host "Falta Tailscale. Instalalo desde https://tailscale.com/download/windows y entra con tu cuenta en el PC y el movil." -ForegroundColor Yellow
  Start-Process "https://tailscale.com/download/windows"; exit 1
}
$exe = @(".\mipc.exe", ".\target\release\mipc.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $exe) { Write-Host "No encuentro mipc.exe. Descarga la release o compila: cargo build --release" -ForegroundColor Yellow; exit 1 }
if (-not (Test-Path ".\frontend\dist\index.html")) { Write-Host "Falta frontend\dist (viene en el ZIP de la release)." -ForegroundColor Yellow; exit 1 }
Write-Host "Publicando acceso privado con Tailscale Serve (solo tu red)..."
tailscale serve --bg 18081
tailscale serve status
Write-Host "`nArrancando MiPC. En esta ventana saldra tu CODIGO DE INSTALACION (solo la primera vez)." -ForegroundColor Green
Write-Host "Abre en el movil la URL https://...ts.net de arriba, escribe el codigo, crea tu contrasena y guarda el 2FA."
Write-Host "Consejo: anade la pagina a la pantalla de inicio del movil (es una app instalable)."
& $exe
