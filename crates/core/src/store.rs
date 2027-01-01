//! Os ajustes do SmoothVoicer, em arquivos dele.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
#[error("Não consegui ler ou gravar {}: {error}", path.display())]
pub struct StoreError {
    path: PathBuf,
    error: io::Error,
}

impl StoreError {
    /// O arquivo e o aviso do Windows.
    pub(crate) fn detail(&self) -> String {
        format!("{}: {}", self.path.display(), self.error)
    }
}

/// Grava ao lado e troca de uma vez, para nunca sobrar um arquivo pela metade.
pub(crate) fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    let beside = path.with_extension("novo");
    let save = || {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = fs::File::create(&beside)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        // Sem isto, uma queda de luz pode deixar o arquivo trocado e vazio.
        file.sync_all()?;
        drop(file);
        fs::rename(&beside, path)
    };
    save().map_err(|error| {
        let _ = fs::remove_file(&beside);
        StoreError {
            path: path.to_owned(),
            error,
        }
    })
}

/// `None`: não existe ou está estragado. Um arquivo estragado não pode impedir o resto: começa de novo.
pub(crate) fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!("{}: {error}", path.display());
            return None;
        }
    };
    serde_json::from_slice(&bytes)
        .inspect_err(|error| tracing::warn!("{}: {error}", path.display()))
        .ok()
}
