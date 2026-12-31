#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::App;
use rodaleve_core::{
    engine::Engine,
    games::Folders,
    guard::{self, RESCUE},
    hardware,
    monster::HIDDEN,
    session,
    voice::{self, Voice},
};
use std::{
    fs::File,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::Command,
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

/// Quantos segundos com o jogo na frente até a janela sair da memória. Ela é uma página da web, então
/// aberta atrás do jogo ela disputa memória e placa de vídeo com ele.
const CLOSE_WINDOW: u64 = 10;

/// Volta tudo ao que era e sai. O desinstalador usa.
const UNDO: &str = "--desfaz";

/// Abre um segundo programa, pequeno, que solta o que o vigia segura se este aqui cair.
fn start_rescuer(data: &Path) {
    let started = std::env::current_exe().and_then(|program| {
        Command::new(program)
            .arg(RESCUE)
            .arg(std::process::id().to_string())
            .arg(data)
            .spawn()
    });
    if let Err(error) = started {
        tracing::warn!("sem o segundo programa: {error}");
    }
}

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
        let note = || {
            if let Some(state) = app.try_state::<App>() {
                state.note_shown();
            }
        };
        note();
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
        // Em um PC lento, abrir já gasta alguns segundos.
        note();
    });
}

/// Tira a janela da memória. O vigia continua, e o ícone perto do relógio abre de novo.
fn close_window(app: &AppHandle) {
    for window in app.webview_windows().values() {
        if let Err(error) = window.destroy() {
            tracing::warn!("janela não fechou: {error}");
        }
    }
}

/// Ícone perto do relógio, para achar o Smoth RunVoice com a janela fechada.
fn add_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "abrir", "Abrir Smoth RunVoice", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "sair", "Sair e parar o vigia", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Smoth RunVoice")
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
                    // Lê o disco, e com um jogo aberto não haveria o que mudar.
                    if !engine.guard().is_playing() {
                        changed |= engine.keep_light();
                    }
                }
                let playing = engine.guard().in_game_for();
                if playing.is_some_and(|seconds| seconds >= CLOSE_WINDOW)
                    && app
                        .state::<App>()
                        .is_idle(Duration::from_secs(CLOSE_WINDOW))
                {
                    close_window(&app);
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

/// O modificador de voz. A voz mesmo passa em outra linha, que esta só abre e fecha.
fn watch_voice(app: AppHandle, voice: Arc<Voice>) {
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(500));
            if catch_unwind(AssertUnwindSafe(|| voice.tick())).unwrap_or_default() {
                let _ = app.emit("voice", ());
            }
        }
    });
}

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_some_and(|first| first == RESCUE) {
        let parent = arguments.next().and_then(|id| id.to_str()?.parse().ok());
        if let (Some(parent), Some(data)) = (parent, arguments.next()) {
            let data = PathBuf::from(data);
            guard::rescue(parent, data.clone());
            voice::rescue(Box::new(voice::Windows::new()), data);
        }
        return;
    }
    let undo = std::env::args().any(|argument| argument == UNDO);
    let mut builder = tauri::Builder::default();
    // Desfazer não pode ser entregue a um Smoth RunVoice já aberto, que só mostraria a janela.
    if !undo {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            // O Windows pode tentar abrir o vigia com o Smoth RunVoice já aberto.
            if !arguments.iter().any(|argument| argument == HIDDEN) {
                show(app);
            }
        }));
    }
    let app = builder
        .setup(move |app| {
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
            let records = data.join("jogos");
            let engine = Arc::new(Engine::new(folders, records.clone(), hardware::detect()));
            let voice = Arc::new(Voice::new(Box::new(voice::Windows::new()), records.clone()));
            if undo {
                let mut problems = engine
                    .turn_off()
                    .unwrap_or_else(|error| vec![error.to_string()]);
                problems.extend(voice.set_on(false).err().map(|error| error.to_string()));
                for problem in &problems {
                    tracing::warn!("{problem}");
                }
                std::process::exit(i32::from(!problems.is_empty()));
            }
            engine.retire();
            // O instalador desta versão já fez o trabalho dele. Se ainda estiver aberto, fica para a próxima.
            let _ = std::fs::remove_dir_all(data.join(commands::UPDATE));
            app.manage(App::new(Arc::clone(&engine), Arc::clone(&voice), data));
            let hidden = std::env::args().any(|argument| argument == HIDDEN);
            if hidden && !app.state::<App>().is_needed() {
                app.handle().exit(0);
                return Ok(());
            }
            if let Err(error) = add_tray(app) {
                // Sem o ícone, abrir o Smoth RunVoice de novo mostra a janela.
                tracing::warn!("sem ícone perto do relógio: {error}");
            }
            engine.keep_startup();
            voice.keep_startup();
            start_rescuer(&records);
            watch(app.handle().clone(), engine);
            watch_voice(app.handle().clone(), voice);
            // Desligar o PC, ou instalar outra versão, fecha o programa sem avisar, e o microfone tem que
            // voltar antes.
            let handle = app.handle().clone();
            session::on_end(move || {
                handle.state::<App>().close();
                handle.exit(0);
            });
            if !hidden {
                show(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::view,
            commands::exam,
            commands::monster,
            commands::turn_on,
            commands::turn_off,
            commands::guard,
            commands::set_guard,
            commands::set_auto_light,
            commands::choose_care,
            commands::mark_game,
            commands::voice,
            commands::set_voice,
            commands::choose_voice,
            commands::choose_mic,
            commands::hear_voice,
            commands::install_cable,
            commands::remove_cable,
            commands::open_link,
            commands::open_amd,
            commands::version,
            commands::find_update,
            commands::update,
        ])
        .build(tauri::generate_context!())
        .expect("não foi possível abrir o Smoth RunVoice");
    app.run(|app, event| match event {
        // A janela fechou, mas ainda há trabalho: o programa continua perto do relógio.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if app.state::<App>().is_needed() => api.prevent_exit(),
        RunEvent::Exit => app.state::<App>().close(),
        _ => {}
    });
}
