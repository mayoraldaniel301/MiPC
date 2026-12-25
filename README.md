# MiPC ⏻ Tu PC, en tu bolsillo

![MiPC — Tu PC, en tu bolsillo](demo/banner-mipc.png)

<div align="center">

[![⬇ DESCARGAR MiPC PARA WINDOWS (.exe)](https://img.shields.io/badge/%E2%AC%87_DESCARGAR_MiPC-Windows_.exe-22c55e?style=for-the-badge&logo=windows)](https://github.com/mayoraldaniel301/MiPC/releases/latest)

**Un clic, sin compilar.** El `.exe` es el instalador de Windows. En el móvil no hay .exe: abre MiPC en el navegador y «Añadir a pantalla de inicio» (app PWA).

</div>


[![CI](https://github.com/mayoraldaniel301/MiPC/actions/workflows/ci.yml/badge.svg)](https://github.com/mayoraldaniel301/MiPC/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/mayoraldaniel301/MiPC)](https://github.com/mayoraldaniel301/MiPC/releases/latest)
[![Estrellas](https://img.shields.io/github/stars/mayoraldaniel301/MiPC?style=social)](https://github.com/mayoraldaniel301/MiPC/stargazers)
[![Rust](https://img.shields.io/badge/Rust-1.101%20%C2%B7%20axum-orange)](https://www.rust-lang.org/)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-green)](LICENSE)
[![Privado con Tailscale](https://img.shields.io/badge/privado-Tailscale-blue)](https://tailscale.com)
[![Windows](https://img.shields.io/badge/Windows-PWA-0078D4)](#instalación-fácil-windows-recomendado)

**Apaga tu PC desde la cama.** 😴 Controla tu PC Windows desde el móvil
como si estuvieras delante: energía con temporizador, estado en directo,
archivos, programas, volumen, portapapeles, notificaciones y Wake on LAN.
Gratis, open source y privado: sin abrir puertos y sin nube.

<div align="center">

[![Vídeo promocional de MiPC](assets/promo-cixo.gif)](assets/promo-cixo.mp4)

▶️ [Ver el vídeo promocional completo (23 s)](assets/promo-cixo.mp4)

</div>

**¿Te sirve? Dale una ⭐** — ayuda a que más gente lo descubra.
Landing: `landing/index.html` (lista para GitHub Pages) · Pack de lanzamiento: `docs/VIRAL.md`

## ✨ Funciones
- ⏻ **Energía**: apagar/reiniciar/suspender/bloquear con temporizador (hasta 24 h), cuenta atrás visual y cancelación. Wake on LAN.
- 📊 **En directo**: CPU, RAM, discos, procesos, gráficas, historial y captura de pantalla.
- 📁 **Archivos**: buscar en todo el PC, descargar y subir (512 MB, en streaming).
- 🚀 **Programas y atajos**: abre solo lo que configures, favoritos ⭐ y atajos rápidos.
- 🔊 **Volumen, música y brillo** desde el móvil.
- 📋 **Portapapeles compartido**, 🔗 abrir enlaces en el PC y 🔔 notificaciones al PC.
- 🎙️ **Control por voz** en español: «apaga en 30 minutos», «libera RAM», «modo cine» (confirmación en acciones peligrosas).
- 🧹 **Liberar RAM** estilo Mem Reduct, sin cerrar tus programas, con MB liberados.
- 💬 **Discord en un toque**: estado y captura del PC a tu servidor con tu webhook.
- 🌙 **Rutinas y modos**: «a dormir», modo juego, modo cine y «estoy fuera».
- 🔔 **Avisos al móvil**: calor/CPU alta y descarga terminada. Widget de estado y QR para conectar otro móvil.
- 🎨 **Temas de color**, iconos reales de apps, atajos en pantalla de inicio y copia de configuración sin secretos.
- 🔒 **Seguridad**: código de instalación de un solo uso, contraseña argon2id + 2FA TOTP, sesiones revocables, solo localhost + Tailscale Serve.

## 🆚 ¿Por qué no TeamViewer / AnyDesk / escritorio remoto?
| | MiPC | Remotos clásicos |
|---|---|---|
| Precio | Gratis, open source | Gratis limitado / pago |
| Exposición | Solo tu red privada (Tailscale) | Nube de un tercero |
| Enfoque | Acciones rápidas desde el móvil | Escritorio completo |
| Cuenta | Sin cuenta en la nube | Cuenta obligatoria |

MiPC no sustituye un escritorio remoto completo: es el mando rápido y privado de tu PC.

## ❓ FAQ
**¿Es seguro?** El servidor solo escucha en `127.0.0.1`; desde fuera solo se llega por tu Tailscale, con contraseña + 2FA.
**¿Necesito abrir puertos?** No. Nunca.
**¿Funciona fuera de casa?** Sí, mientras PC y móvil estén en tu Tailscale.
**¿Y encenderlo apagado?** Wake on LAN desde otro equipo de tu red, si tu placa/BIOS lo permite.
**¿Cuánto cuesta?** Nada. MIT.

## Detalle técnico v1

- **Energía**: apagar, reiniciar, suspender y bloquear, con temporizador
  programable (hasta 24 h) y cancelación. Siempre pide confirmación.
- **Estado en directo**: CPU, RAM, discos, tiempo encendido y procesos
  (con opción de cerrar un proceso, confirmando antes).
- **Programas**: abre solo los programas que tú configures (sin comandos
  arbitrarios).
- **Archivos**: ver, descargar y subir dentro de tu carpeta de usuario
  (o las raíces que configures), con protección contra salir de ellas.
- **Pantalla**: captura bajo demanda.
- **Wake on LAN**: paquete mágico a otro equipo, y comando
  `mipc wol AA:BB:CC:DD:EE:FF` para encender este PC desde otro equipo
  de tu red.
- **Registro de actividad**: cada login, acción de energía, descarga,
  subida y programa queda registrado (`mipc.log` y en la app).

## Seguridad

- Primera instalación protegida con código de un solo uso mostrado solo en tu PC.
- Login con contraseña (argon2id) **y** código 2FA TOTP (sin reutilizar códigos)
  (Google Authenticator, Authy…).
- Bloqueo tras 5 intentos fallidos en 5 minutos.
- Sesiones con cookie HttpOnly+Secure+SameSite=Strict, token guardado hasheado, revocables todas de golpe.
- Límites de tamaño (JSON 1 MB, subida 512 MB en streaming sin cargar en RAM), cabeceras de seguridad y CSP.
- Solo escucha en localhost; Tailscale pone el HTTPS y la red privada.
- Sin comandos arbitrarios: programas por lista configurada y acciones
  de energía fijas, siempre con confirmación.
- Binario release sin rutas personales: `trim-paths = "object"` (Rust 1.101)
  limpia las rutas absolutas de compilación.

## Instalación fácil (Windows, recomendado)

1. Instala [Tailscale](https://tailscale.com/download/windows) en el PC y en el móvil, misma cuenta.
2. Descarga el ZIP de la última *release*, descomprímelo donde quieras.
3. Doble clic en `iniciar-mipc.bat`. La ventana mostrará tu **código de instalación** y la URL privada `https://…ts.net`.
4. Abre esa URL en el móvil, escribe el código, crea tu contraseña y guarda el secreto 2FA en tu app de autenticación.
5. Añade la página a la pantalla de inicio: queda como una app.

Sin cuentas en la nube, sin abrir puertos, sin exponer nada a internet.

## Uso desde el código fuente

Requisitos: Rust, Node (solo para compilar el frontend una vez) y
[Tailscale](https://tailscale.com) en el PC y en el móvil, misma cuenta.

```powershell
cd frontend
npm install
npm run build
cd ..
cargo run --release
```

En otra terminal, publica el acceso privado:

```powershell
tailscale serve --bg 18081
```

Abre en el móvil la URL que te da Tailscale (`https://tu-pc.tu-red.ts.net`),
crea tu contraseña, guarda el secreto 2FA en tu app de autenticación y
añade la página a la pantalla de inicio: es una PWA instalable.

Variables opcionales: `MIPC_PORT` (por defecto 18081) y `MIPC_CONFIG`
(ruta de `mipc-config.json`, donde viven el hash de la contraseña, el
secreto 2FA, las carpetas permitidas y los programas).

## Wake on LAN

Para encender el PC apagado hace falta que la placa lo soporte y esté
activado en la BIOS y en Windows (administrador de dispositivos →
tarjeta de red → administración de energía). El paquete lo tiene que
enviar otro equipo encendido de la misma red:

```powershell
mipc wol AA:BB:CC:DD:EE:FF
```

## Estado y límites honestos de la v1

Probado en Linux: compilación, tests (TOTP RFC 6238, Wake on LAN,
protección de rutas), setup, login con 2FA, estado, archivos,
temporizador de apagado programado y cancelado.

Sin probar todavía en Windows real: apagado/reinicio/suspensión/bloqueo,
captura de pantalla con PowerShell y Wake on LAN en una red doméstica
(el entorno de desarrollo bloquea el broadcast UDP). La temperatura de
la CPU no se muestra en la v1.

## Licencia

MIT.

## Novedades v2 (diseño x200)

- **App móvil PWA premium**: navegación inferior, panel con medidores
  circulares CPU/RAM/discos, gráficas en directo cada 2 s, cuenta atrás
  visual con anillo para la acción de energía programada, confirmación
  en pantalla (sin diálogos del navegador), archivos en tarjetas con
  migas de pan, programas con iconos, actividad en línea de tiempo.
- **Vista de escritorio**: barra lateral, gráficas en dos columnas y
  acciones de energía en fila. Misma app, responsive.
- **App de escritorio Rust/Tauri** preparada en `desktop/` (bandeja del
  sistema): sin compilar aún, se compila en Windows (ver su README).
- Accesibilidad: foco visible, etiquetas ARIA, `prefers-reduced-motion`.
- Backend: `/api/power/pending` devuelve acción, hora de ejecución y
  segundos restantes para la cuenta atrás.

Vídeo promocional y capturas en `demo/` (`promo-mipc.mp4`,
`movil-*.png`, `escritorio-*.png`).

## Capturas y vídeos

| Panel | Energía | Archivos | Programas |
|---|---|---|---|
| ![Panel](demo/movil-panel.png) | ![Energía](demo/movil-energia.png) | ![Archivos](demo/movil-archivos.png) | ![Programas](demo/movil-programas.png) |

![Escritorio](demo/escritorio-panel.png)

- Vídeo promocional (estilo Cixo, 23 s): [`assets/promo-cixo.mp4`](assets/promo-cixo.mp4)
- Vídeo promocional vertical: `demo/promo-mipc.mp4`
- Vídeo promocional para LinkedIn: `demo/promo-mipc-linkedin.mp4`
- Prueba real programar/cancelar apagado y Wake on LAN: `demo/prueba-encendido-apagado.mp4`

## Extras

- Voz en off en los vídeos promo, rutina «a dormir», modo juego (libera RAM), avisos de calor y de descarga, widget de estado, QR para conectar otro móvil, temas de color, atajos de inicio y copia de configuración sin secretos.

## 🎵 Créditos

- Música de los vídeos promocionales: **«Digital Lemonade» — Kevin MacLeod**
  ([incompetech.com](https://incompetech.com)), licencia
  [Creative Commons Attribution 3.0 (CC BY 3.0)](https://creativecommons.org/licenses/by/3.0/).
  Fragmento recortado y mezclado bajo la voz.
- La canción «AIRE» de Lucho RK que se ve en Spotify dentro del vídeo es
  solo imagen (portada y datos reales); su audio no se incluye.
- Hecho por [Daniel Mayoral](https://github.com/mayoraldaniel301).
