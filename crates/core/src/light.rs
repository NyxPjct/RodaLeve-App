//! Instala o modo leve em um jogo e desfaz.

use crate::{
    edit::{self, Format, Text},
    games::{Folders, GameId, Level, SettingsFile},
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
pub enum LightError {
    #[error("Não achei as configurações deste jogo. Abra o jogo uma vez, feche e tente de novo.")]
    NeverOpened,
    #[error("O modo leve não está instalado neste jogo.")]
    NotApplied,
    #[error(
        "O arquivo {} está marcado como somente leitura. Desmarque essa opção nas propriedades dele e tente de novo.",
        .0.display()
    )]
    ReadOnly(PathBuf),
    #[error("Não consegui ler ou gravar {}: {error}", path.display())]
    File { path: PathBuf, error: io::Error },
}

type Result<T> = std::result::Result<T, LightError>;

/// O que foi feito em um jogo. Fica em um só arquivo, gravado antes de mexer no jogo.
#[derive(Serialize, Deserialize)]
struct Record {
    level: Level,
    files: Vec<FileRecord>,
}

#[derive(Serialize, Deserialize)]
struct FileRecord {
    path: PathBuf,
    /// Conteúdo antes do modo leve. `None`: o arquivo não existia.
    original: Option<Vec<u8>>,
    changed: Vec<u8>,
    items: Vec<Item>,
}

#[derive(Serialize, Deserialize)]
struct Item {
    section: String,
    key: String,
    old: Option<String>,
    new: String,
}

pub struct Light {
    folders: Folders,
    data: PathBuf,
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> LightError + '_ {
    move |error| LightError::File {
        path: path.to_owned(),
        error,
    }
}

/// `None` se o arquivo não existe.
fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(at(path)(error)),
    }
}

/// Grava ao lado e troca de uma vez, para nunca sobrar um arquivo pela metade.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".rodaleve");
    let beside = PathBuf::from(beside);
    fs::write(&beside, bytes)
        .and_then(|()| fs::rename(&beside, path))
        .map_err(|error| {
            let _ = fs::remove_file(&beside);
            at(path)(error)
        })
}

fn put(path: &Path, content: Option<&[u8]>) -> Result<()> {
    match content {
        Some(bytes) => write(path, bytes),
        None => match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(path)(error)),
            _ => Ok(()),
        },
    }
}

fn check_writable(path: &Path) -> Result<()> {
    match fs::metadata(path) {
        Ok(data) if data.permissions().readonly() => Err(LightError::ReadOnly(path.to_owned())),
        _ => Ok(()),
    }
}

impl FileRecord {
    /// Como o arquivo fica sem o modo leve, partindo do que está no disco.
    fn reverted(&self, now: Option<Vec<u8>>, format: Format) -> Option<Vec<u8>> {
        let now = now?;
        if now == self.changed || self.original.as_ref() == Some(&now) {
            return self.original.clone();
        }
        // O jogo ou a pessoa regravou o arquivo: volta só o que o modo leve mudou.
        let mut text = Text::from_bytes(&now);
        for item in &self.items {
            match &item.old {
                Some(old) => {
                    edit::set(&mut text.text, format, &item.section, &item.key, old);
                }
                None => edit::remove(&mut text.text, &item.section, &item.key),
            }
        }
        let emptied = self.original.is_none() && text.text.trim().is_empty();
        (!emptied).then(|| text.to_bytes())
    }
}

impl Light {
    pub fn new(folders: Folders, data: PathBuf) -> Self {
        Self { folders, data }
    }

    fn record_path(&self, game: GameId) -> PathBuf {
        let name = match game {
            GameId::GtaV => "gta-v",
            GameId::FiveM => "fivem",
            GameId::Hogwarts => "hogwarts",
        };
        self.data.join(format!("modo-leve-{name}.json"))
    }

