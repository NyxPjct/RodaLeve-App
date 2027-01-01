//! Os atalhos de teclado, que valem com o jogo na frente.

use crate::commands::App;
use smoothvoicer_core::voice::{NEXT, TOGGLE, Voice, VoiceError};
use std::{sync::Arc, thread};
use tauri::{AppHandle, Emitter, Manager, Wry, plugin::TauriPlugin};
use tauri_plugin_global_shortcut::{
    Builder, Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let (app, key) = (app.clone(), shortcut.into_string());
            // Ligar pode levar um instante, e esta é a linha da tela.
            thread::spawn(move || {
                let voice = Arc::clone(app.state::<App>().voice());
                if let Err(error) = press(&voice, &key) {
                    tracing::warn!("atalho {key}: {error}");
                }
                let _ = app.emit("voice", ());
            });
        })
        .build()
}

fn press(voice: &Voice, key: &str) -> Result<(), VoiceError> {
    let keys = voice.keys();
    let Some((what, _)) = keys.iter().find(|(_, other)| *other == key) else {
        return Ok(());
    };
    match what.as_str() {
        TOGGLE => voice.set_on(!voice.is_on()),
        NEXT => voice.choose_next(),
        id => voice.choose(id),
    }
}

/// Passa a ouvir exatamente os atalhos guardados. Devolve os que outro programa já usa.
pub fn listen(app: &AppHandle, voice: &Voice) -> Vec<String> {
    let all = app.global_shortcut();
    hush(app);
    let mut taken = Vec::new();
    for key in voice.keys().into_values() {
        if let Err(error) = all.register(key.as_str()) {
            tracing::warn!("atalho {key}: {error}");
            taken.push(key);
        }
    }
    taken
}

/// Para de ouvir, para a pessoa poder apertar na tela uma combinação que já vale.
pub fn hush(app: &AppHandle) {
    if let Err(error) = app.global_shortcut().unregister_all() {
        tracing::warn!("atalhos: {error}");
    }
}

/// Confere uma combinação e a escreve sempre do mesmo jeito.
pub fn check(key: &str) -> Result<String, String> {
    let key: Shortcut = key
        .parse()
        .map_err(|_| "Essa tecla não serve para atalho.".to_owned())?;
    // Sozinha, uma tecla de letra deixaria de escrever no PC inteiro.
    let name = key.key.to_string();
    let apart = name.starts_with("Numpad")
        || name
            .strip_prefix('F')
            .is_some_and(|n| n.parse::<u8>().is_ok())
        || [Code::Pause, Code::ScrollLock, Code::Insert].contains(&key.key);
    if !apart && (key.mods - Modifiers::SHIFT).is_empty() {
        return Err("Junte essa tecla com Ctrl ou Alt.".to_owned());
    }
    let common = [
        Code::KeyA,
        Code::KeyC,
        Code::KeyS,
        Code::KeyV,
        Code::KeyX,
        Code::KeyZ,
    ];
    if key.mods == Modifiers::CONTROL && common.contains(&key.key) {
        return Err("O Windows já usa essa combinação para copiar, colar e salvar.".to_owned());
    }
    Ok(key.into_string())
}

#[cfg(test)]
mod tests {
    use super::check;

    #[test]
    fn a_shortcut_cannot_steal_a_common_key() {
        for bad in [
            "KeyV",
            "Shift+KeyV",
            "Control+KeyC",
            "Space",
            "",
            "Control",
            "xyz",
        ] {
            assert!(check(bad).is_err(), "{bad}");
        }
        for good in [
            "F9",
            "Numpad1",
            "Control+Shift+KeyV",
            "Alt+Digit1",
            "Shift+F2",
            "Pause",
        ] {
            assert!(check(good).is_ok(), "{good}");
        }
        // A mesma combinação, em outra ordem, é a mesma.
        assert_eq!(check("Shift+Control+KeyB"), check("Control+Shift+KeyB"));
        // E o que foi guardado continua valendo.
        let saved = check("Control+Shift+KeyB").unwrap();
        assert_eq!(check(&saved), Ok(saved));
    }
}
