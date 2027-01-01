#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod keys;

use commands::App;
use smoothvoicer_core::{
    before,
    program::{self, HIDDEN, NAME, RESCUE, UNDO},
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
    AppHandle, Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

/// Espera antes de tentar de novo desfazer o que uma versão antiga deixou no PC.
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// Abre um segundo programa, pequeno, que devolve o microfone se este aqui cair.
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
    // O diário de quando o programa tinha outro nome.
    let _ = std::fs::remove_file(dir.join("rodaleve.log"));
    if let Ok(file) = File::create(dir.join("smoothvoicer.log")) {
        let _ = tracing_subscriber::fmt()
            .with_env_filter("warn,smoothvoicer_core=info,SmoothVoicer=info")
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

/// Ícone perto do relógio, para achar o programa com a janela fechada.
fn add_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "abrir", "Abrir SmoothVoicer", true, None::<&str>)?;
    let quit = MenuItem::with_id(
        app,
        "sair",
        "Sair e voltar à voz de verdade",
        true,
        None::<&str>,
    )?;
    let mut tray = TrayIconBuilder::new()
        .tooltip(NAME)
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

/// Uma versão antiga pode ter deixado algo mudado no PC, como com um jogo aberto na hora de trocar.
fn finish_the_past(data: PathBuf) {
    thread::spawn(move || {
        while !before::finish(&data) {
            thread::sleep(AGAIN);
        }
    });
}

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_some_and(|first| first == RESCUE) {
        let parent = arguments.next().and_then(|id| id.to_str()?.parse().ok());
        if let (Some(parent), Some(data)) = (parent, arguments.next()) {
            program::wait_for(parent);
            voice::rescue(Box::new(voice::Windows::new()), Path::new(&data));
        }
        return;
    }
    let undo = std::env::args().any(|argument| argument == UNDO);
    let mut builder = tauri::Builder::default().plugin(keys::plugin());
    // Desfazer não pode ser entregue a um SmoothVoicer já aberto, que só mostraria a janela.
    if !undo {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            // O Windows pode tentar abrir o programa quando ele já está aberto.
            if !arguments.iter().any(|argument| argument == HIDDEN) {
                show(app);
            }
        }));
    }
    let app = builder
        .setup(move |app| {
            let data = app.path().app_local_data_dir()?;
            start_log(&data);
            let voice = Arc::new(Voice::new(Box::new(voice::Windows::new()), &data));
            if undo {
                let given = voice.set_on(false);
                if let Err(error) = &given {
                    tracing::warn!("{error}");
                }
                let done = before::finish(&data) && given.is_ok();
                std::process::exit(i32::from(!done));
            }
            // O instalador desta versão já fez o trabalho dele. Se ainda estiver aberto, fica para a próxima.
            let _ = std::fs::remove_dir_all(data.join(commands::UPDATE));
            finish_the_past(data.clone());
            app.manage(App::new(Arc::clone(&voice), data.clone()));
            let hidden = std::env::args().any(|argument| argument == HIDDEN);
            if hidden && !app.state::<App>().is_needed() {
                app.handle().exit(0);
                return Ok(());
            }
            if let Err(error) = add_tray(app) {
                // Sem o ícone, abrir o programa de novo mostra a janela.
                tracing::warn!("sem ícone perto do relógio: {error}");
            }
            voice.keep_startup();
            start_rescuer(&data);
            keys::listen(app.handle(), &voice);
            watch_voice(app.handle().clone(), voice);
            // Desligar o PC, ou instalar outra versão, fecha o programa sem avisar, e o microfone tem que
            // voltar antes.
            let handle = app.handle().clone();
            session::on_end(move || {
                handle.state::<App>().voice().close();
                handle.exit(0);
            });
            if !hidden {
                show(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::voice,
            commands::level,
            commands::set_voice,
            commands::choose_voice,
            commands::set_tone,
            commands::set_favorite,
            commands::set_clean,
            commands::choose_mic,
            commands::hear_voice,
            commands::recipe,
            commands::try_voice,
            commands::keep_voice,
            commands::forget_voice,
            commands::record_phrase,
            commands::play_phrase,
            commands::stop_phrase,
            commands::read_keys,
            commands::set_key,
            commands::install_cable,
            commands::remove_cable,
            commands::open_link,
            commands::version,
            commands::find_update,
            commands::update,
        ])
        .build(tauri::generate_context!())
        .expect("não foi possível abrir o SmoothVoicer");
    app.run(|app, event| match event {
        // A janela fechou, mas ainda há trabalho: o programa continua perto do relógio.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if app.state::<App>().is_needed() => api.prevent_exit(),
        // Ela pode ter fechado enquanto lia um atalho.
        RunEvent::WindowEvent {
            event: WindowEvent::Destroyed,
            ..
        } => {
            let app = app.clone();
            thread::spawn(move || keys::listen(&app, app.state::<App>().voice()));
        }
        RunEvent::Exit => app.state::<App>().voice().close(),
        _ => {}
    });
}