    fn record(&self, game: GameId) -> Result<Option<Record>> {
        let path = self.record_path(game);
        let Some(bytes) = read(&path)? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| at(&path)(error.into()))
    }

    /// O jogo já foi aberto neste PC?
    pub fn is_found(&self, game: GameId) -> bool {
        game.files(&self.folders)
            .iter()
            .all(|file| !file.required || file.path.is_file())
    }

    pub fn level(&self, game: GameId) -> Result<Option<Level>> {
        Ok(self.record(game)?.map(|record| record.level))
    }

    /// O modo leve continua valendo, ou o jogo trocou as configurações?
    pub fn holds(&self, game: GameId) -> Result<bool> {
        let Some(record) = self.record(game)? else {
            return Ok(false);
        };
        for (file, settings) in record.files.iter().zip(game.files(&self.folders)) {
            let Some(now) = read(&file.path)? else {
                return Ok(false);
            };
            let text = Text::from_bytes(&now).text;
            let kept = |item: &Item| {
                edit::get(&text, settings.format, &item.section, &item.key)
                    .is_some_and(|value| same(&value, &item.new))
            };
            if !file.items.iter().all(kept) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Conteúdo de cada arquivo sem o modo leve.
    fn without_light(
        &self,
        record: Option<&Record>,
        files: &[SettingsFile],
    ) -> Result<Vec<Option<Vec<u8>>>> {
        files
            .iter()
            .map(|file| {
                let now = read(&file.path)?;
                let known = record.and_then(|r| r.files.iter().find(|f| f.path == file.path));
                Ok(match known {
                    Some(known) => known.reverted(now, file.format),
                    None => now,
                })
            })
            .collect()
    }

    pub fn apply(&self, game: GameId, level: Level, vram_gb: Option<u32>) -> Result<()> {
        let files = game.files(&self.folders);
        if !self.is_found(game) {
            return Err(LightError::NeverOpened);
        }
        for file in &files {
            check_writable(&file.path)?;
        }
        let previous = self.record(game)?;
        let originals = self.without_light(previous.as_ref(), &files)?;
        let mut texts: Vec<Text> = originals
            .iter()
            .map(|bytes| Text::from_bytes(bytes.as_deref().unwrap_or_default()))
            .collect();
        let current: Vec<&str> = texts.iter().map(|text| text.text.as_str()).collect();
        let tweaks = game.tweaks(level, vram_gb, &current);

        let mut items: Vec<Vec<Item>> = files.iter().map(|_| Vec::new()).collect();
        for tweak in tweaks {
            let file = &files[tweak.file];
            let text = &mut texts[tweak.file].text;
            let old = edit::get(text, file.format, tweak.section, tweak.key);
            // Nos arquivos que o jogo cria, item desconhecido não é inventado.
            if old.is_none() && file.required {
                continue;
            }
            let Some(new) = tweak.wanted(old.as_deref()) else {
                continue;
            };
            if file.required {
                edit::set(text, file.format, tweak.section, tweak.key, new);
            } else {
                edit::set_or_add(text, tweak.section, tweak.key, new);
            }
            items[tweak.file].push(Item {
                section: tweak.section.to_owned(),
                key: tweak.key.to_owned(),
                new: new.to_owned(),
                old,
            });
        }

        let record = Record {
            level,
            files: files
                .iter()
                .zip(originals)
                .zip(texts)
                .zip(items)
                .map(|(((file, original), text), items)| FileRecord {
                    path: file.path.clone(),
                    original,
                    changed: text.to_bytes(),
                    items,
                })
                .collect(),
        };
        let path = self.record_path(game);
        fs::create_dir_all(&self.data).map_err(at(&self.data))?;
        write(
            &path,
            &serde_json::to_vec(&record).map_err(|e| at(&path)(e.into()))?,
        )?;

        for (done, file) in record.files.iter().enumerate() {
            if let Err(error) = write(&file.path, &file.changed) {
                self.roll_back(game, &record.files[..done]);
                return Err(error);
            }
        }
        Ok(())
    }

    /// Uma gravação falhou: devolve os arquivos já trocados. Se nem isso der,
    /// o registro fica para a pessoa poder desfazer depois.
    fn roll_back(&self, game: GameId, written: &[FileRecord]) {
        let restored = written.iter().all(|file| {
            put(&file.path, file.original.as_deref())
                .inspect_err(|error| tracing::warn!("não voltou ao original: {error}"))
                .is_ok()
        });
        if restored {
            let _ = fs::remove_file(self.record_path(game));
        }
    }

    pub fn undo(&self, game: GameId) -> Result<()> {
        let record = self.record(game)?.ok_or(LightError::NotApplied)?;
        for file in &record.files {
            check_writable(&file.path)?;
        }
        let files = game.files(&self.folders);
        for (file, settings) in record.files.iter().zip(&files) {
            // Jogo desinstalado: não há o que devolver.
            let Some(now) = read(&file.path)? else {
                continue;
            };
            let reverted = file.reverted(Some(now.clone()), settings.format);
            if reverted.as_ref() != Some(&now) {
                put(&file.path, reverted.as_deref())?;
            }
        }
        let path = self.record_path(game);
        fs::remove_file(&path).map_err(at(&path))
    }
}

/// O jogo pode regravar `0.5` como `0.500000` ou `True` como `true`.
fn same(a: &str, b: &str) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() < 1e-6,
        _ => a.eq_ignore_ascii_case(b),
    }
}
