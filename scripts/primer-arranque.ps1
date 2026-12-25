# MiPC - primer arranque (Windows). Ejecutar desde la carpeta de MiPC.
$ErrorActionPreference = "Stop"

# Raiz de MiPC: la carpeta que contiene scripts\. Si se ejecuta sin
# $PSScriptRoot (p. ej. pegado en consola), se usa la carpeta actual.
$root = if ($PSScriptRoot) { Split-Path $PSScriptRoot -Parent } else { (Get-Location).Path }
Set-Location $root
$port = if ($env:MIPC_PORT) { $env:MIPC_PORT } else { "18081" }

Write-Host "== MiPC: primer arranque ==" -ForegroundColor Cyan

$exe = @(".\mipc.exe", ".\target\release\mipc.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $exe) {
  Write-Host "ERROR: no encuentro mipc.exe en $root" -ForegroundColor Red
  Write-Host "Descarga el ZIP completo de la release y descomprimelo, o compila con: cargo build --release"
  exit 1
}
if (-not (Test-Path ".\frontend\dist\index.html")) {
  Write-Host "ERROR: falta frontend\dist\index.html en $root" -ForegroundColor Red
  Write-Host "El ZIP de la release ya incluye el frontend compilado; vuelve a descomprimirlo completo."
  Write-Host "Desde el codigo fuente: cd frontend; npm install; npm run build"
  exit 1
}

# Tailscale es recomendado para el movil, pero si falta o falla el
# arranque sigue en local: nunca debe bloquear el primer arranque.
if (Get-Command tailscale -ErrorAction SilentlyContinue) {
  Write-Host "Publicando acceso privado con Tailscale Serve (solo tu red) en el puerto $port..."
  try {
    & tailscale serve --bg $port
    if ($LASTEXITCODE -ne 0) { throw "tailscale serve termino con codigo $LASTEXITCODE" }
    & tailscale serve status
    Write-Host "URL privada en el movil: la https://...ts.net de arriba."
  } catch {
    Write-Host "AVISO: no se pudo publicar con Tailscale Serve ($($_.Exception.Message))" -ForegroundColor Yellow
    Write-Host "MiPC arrancara igualmente en local: http://127.0.0.1:$port"
  }
} else {
  Write-Host "AVISO: Tailscale no esta instalado; MiPC arrancara solo en local (http://127.0.0.1:$port)." -ForegroundColor Yellow
  Write-Host "Para abrirlo desde el movil instala Tailscale en PC y movil (misma cuenta): https://tailscale.com/download/windows"
  Write-Host "Despues publica el acceso con: tailscale serve --bg $port"
}

Write-Host "`nArrancando MiPC en http://127.0.0.1:$port ..." -ForegroundColor Green
Write-Host "En esta ventana saldra tu CODIGO DE INSTALACION (solo la primera vez)."
Write-Host "Abre la URL (local o https://...ts.net) en el movil, escribe el codigo y crea tu contrasena. El 2FA es opcional en Ajustes."
Write-Host "Consejo: anade la pagina a la pantalla de inicio del movil (es una app instalable)."
& $exe
exit $LASTEXITCODE
