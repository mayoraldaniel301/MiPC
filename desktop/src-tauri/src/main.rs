// MiPC Escritorio: bandeja del sistema + ventana con el panel local.
// Arranca el servidor MiPC (mipc.exe junto a este ejecutable) si no corre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager,
};

fn main() {
    // Servidor MiPC en segundo plano (si ya corre, el segundo saldrá solo
    // porque el puerto 18081 estará ocupado).
    tauri::Builder::default()
        .setup(|app| {
            // Servidor MiPC empaquetado como recurso junto a la app.
            let mut candidates = Vec::new();
            if let Ok(res) = app.path().resource_dir() { candidates.push(res.join("mipc.exe")); }
            if let Ok(exe) = std::env::current_exe() { if let Some(d)=exe.parent(){ candidates.push(d.join("mipc.exe")); } }
            for exe in candidates { if exe.exists() {
                let mut cmd = std::process::Command::new(&exe);
                if let Some(d)=exe.parent(){ cmd.current_dir(d); }
                let _ = cmd.spawn(); break;
            } }

            let open = MenuItem::with_id(app, "open", "Abrir MiPC", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("MiPC — tu PC en tu bolsillo")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al arrancar MiPC Escritorio");
}
