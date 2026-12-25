# MiPC Escritorio (bandeja del sistema)

App de escritorio en Rust con Tauri 2: vive en la bandeja del sistema de
Windows, arranca el servidor MiPC y abre el panel en una ventana propia.
La interfaz es la misma PWA premium (vista de escritorio con barra lateral).

## Estado honesto

Preparada pero **sin compilar todavía**: el entorno de desarrollo (Linux,
sin WebKitGTK ni toolchain de Windows) no puede compilarla. Se compila en
el PC Windows de Daniel con:

```powershell
cd desktop
npm install
npm run tauri build
```

Requisitos: Rust, Node y las herramientas de compilación de Visual Studio
(Tauri las pide en Windows). Hasta probarla allí, la forma soportada de
usar MiPC es el servidor Rust + PWA por Tailscale.
