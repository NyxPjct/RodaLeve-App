//! Instala o modo leve em um jogo e desfaz.

use crate::{
    aim::Tune,
    edit::{self, Format, Text},
    games::{Folders, GameId, Kind, Level, RETIRED, SettingsFile},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
pub enum LightError {
    #[error("Não achei as configurações deste jogo. Abra o jogo uma vez, feche e tente de novo.")]
    NeverOpened,
    #[error("O modo leve não está instalado neste jogo.")]
    NotApplied,
    #[error("Não achei nada para aliviar: o jogo já está tão leve quanto este nível.")]
    NothingToChange,
    #[error(
        "Não achei o arquivo de configurações deste jogo. O original continua guardado. Abra o jogo uma vez, feche e tente de novo."
    )]
    FileGone,
    #[error(
        "O registro deste jogo estragou, então não mexi em nada. O arquivo original está guardado em {}.",
        .0.display()
    )]
    BrokenRecord(PathBuf),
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
    #[serde(flatten)]
    tune: Tune,
    /// Na ordem de [`GameId::files`]. Sem caminhos, porque a pasta pode mudar de lugar.
    files: Vec<FileRecord>,
}

impl Record {
    /// O registro de cada arquivo de agora. `None`: o arquivo apareceu depois do modo leve.
    fn matching<'a>(
        &'a self,
        files: &'a [SettingsFile],
    ) -> impl Iterator<Item = Option<&'a FileRecord>> {
        let mut shared = self.files.iter().filter(|file| file.account.is_empty());
        files.iter().map(move |now| match now.account.as_str() {
            "" => shared.next(),
            account => self.files.iter().find(|file| file.account == account),
        })
    }
}

#[derive(Serialize, Deserialize)]
struct FileRecord {
    /// A conta dona do arquivo, como em [`SettingsFile::account`]. Uma pode aparecer ou sumir depois.
    #[serde(default)]
    account: String,
    /// Conteúdo antes do modo leve. `None`: o arquivo não existia.
    original: Option<Vec<u8>>,
    current: Change,
    /// Nível anterior, só enquanto uma troca não termina.
    earlier: Option<Change>,
}

/// O que o modo leve gravou em um arquivo.
#[derive(Clone, Serialize, Deserialize)]
struct Change {
    content: Vec<u8>,
    items: Vec<Item>,
}

#[derive(Clone, Serialize, Deserialize)]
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
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>> {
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
    let save = || {
        let mut file = fs::File::create(&beside)?;
        file.write_all(bytes)?;
        // Sem isto, uma queda de luz pode deixar o arquivo trocado e vazio.
        file.sync_all()?;
        drop(file);
        fs::rename(&beside, path)
    };
    save().map_err(|error| {
        let _ = fs::remove_file(&beside);
        at(path)(error)
    })
}

pub(crate) fn put(path: &Path, content: Option<&[u8]>) -> Result<()> {
    match content {
        Some(bytes) => write(path, bytes),
        None => match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(path)(error)),
            _ => Ok(()),
        },
    }
}

/// Grava um arquivo do próprio RodaLeve. `None` apaga.
pub(crate) fn save<T: Serialize>(path: &Path, value: Option<&T>) -> Result<()> {
    let file = |error: std::io::Error| LightError::File {
        path: path.to_owned(),
        error,
    };
    let bytes = value
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|error| file(error.into()))?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(file)?;
    }
    put(path, bytes.as_deref())
}

/// Um arquivo estragado do próprio RodaLeve não pode impedir o resto: começa de novo.
pub(crate) fn load<T: for<'a> Deserialize<'a> + Default>(path: &Path) -> T {
    let read = read(path).and_then(|bytes| {
        bytes.map_or(Ok(T::default()), |bytes| {
            serde_json::from_slice(&bytes).map_err(|error| LightError::File {
                path: path.to_owned(),
                error: error.into(),
            })
        })
    });
    read.unwrap_or_else(|error| {
        tracing::warn!("{error}");
        T::default()
    })
}

fn check_writable(path: &Path) -> Result<()> {
    match fs::metadata(path) {
        Ok(data) if data.permissions().readonly() => Err(LightError::ReadOnly(path.to_owned())),
        _ => Ok(()),
    }
}

impl FileRecord {
    fn changes(&self) -> impl Iterator<Item = &Change> {
        std::iter::once(&self.current).chain(&self.earlier)
    }

