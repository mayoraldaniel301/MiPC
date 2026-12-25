# Discord y desbloqueo de Windows

## Compartir en Discord (desde lejos)
1. En Discord: tu servidor → canal → ⚙️ → Integraciones → Webhooks → Nuevo webhook → Copiar URL.
2. En MiPC (móvil o PC) → Más → Compartir en Discord → pega la URL → Guardar.
3. «Compartir estado» envía CPU/RAM/tiempo encendido. «Compartir captura» envía además una captura de tu pantalla.
- El webhook se guarda solo en tu `mipc-config.json` local, nunca en el repo.
- Quien tenga esa URL puede publicar en tu canal: trátala como una contraseña. Si se filtra, borra el webhook en Discord y crea otro.

## ¿Meter la contraseña de Windows desde fuera?
MiPC no guarda ni teclea tu contraseña de Windows. Si lo hiciera, cualquiera que entrara en MiPC tendría tu cuenta de Windows entera.
Lo seguro:
- Wake on LAN para encender + MiPC (contraseña propia + 2FA) para controlar energía, archivos, programas, volumen y captura sin desbloquear Windows.
- Windows Hello / PIN en persona para desbloquear el escritorio.
- Inicio de sesión automático de Windows: solo si el PC está físicamente seguro; es decisión tuya en Configuración → Cuentas → Opciones de inicio de sesión. MiPC no lo activa.
- Bloquear el PC sí: Energía → Bloquear, manteniendo pulsado para confirmar.
