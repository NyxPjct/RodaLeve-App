//! O nome do programa no Windows e como ele abre.

use serde::{Deserialize, Serialize};

/// A língua da tela e do ícone perto do relógio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "pt")]
    Portuguese,
    #[serde(rename = "en")]
    English,
}

impl Language {
    /// Para o número que o Windows dá a uma língua. Quem não lê português tem mais chance com o inglês.
    pub fn of(id: u16) -> Self {
        /// A parte do número que não diz o país.
        const LANGUAGE: u16 = 0x3ff;
        const PORTUGUESE: u16 = 0x16;
        if id & LANGUAGE == PORTUGUESE {
            Self::Portuguese
        } else {
            Self::English
        }
    }

    #[cfg(windows)]
    pub(crate) fn of_windows() -> Self {
        // SAFETY: só lê a língua em que o Windows mostra os menus.
        Self::of(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
    }
}

/// O nome que a pessoa vê.
pub const NAME: &str = "SmoothVoicer";
/// Abre sem janela, só com o ícone perto do relógio. É como o Windows abre o programa ao ligar.
pub const HIDDEN: &str = "--quieto";
/// Um segundo programa, pequeno, que devolve o microfone se o primeiro cair.
pub const RESCUE: &str = "--devolve";
/// Devolve o microfone e sai. O desinstalador usa.
pub const UNDO: &str = "--desfaz";

/// Liga ou tira este programa do que abre com o Windows.
#[cfg(windows)]
pub(crate) fn start_with_windows(on: bool) -> std::io::Result<()> {
    use windows_registry::CURRENT_USER;
    /// Um HRESULT com o código do Windows dentro, que a biblioteca padrão não reconhece.
    const NOT_FOUND: i32 = 0x8007_0002_u32 as i32;

    let run = CURRENT_USER.create(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if on {
        let program = std::env::current_exe()?;
        return Ok(run.set_string(NAME, format!("\"{}\" {HIDDEN}", program.display()))?);
    }
    match run.remove_value(NAME) {
        Err(error) if error.code().0 != NOT_FOUND => Err(error.into()),
        _ => Ok(()),
    }
}

/// Espera um programa fechar. Volta na hora se ele já fechou.
#[cfg(windows)]
pub fn wait_for(id: u32) {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };
    // SAFETY: o programa é aberto com permissão para esperar por ele, e fechado uma vez.
    unsafe {
        if let Ok(program) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) {
            WaitForSingleObject(program, INFINITE);
            let _ = CloseHandle(program);
        }
    }
}

#[cfg(not(windows))]
pub fn wait_for(_: u32) {}
