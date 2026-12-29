#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::App;
use rodaleve_core::{engine::Engine, games::Folders, hardware, monster::HIDDEN};
use std::{
    fs::File,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, WebviewWindowBuilder,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

/// De quantos em quantos segundos confere se o modo leve continua nos jogos fechados.
const CHECK_LIGHT: u32 = 30;
/// Depois que um jogo fecha, ele ainda grava os ajustes por um instante.
const AFTER_CLOSING: u32 = 4;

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

/// Abre a janela, ou traz para a frente a que já existe. Fechada, ela não gasta memória.
fn show(app: &AppHandle) {
    let app = app.clone();
    // No Windows, criar a janela dentro de um aviso trava o programa.
    thread::spawn(move || {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
            return;
        }
        let config = &app.config().app.windows[0];
        let built = WebviewWindowBuilder::from_config(&app, config).and_then(|w| w.build());
        if let Err(error) = built {
            tracing::error!("janela não abriu: {error}");
        }
    });
}

/// Ícone perto do relógio, para achar o RodaLeve com a janela fechada.
fn add_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "abrir", "Abrir RodaLeve", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "sair", "Sair e parar o vigia", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("RodaLeve")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "abrir" => show(app),
            _ => app.exit(0),
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app).map(drop)
}

/// O vigia, em uma linha própria até o programa sair.
fn watch(app: AppHandle, engine: Arc<Engine>) {
    thread::spawn(move || {
        let mut light_in = AFTER_CLOSING;
        loop {
            thread::sleep(Duration::from_secs(1));
            let round = catch_unwind(AssertUnwindSafe(|| {
                let tick = engine.watch();
                light_in = if tick.closed {
                    AFTER_CLOSING
                } else {
                    light_in.saturating_sub(1)
                };
                let mut changed = tick.changed;
                if light_in == 0 {
                    light_in = CHECK_LIGHT;
                    changed |= engine.keep_light();
                }
                changed
            }));
            match round {
                Ok(true) => {
                    let _ = app.emit("guard", ());
                }
                Ok(false) => {}
                // Um erro inesperado não pode deixar nada segurado.
                Err(_) => engine.guard().release(),
            }
        }
    });
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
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
            let engine = Arc::new(Engine::new(folders, data.join("jogos"), hardware::detect()));
            app.manage(App::new(Arc::clone(&engine), data));
            let hidden = std::env::args().any(|argument| argument == HIDDEN);
            if hidden && !engine.guard().is_on() {
                app.handle().exit(0);
                return Ok(());
            }
            if let Err(error) = add_tray(app) {
                // Sem o ícone, abrir o RodaLeve de novo mostra a janela.
                tracing::warn!("sem ícone perto do relógio: {error}");
            }
            watch(app.handle().clone(), engine);
            if !hidden {
                show(app.handle());
            }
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
            commands::guard,
            commands::set_guard,
            commands::set_auto_light,
            commands::choose_care,
            commands::mark_game,
            commands::open_link,
            commands::open_amd,
            commands::open_upscaler,
        ])
        .build(tauri::generate_context!())
        .expect("não foi possível abrir o RodaLeve");
    app.run(|app, event| match event {
        // A janela fechou. Com o vigia ligado, o programa continua perto do relógio.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if app.state::<App>().is_guarding() => api.prevent_exit(),
        RunEvent::Exit => app.state::<App>().release(),
        _ => {}
    });
}
