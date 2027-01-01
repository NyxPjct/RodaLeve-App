//! O ícone perto do relógio, para achar o programa com a janela fechada.

use crate::show;
use smoothvoicer_core::program::{Language, NAME};
use tauri::{
    AppHandle, Wry,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

const ID: &str = "principal";
const OPEN: &str = "abrir";
const QUIT: &str = "sair";

fn menu(app: &AppHandle, language: Language) -> tauri::Result<Menu<Wry>> {
    let (open, quit) = match language {
        Language::Portuguese => ("Abrir SmoothVoicer", "Sair e voltar à voz de verdade"),
        Language::English => ("Open SmoothVoicer", "Quit and go back to your real voice"),
    };
    let open = MenuItem::with_id(app, OPEN, open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

pub fn add(app: &AppHandle, language: Language) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip(NAME)
        .menu(&menu(app, language)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => show(app),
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

/// Passa o menu para outra língua.
pub fn speak(app: &AppHandle, language: Language) {
    let Some(tray) = app.tray_by_id(ID) else {
        return;
    };
    let changed = menu(app, language).and_then(|menu| tray.set_menu(Some(menu)));
    if let Err(error) = changed {
        tracing::warn!("o menu perto do relógio: {error}");
    }
}
