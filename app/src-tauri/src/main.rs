#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::App;
use rodaleve_core::{engine::Engine, games::Folders, hardware};
use std::{fs::File, path::Path, sync::Mutex};
use tauri::Manager;

/// Só o diário da última vez que o app abriu, para ajudar a achar problemas.
fn start_log(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    if let Ok(file) = File::create(dir.join("rodaleve.log")) {
        let _ = tracing_subscriber::fmt()
            .with_env_filter("warn,rodaleve=info")
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .try_init();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let path = app.path();
            let data = path.app_local_data_dir()?;
            start_log(&data);
            // Pergunta ao Windows onde estão, porque Documentos pode estar no OneDrive.
            let folders = Folders {
                // Sem ela, só o GTA V fica de fora.
                documents: path.document_dir().or_else(|_| path.home_dir())?,
                roaming: path.config_dir()?,
                local: path.local_data_dir()?,
            };
            let engine = Engine::new(folders, data.join("jogos"), hardware::detect());
            app.manage(App::new(engine, data));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::view,
            commands::install,
            commands::undo,
            commands::measure,
            commands::exam,
            commands::monster,
            commands::turn_on,
            commands::turn_off,
            commands::open_link,
            commands::open_upscaler,
        ])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir a janela");
}