    /// Como o arquivo fica sem o modo leve, partindo do que está no disco.
    fn reverted(&self, now: Option<&[u8]>, settings: &SettingsFile) -> Option<Vec<u8>> {
        let Some(now) = now else {
            return self.original.clone();
        };
        // Sem item mudado, o modo leve não escreveu neste arquivo, mesmo que o conteúdo seja igual.
        let wrote = |now| {
            self.changes()
                .any(|change| !change.items.is_empty() && change.content == now)
        };
        if self.original.as_deref() == Some(now) || wrote(now) {
            return self.original.clone();
        }
        // O jogo ou a pessoa regravou o arquivo: volta só o que o modo leve mudou.
        let mut text = settings.text(Some(now));
        let format = settings.format;
        for item in self.changes().flat_map(|change| &change.items) {
            match (&item.old, format) {
                (Some(old), Format::Ini) => {
                    edit::set_or_add(&mut text.text, &item.section, &item.key, old);
                }
                (Some(old), Format::Gta) => {
                    edit::set(&mut text.text, format, &item.section, &item.key, old);
                }
                (None, _) => edit::remove(&mut text.text, &item.section, &item.key),
            }
        }
        let emptied = self.original.is_none() && !text.is_save() && text.text.trim().is_empty();
        (!emptied).then(|| text.to_bytes())
    }
}

/// Como os arquivos do jogo ficariam, sem gravar nada.
struct Draft {
    files: Vec<SettingsFile>,
    /// O que está no disco agora.
    before: Vec<Option<Vec<u8>>>,
    /// Como era antes do modo leve.
    originals: Vec<Option<Vec<u8>>>,
    texts: Vec<Text>,
    items: Vec<Vec<Item>>,
    /// O registro que já existia, para o caso de a troca parar no meio.
    known: Option<Record>,
}

/// Uma troca de nível já registrada, mas ainda não gravada no jogo.
struct Prepared {
    files: Vec<SettingsFile>,
    /// Conteúdo de cada arquivo antes da troca.
    before: Vec<Option<Vec<u8>>>,
    record: Record,
    previous: Option<Vec<u8>>,
}

impl Light {
    pub fn new(folders: Folders, data: PathBuf) -> Self {
        Self { folders, data }
    }

    fn record_path(&self, game: &GameId) -> PathBuf {
        self.data.join(format!("modo-leve-{}.json", game.key()))
    }

    /// Cópias dos originais fora do registro, para o caso de ele estragar.
    fn copies(&self) -> PathBuf {
        self.data.join("originais")
    }

    fn record(&self, game: &GameId) -> Result<Option<Record>> {
        let Some(bytes) = read(&self.record_path(game))? else {
            return Ok(None);
        };
        let record: Option<Record> = serde_json::from_slice(&bytes)
            .inspect_err(|error| tracing::warn!("registro ilegível: {error}"))
            .ok();
        let files = game.files(&self.folders);
        let shared = files.iter().filter(|file| file.account.is_empty()).count();
        match record {
            Some(record)
                if record.files.iter().filter(|f| f.account.is_empty()).count() == shared =>
            {
                Ok(Some(record))
            }
            _ => Err(LightError::BrokenRecord(self.copies())),
        }
    }

    fn save_record(&self, game: &GameId, record: &Record) -> Result<()> {
        let path = self.record_path(game);
        write(
            &path,
            &serde_json::to_vec(record).map_err(|error| at(&path)(error.into()))?,
        )
    }

    /// O jogo já foi aberto neste PC?
    pub fn is_found(&self, game: &GameId) -> bool {
        game.files(&self.folders)
            .iter()
            .all(|file| file.kind != Kind::Main || file.path.is_file())
    }

    pub fn level(&self, game: &GameId) -> Result<Option<Level>> {
        Ok(self.tune(game)?.map(|tune| tune.level))
    }

    /// O nível e o limite de quadros que o modo leve deixou neste jogo.
    pub fn tune(&self, game: &GameId) -> Result<Option<Tune>> {
        Ok(self.record(game)?.map(|record| record.tune))
    }

    fn texts(&self, game: &GameId) -> Result<Vec<String>> {
        game.files(&self.folders)
            .iter()
            .map(|file| Ok(file.text(read(&file.path)?.as_deref()).text))
            .collect()
    }

    /// O jogo tem um limite de quadros próprio, que dá para usar?
    pub fn can_cap(&self, game: &GameId) -> Result<bool> {
        let texts = self.texts(game)?;
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        Ok(game.cap_sections(&texts).next().is_some())
    }

    /// Quantos por cento dos pontos da tela o jogo desenha, se não for todos.
    pub fn pixels(&self, game: &GameId) -> Result<Option<u32>> {
        let texts = self.texts(game)?;
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        Ok(game.pixels(&texts))
    }

