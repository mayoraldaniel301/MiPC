# MiPC en Android: instalador APK 📱

Sí, hay instalador de móvil: **`MiPC-Android.apk`**, descargable desde
GitHub como el `.exe` de Windows. No es un `.exe` (eso es solo Windows):
en Android el instalador es un `.apk`.

## Qué es (y qué no es)

Es una app nativa mínima (Java, sin librerías de terceros, código en
[`android/`](../android/)) que abre **tu** MiPC en un WebView endurecido:

1. La primera vez te pide tu URL privada de Tailscale
   (`https://tu-pc.tu-red.ts.net`, la que muestra MiPC en tu PC).
2. La guarda solo en tu móvil y carga ahí la misma app que sirve tu PC.
3. La contraseña y el 2FA te los sigue pidiendo tu PC, como en el navegador.

No contiene el servidor, ni tus archivos, ni ninguna cuenta en la nube.
Sin Tailscale en el móvil (misma cuenta que el PC) no llega a tu PC,
igual que la PWA.

## Seguridad del wrapper

- Solo acepta `https://…ts.net` (MagicDNS de Tailscale). Nada de HTTP,
  nada de otras webs dentro de la app.
- Enlaces externos → se abren en tu navegador, no dentro de MiPC.
- Error de certificado = carga cancelada. Nunca «continuar igualmente».
- Sin acceso a archivos locales, sin cookies de terceros, sin HTTP en claro,
  sin copia de seguridad de la sesión (`allowBackup=false`).
- Permisos: solo internet. Sin micrófono ni ubicación.
- Subir/descargar archivos de tu PC funciona (selector y Descargas).

**Límite honesto:** el control por voz usa la API de voz de Chrome, que el
WebView de Android no ofrece. En el APK todo lo demás funciona; para voz,
usa la PWA instalada desde Chrome. Las dos pueden convivir.

## Instalar

1. En el PC: MiPC funcionando + Tailscale (ver README).
2. En el móvil: Tailscale instalado y con la misma cuenta.
3. Descarga `MiPC-Android.apk` de la
   [última release](https://github.com/mayoraldaniel301/MiPC/releases/latest)
   y ábrelo. Android pedirá permitir instalar desde el navegador
   («instalar apps desconocidas»): es normal fuera de Play Store.
4. Abre MiPC, pega tu URL `https://…ts.net`, inicia sesión con
   contraseña + 2FA. Para cambiar la URL: botón ⚙ arriba a la derecha.

## Cómo se compila (GitHub Actions)

Workflow [`.github/workflows/android.yml`](../.github/workflows/android.yml),
independiente del de Windows:

- **Manual** (Actions → *Android APK* → *Run workflow*): genera el APK
  como artefacto descargable para probarlo antes de publicar.
- **Tag `v*`**: compila y adjunta `MiPC-Android.apk` (+ `.sha256`) a la
  release de esa versión, junto al instalador de Windows.
- Verifica firma (`apksigner verify`) y paquete (`aapt dump badging`)
  antes de subir nada; si falla, no se publica.

### Firma

- **Sin secretos** (por defecto): APK firmado con clave *debug*.
  Se instala directo desde GitHub sin problema; no sirve para Play Store
  y Android lo marca como instalación externa.
- **Con clave propia** (recomendado si se distribuye en serio): crea un
  keystore y guarda estos secretos en GitHub → Settings → Secrets:
  `ANDROID_KEYSTORE_BASE64` (el `.keystore` en base64),
  `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`.
  El workflow lo detecta y firma `assembleRelease` automáticamente.
  ⚠️ Si cambias de clave, Android no dejará actualizar la app instalada:
  guarda el keystore como oro.

## Verificar antes de anunciar (obligatorio)

1. Actions → *Android APK* en verde (manual o del tag).
2. Descarga el APK en un Android real, instálalo y abre MiPC.
3. Pega tu URL `.ts.net`, login con 2FA, y prueba: panel en directo,
   programar/cancelar un apagado, subir y descargar un archivo.
4. Prueba que una URL que no sea `.ts.net` es rechazada.

Hasta completar esto, el APK está **preparado, no anunciado**.
