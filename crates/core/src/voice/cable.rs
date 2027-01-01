//! O microfone virtual: o VB-CABLE, da VB-Audio, baixado do site dela e instalado pelo instalador dela.
//! É grátis e vive de doações: www.vb-cable.com.

use crate::download::{self, DownloadError, Package};
use std::{
    io,
    path::{Path, PathBuf},
};

/// A página da VB-Audio, para quem quiser baixar por lá ou doar.
pub const PAGE: &str = "https://www.vb-cable.com";

fn package() -> Package {
    Package {
        url: "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip".to_owned(),
        sha256: "bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90".to_owned(),
        exe: "VBCABLE_Setup_x64.exe".to_owned(),
        zipped: true,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CableError {
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error("Sem a sua permissão, o Windows não deixa mexer no microfone virtual.")]
    Denied,
    #[error("O instalador da VB-Audio não abriu.")]
    Closed,
    #[error("O instalador da VB-Audio demorou demais.")]
    Slow,
    #[error("O instalador da VB-Audio não funcionou: {0}")]
    Failed(#[from] io::Error),
}

/// Baixa de novo a cada vez, porque vai rodar como administrador: um arquivo guardado podia ter sido trocado.
pub async fn download(
    folder: &Path,
    progress: impl Fn(u64, Option<u64>),
) -> Result<PathBuf, CableError> {
    Ok(download::ensure(&package(), folder, progress).await?)
}

/// Abre o instalador da VB-Audio pedindo a permissão do Windows e espera ele terminar.
pub fn install(setup: &Path) -> Result<(), CableError> {
    run_as_admin(setup, "-i -h")
}

/// Tira o microfone virtual do PC, com o mesmo programa.
pub fn remove(setup: &Path) -> Result<(), CableError> {
    run_as_admin(setup, "-u -h")
}

#[cfg(not(windows))]
fn run_as_admin(_: &Path, _: &str) -> Result<(), CableError> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

#[cfg(windows)]
fn run_as_admin(exe: &Path, arguments: &str) -> Result<(), CableError> {
    use windows::{
        Win32::{
            Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0},
            System::Threading::WaitForSingleObject,
            UI::{
                Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
                WindowsAndMessaging::SW_HIDE,
            },
        },
        core::{HSTRING, PCWSTR, w},
    };
    /// O Windows ainda pergunta se confia na VB-Audio, e a pessoa pode demorar.
    const LIMIT: u32 = 10 * 60 * 1000;

    let folder = HSTRING::from(exe.parent().unwrap_or(exe));
    let (exe, arguments) = (HSTRING::from(exe), HSTRING::from(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: os textos vivem até o fim da função, e o processo é fechado no fim.
    unsafe {
        ShellExecuteExW(&mut info).map_err(|error| {
            if error.code() == ERROR_CANCELLED.to_hresult() {
                CableError::Denied
            } else {
                CableError::Failed(error.into())
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err(CableError::Closed);
        }
        let ended = WaitForSingleObject(info.hProcess, LIMIT);
        let _ = CloseHandle(info.hProcess);
        if ended != WAIT_OBJECT_0 {
            return Err(CableError::Slow);
        }
    }
    Ok(())
}
