# Seguridad de MiPC

MiPC controla tu PC: trátalo como una llave de casa.

- Solo escucha en `127.0.0.1`. El acceso remoto va por Tailscale Serve (red privada, HTTPS). **Nunca** uses Tailscale Funnel ni abras puertos para MiPC.
- Primera instalación: código de un solo uso visible solo en la ventana del PC.
- Contraseña con argon2id + 2FA TOTP obligatorio, bloqueo tras 5 fallos, códigos TOTP no reutilizables.
- `mipc-config.json` contiene el secreto 2FA: no lo compartas ni lo subas a GitHub (está en `.gitignore`).
- Los programas que añadas se ejecutan en tu PC con tu usuario: añade solo programas de confianza.
- Si pierdes el móvil: entra desde otro dispositivo y pulsa «Cerrar todas las sesiones», o borra `mipc-config.json` y repite la instalación.

¿Un fallo de seguridad? Abre un issue sin detalles explotables o contacta con el autor por GitHub.
