# MiPC — Tu PC, en tu bolsillo

**Apaga tu PC desde la cama** 😴 — y enciéndelo, libera RAM, abre
programas y mira tus archivos, todo desde el móvil. Gratis y privado:
sin abrir puertos y sin nube.

<div align="center">

[![Vídeo de MiPC](assets/promo-cixo.gif)](assets/promo-cixo.mp4)

▶️ [Ver el vídeo completo (33 s)](assets/promo-cixo.mp4)

[![Release](https://img.shields.io/github/v/release/mayoraldaniel301/MiPC)](https://github.com/mayoraldaniel301/MiPC/releases/latest)
[![Estrellas](https://img.shields.io/github/stars/mayoraldaniel301/MiPC?style=social)](https://github.com/mayoraldaniel301/MiPC/stargazers)
[![Licencia MIT](https://img.shields.io/badge/licencia-MIT-green)](LICENSE)

</div>

## 📥 Descargar

Todo está en la [**última release**](https://github.com/mayoraldaniel301/MiPC/releases/latest):

| Archivo | Para qué |
|---|---|
| `MiPC-windows-x64.zip` | **El PC (Windows).** Esto es lo que descargas primero. |
| `MiPC-Android.apk` | **El móvil (Android).** La app para controlarlo. |
| `mipc.exe` | Solo el programa suelto. No lo necesitas si bajas el ZIP. |

> En Windows el instalador es `.exe`/ZIP; en Android es `.apk`. No hay
> `.exe` para el móvil.

## 🚀 Cómo se usa (5 minutos, una sola vez)

Necesitas 3 cosas: tu PC Windows, tu móvil Android y **Tailscale**
(gratis), que conecta los dos de forma privada.

### Paso 1 — Tailscale en los dos sitios

1. En el PC: instala [Tailscale para Windows](https://tailscale.com/download/windows) y entra con tu cuenta.
2. En el móvil: instala Tailscale desde Play Store y entra con **la misma cuenta**.
3. Déjalo encendido en los dos.

### Paso 2 — MiPC en el PC

1. Descarga `MiPC-windows-x64.zip` de la [última release](https://github.com/mayoraldaniel301/MiPC/releases/latest).
2. Descomprímelo en una carpeta, por ejemplo `C:\MiPC`.
3. Doble clic en **`iniciar-mipc.bat`**.
4. Se abre una ventana negra. Ahí salen dos cosas importantes:
   - tu **dirección privada**, algo como `https://tu-pc.tu-red.ts.net`
   - tu **código de instalación** (solo la primera vez)
5. **Deja esa ventana abierta.** Si la cierras, MiPC se apaga.

### Paso 3 — La app en el móvil

1. Descarga `MiPC-Android.apk` de la misma release y ábrelo.
2. Android pedirá permiso para instalar apps de fuera de Play Store:
   acéptalo (es normal, MiPC no está en la tienda).
3. Abre MiPC y pega tu dirección `https://…ts.net` del paso 2.
4. Escribe el **código de instalación** y crea tu contraseña. Ya está:
   entras solo con la contraseña.

El doble factor (2FA) es **opcional**: si lo quieres, actívalo en
Ajustes → «Doble factor (2FA)» con tu app de autenticación.

A partir de ahora: abres la app, contraseña, y controlas tu PC desde
donde estés — en casa o fuera.

> ¿Sin APK? También funciona en el navegador del móvil: abre tu
> dirección `https://…ts.net` en Chrome y toca «Instalar app» /
> «Añadir a pantalla de inicio». Queda como una app más (y ahí sí
> funciona el control por voz).

## ❓ Si algo falla

- **La app no carga / no encuentra el PC** → revisa que Tailscale esté
  encendido en el PC **y** en el móvil, con la misma cuenta.
- **«No encuentro mipc.exe» o pantalla en blanco** → descargaste solo el
  `.exe` suelto. Baja el **ZIP** completo y descomprímelo entero.
- **Cerré la ventana negra** → vuelve a abrir `iniciar-mipc.bat`. Tu
  contraseña y tus datos se quedan guardados.
- **Quiero cambiar la dirección en la app** → botón ⚙ arriba a la derecha.
- **Encender el PC apagado** → funciona con Wake on LAN si tu placa lo
  permite (activarlo en la BIOS y en Windows); el paquete lo envía otro
  equipo encendido de tu red de casa.

## ✨ Qué puedes hacer

- ⏻ **Energía**: apagar, reiniciar, suspender y bloquear, con
  temporizador (hasta 24 h), cuenta atrás y botón de cancelar. Wake on LAN.
- 📊 **En directo**: CPU, RAM, discos, procesos y captura de pantalla.
- 🧹 **Liberar RAM** sin cerrar tus programas.
- 📁 **Archivos**: buscar, descargar y subir desde el móvil.
- 🚀 **Programas**: abrir Spotify, Discord, Chrome… con un toque.
- 🔊 Volumen, música y brillo · 📋 portapapeles compartido ·
  🔗 abrir enlaces en el PC · 🔔 notificaciones al PC.
- 🎙️ **Control por voz** en español (en la versión de navegador):
  «apaga en 30 minutos», «libera RAM», «modo cine».
- 💬 **Discord en un toque**: manda el estado y una captura de tu PC a
  tu servidor. 🌙 Rutinas «a dormir», modo juego y modo cine.
- 🔒 **Seguro**: solo funciona dentro de tu red privada de Tailscale,
  con contraseña (y 2FA opcional si lo activas). Nada se expone a
  internet y no hay que abrir ningún puerto.

## 📸 Capturas

| Panel | Energía |
|---|---|
| ![Panel de MiPC en el móvil](demo/movil-panel.png) | ![Energía de MiPC en el móvil](demo/movil-energia.png) |

![MiPC en el escritorio](demo/escritorio-panel.png)

## 🛠️ Para programadores

Rust (axum) + PWA en React/TypeScript. El servidor solo escucha en
`127.0.0.1:18081`; el acceso desde el móvil va por Tailscale Serve
(HTTPS privado). La app Android es un WebView mínimo en
[`android/`](android/) que solo acepta tu dirección `.ts.net`
([detalle](docs/ANDROID-APK.md)).

```powershell
cd frontend; npm install; npm run build; cd ..
cargo run --release
# en otra terminal:
tailscale serve --bg 18081
```

**Estado honesto:** probado en Linux (tests, login con 2FA, archivos,
apagado programado y cancelado) y compilado para Windows en GitHub
Actions. El apagado/encendido real en un Windows doméstico aún está en
verificación.

## 🎵 Créditos

- Música del vídeo: **«Digital Lemonade» — Kevin MacLeod**
  ([incompetech.com](https://incompetech.com)), licencia
  [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).
- La canción «AIRE» de Lucho RK se ve en Spotify dentro del vídeo solo
  como imagen; su audio no se incluye.
- Hecho por [Daniel Mayoral](https://github.com/mayoraldaniel301).
  ¿Te sirve? Dale una ⭐

Licencia [MIT](LICENSE).