    /// O modo leve continua valendo, ou o jogo trocou as configurações?
    pub fn holds(&self, game: &GameId) -> Result<bool> {
        let Some(record) = self.record(game)? else {
            return Ok(false);
        };
        let files = game.files(&self.folders);
        for (file, settings) in record.matching(&files).zip(&files) {
            let Some(file) = file else {
                return Ok(false);
            };
            let items = &file.current.items;
            if items.is_empty() {
                continue;
            }
            let Some(now) = read(&settings.path)? else {
                return Ok(false);
            };
            let text = settings.text(Some(&now)).text;
            let kept = |item: &Item| {
                edit::get(&text, settings.format, &item.section, &item.key)
                    .is_some_and(|value| same(&value, &item.new))
            };
            if !items.iter().all(kept) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Uma versão antiga mudou neste jogo algo que esta não muda mais.
    pub fn is_outdated(&self, game: &GameId) -> bool {
        self.record(game).ok().flatten().is_some_and(|record| {
            let mut items = record.files.iter().flat_map(|file| &file.current.items);
            items.any(|item| RETIRED.contains(&item.key.as_str()))
        })
    }

    /// Este ajuste deixaria o jogo diferente de como está?
    pub fn would_change(
        &self,
        game: &GameId,
        tune: impl Into<Tune>,
        vram_gb: Option<u32>,
    ) -> Result<bool> {
        let draft = self.draft(game, tune.into(), vram_gb)?;
        Ok(draft
            .texts
            .iter()
            .zip(&draft.before)
            .any(|(text, now)| text.to_bytes() != now.as_deref().unwrap_or_default()))
    }

    fn draft(&self, game: &GameId, tune: Tune, vram_gb: Option<u32>) -> Result<Draft> {
        let files = game.files(&self.folders);
        if !self.is_found(game) {
            return Err(LightError::NeverOpened);
        }
        let known = self.record(game)?;
        let before = files
            .iter()
            .map(|file| read(&file.path))
            .collect::<Result<Vec<_>>>()?;
        let originals: Vec<Option<Vec<u8>>> = match &known {
            Some(record) => record
                .matching(&files)
                .zip(&before)
                .zip(&files)
                .map(|((file, now), settings)| match file {
                    Some(file) => file.reverted(now.as_deref(), settings),
                    None => now.clone(),
                })
                .collect(),
            None => before.clone(),
        };

        let mut texts: Vec<Text> = originals
            .iter()
            .zip(&files)
            .map(|(bytes, settings)| settings.text(bytes.as_deref()))
            .collect();
        let current: Vec<&str> = texts.iter().map(|text| text.text.as_str()).collect();
        let tweaks = game.tweaks(tune, vram_gb, &current);
        let mut items: Vec<Vec<Item>> = files.iter().map(|_| Vec::new()).collect();
        for tweak in tweaks {
            for (at, file) in files.iter().enumerate() {
                let copied = file.kind == Kind::Copy && files[tweak.file].kind == Kind::Main;
                if at != tweak.file && !copied {
                    continue;
                }
                let text = &mut texts[at].text;
                let old = edit::get(text, file.format, &tweak.section, tweak.key);
                // Nos arquivos que o jogo cria, item desconhecido não é inventado.
                if old.is_none() && file.kind != Kind::Extra {
                    continue;
                }
                let Some(new) = tweak.wanted(old.as_deref()) else {
                    continue;
                };
                if file.kind == Kind::Extra {
                    edit::set_or_add(text, &tweak.section, tweak.key, new);
                } else {
                    edit::set(text, file.format, &tweak.section, tweak.key, new);
                }
                items[at].push(Item {
                    section: tweak.section.clone(),
                    key: tweak.key.to_owned(),
                    new: new.to_owned(),
                    old,
                });
            }
        }
        Ok(Draft {
            files,
            before,
            originals,
            texts,
            items,
            known,
        })
    }

    /// Calcula a troca e guarda tudo o que é preciso para desfazer, sem tocar no jogo.
    fn prepare(&self, game: &GameId, tune: Tune, vram_gb: Option<u32>) -> Result<Prepared> {
        let Draft {
            files,
            before,
            originals,
            texts,
            items,
            known,
        } = self.draft(game, tune, vram_gb)?;
        for file in &files {
            check_writable(&file.path)?;
        }
        let previous = read(&self.record_path(game))?;
        // Se nem o arquivo do próprio jogo mudou, ele já é leve ou não foi reconhecido.
        if files
            .iter()
            .zip(&items)
            .all(|(file, items)| file.kind == Kind::Extra || items.is_empty())
        {
            return Err(LightError::NothingToChange);
        }

        fs::create_dir_all(self.copies()).map_err(at(&self.copies()))?;
        for (file, original) in files.iter().zip(&originals) {
            let name = file.path.file_name().unwrap_or_default().to_string_lossy();
            let owner = match file.account.as_str() {
                "" => String::new(),
                account => format!("{account}-"),
            };
            put(
                &self.copies().join(format!("{}-{owner}{name}", game.key())),
                original.as_deref(),
            )?;
        }
        let earlier: Vec<Option<Change>> = match &known {
            Some(record) => record
                .matching(&files)
                .map(|file| Some(file?.current.clone()))
                .collect(),
            None => files.iter().map(|_| None).collect(),
        };
        let record = Record {
            tune,
            files: originals
                .into_iter()
                .zip(texts)
                .zip(items)
                .zip(earlier)
                .zip(&files)
                .map(|((((original, text), items), earlier), file)| FileRecord {
                    account: file.account.clone(),
                    original,
                    current: Change {
                        content: text.to_bytes(),
                        items,
                    },
                    earlier,
                })
                .collect(),
        };
        self.save_record(game, &record)?;
        Ok(Prepared {
            files,
            before,
            record,
            previous,
        })
    }

    pub fn apply(&self, game: &GameId, tune: impl Into<Tune>, vram_gb: Option<u32>) -> Result<()> {
        let mut prepared = self.prepare(game, tune.into(), vram_gb)?;
        for (index, (settings, file)) in prepared
            .files
            .iter()
            .zip(&prepared.record.files)
            .enumerate()
        {
            if file.current.items.is_empty() && prepared.before[index] == file.original {
                continue;
            }
            if let Err(error) = write(&settings.path, &file.current.content) {
                self.roll_back(game, &prepared, index);
                return Err(error);
            }
        }
        // Terminou: o nível anterior não é mais necessário. Se esta gravação falhar,
        // o registro que ficou tem tudo o que o desfazer precisa, e mais.
        for file in &mut prepared.record.files {
            file.earlier = None;
        }
        if let Err(error) = self.save_record(game, &prepared.record) {
            tracing::warn!("registro não enxugado: {error}");
        }
        Ok(())
    }

    /// Uma gravação falhou: volta ao que era antes da troca. Se nem isso der, fica o
    /// registro completo, que sabe desfazer os dois níveis.
    fn roll_back(&self, game: &GameId, prepared: &Prepared, written: usize) {
        let restored = prepared
            .files
            .iter()
            .zip(&prepared.before)
            .take(written)
            .all(|(settings, before)| {
                put(&settings.path, before.as_deref())
                    .inspect_err(|error| tracing::warn!("não voltou ao que era: {error}"))
                    .is_ok()
            });
        if restored && let Err(error) = put(&self.record_path(game), prepared.previous.as_deref()) {
            tracing::warn!("registro anterior não voltou: {error}");
        }
    }

    pub fn undo(&self, game: &GameId) -> Result<()> {
        let record = self.record(game)?.ok_or(LightError::NotApplied)?;
        // Jogo desinstalado ou pasta que mudou: não dá para saber, então nada é esquecido.
        if !self.is_found(game) {
            return Err(LightError::FileGone);
        }
        let files = game.files(&self.folders);
        for file in &files {
            check_writable(&file.path)?;
        }
        for (file, settings) in record.matching(&files).zip(&files) {
            let Some(file) = file else {
                continue;
            };
            let now = read(&settings.path)?;
            let reverted = file.reverted(now.as_deref(), settings);
            if reverted != now {
                put(&settings.path, reverted.as_deref())?;
            }
        }
        put(&self.record_path(game), None)
    }
}

/// O jogo pode regravar `0.5` como `0.500000` ou `True` como `true`.
fn same(a: &str, b: &str) -> bool {
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() < 1e-6,
        _ => a.eq_ignore_ascii_case(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GTA: &[u8] = include_bytes!("../tests/dados/gta5_settings.xml");

    /// O PC desligou depois de registrar a troca e antes de gravar no jogo. O jogo ainda
    /// mexeu no arquivo depois, então o desfazer vai item por item.
    #[test]
    fn crash_in_the_middle_of_a_level_change_can_be_undone() {
        for (first, second) in [
            (Level::Lightest, Level::Light),
            (Level::Light, Level::Lightest),
        ] {
            for touched in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let roaming = dir.path().join("Roaming");
                let file = roaming.join("CitizenFX/gta5_settings.xml");
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(&file, GTA).unwrap();
                let folders = Folders {
                    documents: dir.path().join("a"),
                    local: dir.path().join("b"),
                    roaming,
                };
                let light = Light::new(folders, dir.path().join("dados"));
                light.apply(&GameId::FiveM, first, None).unwrap();
                light.prepare(&GameId::FiveM, second.into(), None).unwrap();

                let mut expected = String::from_utf8(GTA.to_vec()).unwrap();
                if touched {
                    let volume = |text: &str| {
                        text.replace("<Audio3d value=\"false\"", "<Audio3d value=\"true\"")
                    };
                    let now = fs::read_to_string(&file).unwrap();
                    fs::write(&file, volume(&now)).unwrap();
                    expected = volume(&expected);
                }
                light.undo(&GameId::FiveM).unwrap();
                assert_eq!(fs::read_to_string(&file).unwrap(), expected);
            }
        }
    }
}
