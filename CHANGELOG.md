# Cambios

## 0.2.2 — 2FA opcional: login solo con contraseña
- El doble factor ya no es obligatorio: el login es solo con contraseña salvo que lo actives en Ajustes → «Doble factor (2FA)».
- Compatible con configuraciones existentes: una config anterior (con secreto TOTP guardado) se carga igual, conserva su secreto y simplemente deja de pedir el código; al volver a una versión anterior, el 2FA vuelve a funcionar. Contraseña, carpetas, programas y demás ajustes no cambian.
- Nuevos endpoints `POST /api/auth/2fa/enable|confirm|disable` (con sesión iniciada); `/api/state` expone `two_factor_enabled`/`two_factor_required`. El setup ya no genera ni muestra un secreto TOTP.

## 0.2.1 — arranque a prueba de fallos
- El ZIP de Windows (`MiPC-windows-x64.zip`) incluye por fin `scripts/`, `frontend/dist` y `mipc.exe`; el workflow de release verifica el contenido del ZIP antes de publicar.
- `iniciar-mipc.bat` comprueba `scripts\primer-arranque.ps1`, `mipc.exe` y `frontend\dist\index.html` y explica cómo arreglarlo (descomprimir el ZIP completo) en lugar de fallar en silencio.
- `primer-arranque.ps1` no aborta si Tailscale no está instalado o falla `tailscale serve`: avisa y arranca en local (`http://127.0.0.1:18081`).

## 0.1.0 — primera versión pública
- Energía con temporizador cancelable, estado en directo, programas, archivos, captura, Wake on LAN y registro de actividad.
- PWA premium móvil + vista de escritorio; app de escritorio Tauri preparada.
- Seguridad: código de instalación, argon2id + 2FA, sesiones revocables, límites de subida.
- Instalador de primer arranque para Windows y releases automáticas con GitHub Actions.
