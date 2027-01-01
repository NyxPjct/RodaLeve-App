//! O modificador de voz: o microfone de verdade entra, e a voz mudada sai em um microfone virtual, que os
//! jogos usam como qualquer outro.

pub mod cable;
pub mod cast;
pub mod clean;
mod effects;
#[cfg_attr(not(windows), allow(dead_code))]
mod pace;
mod parts;
pub mod sound;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::Windows;

use crate::{
    before::OLD_VOICE,
    problem::{Code, Problem},
    program::Language,
    store::{self, StoreError},
};
pub use cast::Kind;
use serde::{Deserialize, Serialize};
use sound::Sound;
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Para onde o som vai: de um microfone para o Windows, ou do Windows para um alto-falante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    In,
    Out,
}

/// O Windows guarda uma escolha para o dia a dia e outra para conversas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Everyday,
    Talk,
}

impl Role {
    pub const ALL: [Self; 2] = [Self::Everyday, Self::Talk];
}

/// Um aparelho de som ligado no PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub way: Way,
    /// Uma das duas pontas do microfone virtual: o que toca em [`Way::Out`] é gravado em [`Way::In`].
    pub cable: bool,
}

/// De qual microfone a voz sai e onde ela toca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub mic: String,
    pub to: Vec<String>,
}

/// O que fazer com o que o microfone ouve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mix {
    pub sound: Sound,
    /// Tira o barulho antes de mudar a voz.
    pub clean: bool,
}

/// A voz passando. Para quando sai da memória.
pub trait Stream: Send {
    fn set(&self, mix: Mix);
    /// O volume da pessoa agora, de 0 a 1.
    fn level(&self) -> f32;
    /// `false`: um dos aparelhos foi embora, ou a frase acabou.
    fn is_alive(&self) -> bool;
}

/// Uma frase sendo gravada, para a pessoa ouvir depois em cada voz.
pub trait Recording: Send {
    fn level(&self) -> f32;
    /// `false`: chegou ao tempo máximo, ou o microfone foi embora.
    fn is_alive(&self) -> bool;
    /// Para e entrega o que foi dito.
    fn finish(self: Box<Self>) -> Vec<f32>;
}

/// O som do PC.
pub trait Audio: Send + Sync {
    fn now_ms(&self) -> u64;
    /// A língua do Windows.
    fn language(&self) -> Language;
    fn devices(&self) -> io::Result<Vec<Device>>;
    /// O aparelho que os programas usam quando ninguém escolhe outro.
    fn current(&self, way: Way, role: Role) -> io::Result<Option<String>>;
    fn set_default(&self, id: &str, role: Role) -> io::Result<()>;
    /// Algum outro programa está gravando deste microfone?
    fn is_heard(&self, id: &str) -> io::Result<bool>;
    /// Liga ou tira este programa do que abre com o Windows, por causa da voz.
    fn start_with_windows(&self, on: bool) -> io::Result<()>;
    fn open(&self, route: &Route, mix: Mix) -> io::Result<Box<dyn Stream>>;
    /// Grava por no máximo `seconds`.
    fn record(&self, mic: &str, seconds: usize) -> io::Result<Box<dyn Recording>>;
    /// Toca uma frase gravada, já mudada.
    fn play(&self, speaker: &str, phrase: Arc<[f32]>, mix: Mix) -> io::Result<Box<dyn Stream>>;
}

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("O microfone virtual ainda não está instalado. Se acabou de instalar, reinicie o PC.")]
    NoCable,
    #[error("Não achei nenhum microfone ligado neste PC.")]
    NoMic,
    #[error("Não achei onde tocar o som.")]
    NoSpeaker,
    #[error("O Windows não deixou: {0}")]
    Audio(#[from] io::Error),
    #[error(transparent)]
    File(#[from] StoreError),
    #[error(transparent)]
    Cable(#[from] cable::CableError),
    #[error("Grave uma frase primeiro.")]
    NoPhrase,
    #[error("Dê um nome para a sua voz.")]
    NoName,
    #[error("Você já tem {MINE} vozes suas. Apague uma para criar outra.")]
    TooMany,
}

type Result<T> = std::result::Result<T, VoiceError>;

/// Um aparelho para cada caso, na ordem de [`Role::ALL`].
type Pair = [Option<String>; 2];

/// Uma voz feita pela pessoa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mine {
    /// `minha-1`, `minha-2`… Vazio: ainda não foi guardada.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// A voz pronta de onde ela partiu, que dá a cara dela na tela.
    pub look: Kind,
    pub sound: Sound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    /// Um arquivo sem ela é de antes da 1.1.0, quando só havia português.
    language: Language,
    on: bool,
    /// A voz escolhida: uma pronta ou uma da pessoa. Na 0.7.0, este campo se chamava `kind`.
    #[serde(alias = "kind")]
    voice: String,
    /// O ajuste fino de cada voz, em meios-tons.
    tones: BTreeMap<String, i8>,
    favorites: Vec<String>,
    mine: Vec<Mine>,
    /// As teclas de cada voz, e as de [`TOGGLE`] e [`NEXT`].
    keys: BTreeMap<String, String>,
    clean: bool,
    /// O microfone escolhido. `None`: o que o Windows usa.
    mic: Option<String>,
    /// Os microfones que o Windows usava, para devolver. `None`: não há nada a devolver.
    before: Option<Pair>,
    /// O som do PC e o microfone de antes de instalar o microfone virtual.
    installing: Option<[Pair; 2]>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: Language::Portuguese,
            on: false,
            voice: id_of(Kind::default()),
            tones: BTreeMap::new(),
            favorites: Vec::new(),
            mine: Vec::new(),
            keys: BTreeMap::new(),
            clean: true,
            mic: None,
            before: None,
            installing: None,
        }
    }
}

/// O nome de uma voz pronta no arquivo e na tela.
pub fn id_of(kind: Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|name| name.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn kind_of(id: &str) -> Option<Kind> {
    serde_json::from_value(id.into()).ok()
}

impl Config {
    /// O som de uma voz, sem o ajuste fino. `None`: ela não existe.
    fn sound_of(&self, id: &str) -> Option<Sound> {
        let mine = self.mine.iter().find(|mine| mine.id == id);
        mine.map(|mine| mine.sound)
            .or_else(|| kind_of(id).map(Kind::sound))
    }
    fn tone(&self) -> i8 {
        self.tones.get(&self.voice).copied().unwrap_or(0)
    }
    /// Arruma o que um arquivo velho ou estragado trouxe.
    fn repair(mut self) -> Self {
        for mine in &mut self.mine {
            mine.sound = mine.sound.tame();
        }
        if self.sound_of(&self.voice).is_none() {
            self.voice = id_of(Kind::default());
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mic {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceView {
    pub language: Language,
    pub on: bool,
    /// A voz escolhida: uma pronta ou uma de `mine`.
    pub voice: String,
    /// O ajuste fino dela, em meios-tons.
    pub tone: i8,
    pub favorites: Vec<String>,
    pub mine: Vec<Mine>,
    pub keys: BTreeMap<String, String>,
    pub clean: bool,
    /// O microfone virtual está instalado?
    pub cable: bool,
    /// O instalador já rodou, mas o microfone virtual ainda não apareceu: falta reiniciar o PC.
    pub restart: bool,
    pub mics: Vec<Mic>,
    /// O microfone que a pessoa escolheu. `None`: o que o Windows usa.
    pub mic: Option<String>,
    /// O nome do que está valendo.
    pub using: Option<String>,
    /// Um programa está ouvindo a voz mudada agora.
    pub live: bool,
    /// A pessoa está se ouvindo.
    pub hearing: bool,
    pub phrase: PhraseView,
    pub problem: Option<Problem>,
}

/// A frase que a pessoa grava para ouvir em cada voz. Só fica na memória.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhraseView {
    None,
    Recording,
    Ready,
    Playing,
}

#[derive(Default)]
enum Phrase {
    #[default]
    Quiet,
    Recording(Box<dyn Recording>),
    Playing(Box<dyn Stream>),
}

struct State {
    config: Config,
    /// Uma voz que a pessoa está criando, ainda sem guardar.
    draft: Option<Sound>,
    phrase: Phrase,
    /// O que foi gravado.
    said: Option<Arc<[f32]>>,
    devices: Vec<Device>,
    /// Quando a lista de aparelhos foi lida.
    looked: Option<u64>,
    /// Quando o microfone virtual recém-instalado apareceu.
    arrived: Option<u64>,
    stream: Option<(Route, Box<dyn Stream>)>,
    /// Quando um programa gravou pela última vez.
    heard: Option<u64>,
    /// A pessoa está se ouvindo.
    hearing: bool,
    /// Quando a tela perguntou pela última vez.
    asked: u64,
    /// Quando o microfone do Windows foi trocado pela última vez.
    taken: Option<u64>,
    /// Quando tentou abrir e não deu, e por quê.
    failed: Option<(u64, Problem)>,
    problem: Option<Problem>,
    /// O que deu errado na frase gravada.
    unheard: Option<Problem>,
    closed: bool,
}

pub struct Voice {
    audio: Box<dyn Audio>,
    path: PathBuf,
    state: Mutex<State>,
}

/// De quanto em quanto tempo relê os aparelhos, em milissegundos.
const LOOK: u64 = 5_000;
/// Um programa que parou de gravar pode voltar logo, como em um botão de falar.
const LINGER: u64 = 60_000;
/// Sem a tela perguntar, a pessoa não está mais se ouvindo.
const FORGOTTEN: u64 = 3_000;
/// Outro programa pode querer o mesmo microfone. Não vale brigar.
const TRUCE: u64 = 10_000;
/// O Windows pode trocar os aparelhos principais um pouco depois de o microfone virtual aparecer.
const SETTLING: u64 = 20_000;
/// Espera antes de tentar abrir de novo.
const RETRY: u64 = 2_000;
const TONES: i8 = 12;
/// Quantas vozes a pessoa pode criar.
pub(crate) const MINE: usize = 40;
/// O nome delas, em letras.
const NAME: usize = 24;
/// Quanto dura a frase gravada, no máximo, em segundos.
const PHRASE: usize = 8;
/// As teclas que ligam e desligam, e as que pulam para a próxima favorita.
pub const TOGGLE: &str = "toggle";
pub const NEXT: &str = "next";

/// Devolve o microfone que uma queda do programa deixou trocado.
pub fn rescue(audio: Box<dyn Audio>, data: &Path) {
    Voice::new(audio, data).close();
}

impl State {
    /// O que a pessoa precisa saber agora, começando pelo que impede mais coisa.
    fn problem(&self) -> Option<Problem> {
        let failed = self.failed.as_ref().map(|(_, why)| why);
        let all = [self.problem.as_ref(), failed, self.unheard.as_ref()];
        all.into_iter().flatten().next().cloned()
    }

    fn mix(&self) -> Mix {
        let config = &self.config;
        let mut sound = self
            .draft
            .or_else(|| config.sound_of(&config.voice))
            .unwrap_or_default();
        if self.draft.is_none() && sound != Sound::NONE {
            sound.pitch += f32::from(config.tone());
        }
        Mix {
            sound,
            clean: config.clean,
        }
    }
    /// Leva a voz escolhida agora para tudo o que está tocando.
    fn spread(&self) {
        let mix = self.mix();
        if let Some((_, stream)) = &self.stream {
            stream.set(mix);
        }
        if let Phrase::Playing(stream) = &self.phrase {
            stream.set(mix);
        }
    }
    fn end(&self, way: Way) -> Option<&Device> {
        self.devices.iter().find(|d| d.cable && d.way == way)
    }
    fn real(&self, way: Way) -> impl Iterator<Item = &Device> {
        self.devices
            .iter()
            .filter(move |d| !d.cable && d.way == way)
    }
    /// O microfone de verdade que vale agora.
    fn mic(&self, audio: &dyn Audio) -> Option<&Device> {
        let find = |id: Option<&String>| self.real(Way::In).find(|d| Some(&d.id) == id);
        let before = self.config.before.iter().flatten().flatten();
        find(self.config.mic.as_ref())
            .or_else(|| before.into_iter().find_map(|id| find(Some(id))))
            .or_else(|| {
                Role::ALL
                    .iter()
                    .find_map(|&role| find(audio.current(Way::In, role).ok()?.as_ref()))
            })
            .or_else(|| self.real(Way::In).next())
    }
}

impl Voice {
    pub fn new(audio: Box<dyn Audio>, data: &Path) -> Self {
        let path = data.join("voz.json");
        let config = store::load(&path).or_else(|| {
            // A primeira vez depois da 0.7.0. A pasta de onde isto vem ainda vai ser apagada.
            let old: Config = store::load(&data.join(OLD_VOICE))?;
            if let Err(error) = store::save(&path, &old) {
                tracing::warn!("os ajustes da versão antiga: {error}");
            }
            Some(old)
        });
        let config = config.unwrap_or_else(|| Config {
            language: audio.language(),
            ..Config::default()
        });
        let state = State {
            config: config.repair(),
            draft: None,
            phrase: Phrase::Quiet,
            said: None,
            devices: Vec::new(),
            looked: None,
            arrived: None,
            stream: None,
            heard: None,
            hearing: false,
            asked: 0,
            taken: None,
            failed: None,
            problem: None,
            unheard: None,
            closed: false,
        };
        Self {
            audio,
            path,
            state: Mutex::new(state),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, state: &State) -> Result<()> {
        Ok(store::save(&self.path, &state.config)?)
    }

    pub fn language(&self) -> Language {
        self.lock().config.language
    }

    pub fn set_language(&self, language: Language) -> Result<()> {
        let mut state = self.lock();
        state.config.language = language;
        self.save(&state)
    }

    pub fn is_on(&self) -> bool {
        self.lock().config.on
    }

    /// Com a voz ligada, o programa abre com o Windows: sem ele, os jogos ouviriam um microfone vazio.
    /// Chame quando o programa abrir.
    pub fn keep_startup(&self) {
        let on = self.lock().config.on;
        if let Err(error) = self.audio.start_with_windows(on) {
            tracing::warn!("a voz na inicialização: {error}");
        }
    }

    fn look(&self, state: &mut State) -> Result<()> {
        state.devices = self.audio.devices()?;
        state.looked = Some(self.audio.now_ms());
        if let Err(error) = self.after_install(state) {
            tracing::warn!("depois de instalar o microfone virtual: {error}");
        }
        Ok(())
    }

    fn defaults(&self, way: Way) -> Result<Pair> {
        let [everyday, talk] = Role::ALL.map(|role| self.audio.current(way, role));
        Ok([everyday?, talk?])
    }

    pub fn view(&self) -> VoiceView {
        let mut state = self.lock();
        let now = self.audio.now_ms();
        if state.looked.is_none_or(|at| now - at >= LOOK) {
            let _ = self.look(&mut state);
        }
        state.asked = now;
        self.listen(&mut state);
        let to_cable = state.end(Way::Out).map(|device| device.id.clone());
        let playing = state.stream.as_ref();
        VoiceView {
            language: state.config.language,
            on: state.config.on,
            voice: state.config.voice.clone(),
            tone: state.config.tone(),
            favorites: state.config.favorites.clone(),
            mine: state.config.mine.clone(),
            keys: state.config.keys.clone(),
            clean: state.config.clean,
            cable: state.end(Way::In).is_some() && to_cable.is_some(),
            restart: state.config.installing.is_some() && to_cable.is_none(),
            mics: state
                .real(Way::In)
                .map(|device| Mic {
                    id: device.id.clone(),
                    name: device.name.clone(),
                })
                .collect(),
            mic: state.config.mic.clone(),
            using: state.mic(&*self.audio).map(|device| device.name.clone()),
            live: playing
                .is_some_and(|(route, _)| to_cable.is_some_and(|id| route.to.contains(&id))),
            hearing: state.hearing,
            phrase: match (&state.phrase, &state.said) {
                (Phrase::Recording(_), _) => PhraseView::Recording,
                (Phrase::Playing(_), _) => PhraseView::Playing,
                (Phrase::Quiet, Some(_)) => PhraseView::Ready,
                (Phrase::Quiet, None) => PhraseView::None,
            },
            problem: state.problem(),
        }
    }

    /// Faz os jogos usarem o microfone virtual, guardando antes o que havia.
    fn take(&self, state: &mut State) -> Result<()> {
        self.look(state)?;
        let Some(cable) = state.end(Way::In).map(|device| device.id.clone()) else {
            return Err(VoiceError::NoCable);
        };
        if state.end(Way::Out).is_none() {
            return Err(VoiceError::NoCable);
        }
        let now = self.defaults(Way::In)?;
        let mut before = state.config.before.clone().unwrap_or_default();
        for (old, now) in before.iter_mut().zip(&now) {
            if now.as_ref().is_some_and(|id| *id != cable) {
                old.clone_from(now);
            }
        }
        state.config.before = Some(before);
        // Gravado antes de mexer, para uma queda no meio não perder o caminho de volta.
        self.save(state)?;
        for (role, now) in Role::ALL.into_iter().zip(now) {
            if now.as_ref() != Some(&cable) {
                self.audio.set_default(&cable, role)?;
            }
        }
        state.taken = Some(self.audio.now_ms());
        Ok(())
    }

    /// Devolve o microfone que o Windows usava. Se a pessoa já trocou, a escolha dela fica.
    fn give_back(&self, state: &mut State) -> Result<()> {
        let Some(before) = state.config.before.clone() else {
            return Ok(());
        };
        self.look(state)?;
        self.put_back(state, Way::In, &before)?;
        state.config.before = None;
        self.save(state)
    }

    /// Onde o Windows estiver usando o microfone virtual, volta para o aparelho de antes.
    fn put_back(&self, state: &State, way: Way, before: &Pair) -> Result<()> {
        let Some(cable) = state.end(way) else {
            return Ok(());
        };
        for (role, old) in Role::ALL.into_iter().zip(before) {
            if self.audio.current(way, role)?.as_ref() != Some(&cable.id) {
                continue;
            }
            let known = |id: &String| state.real(way).find(|device| device.id == *id);
            let others = || before.iter().flatten().find_map(known);
            let old = old.as_ref().and_then(known);
            if let Some(old) = old.or_else(others).or_else(|| state.real(way).next()) {
                self.audio.set_default(&old.id, role)?;
            }
        }
        Ok(())
    }

    pub fn set_on(&self, on: bool) -> Result<()> {
        let mut state = self.lock();
        let result = if on { self.take(&mut state) } else { Ok(()) };
        state.config.on = on && result.is_ok();
        if let Err(error) = self.audio.start_with_windows(state.config.on) {
            tracing::warn!("a voz na inicialização: {error}");
        }
        state.problem = None;
        if !state.config.on {
            state.heard = None;
            let undone = self.give_back(&mut state);
            self.save(&state)?;
            self.follow(&mut state);
            return result.and(undone);
        }
        self.save(&state)?;
        self.follow(&mut state);
        Ok(())
    }

    /// O volume da fala agora, de 0 a 1. A tela pergunta muitas vezes por segundo, então não espera por uma
    /// mudança que esteja no meio.
    pub fn level(&self) -> f32 {
        let Ok(state) = self.state.try_lock() else {
            return 0.0;
        };
        match &state.phrase {
            Phrase::Recording(recording) => recording.level(),
            Phrase::Playing(stream) => stream.level(),
            Phrase::Quiet => state
                .stream
                .as_ref()
                .map_or(0.0, |(_, stream)| stream.level()),
        }
    }

    /// Troca de voz. Uma que não existe mais não muda nada.
    pub fn choose(&self, id: &str) -> Result<()> {
        let mut state = self.lock();
        if state.config.sound_of(id).is_none() {
            return Ok(());
        }
        id.clone_into(&mut state.config.voice);
        state.draft = None;
        state.unheard = None;
        state.spread();
        self.save(&state)
    }

    /// Passa para a próxima favorita. Sem favoritas, para a próxima do elenco.
    pub fn choose_next(&self) -> Result<()> {
        let next = {
            let config = &self.lock().config;
            let mut all = config.favorites.clone();
            if all.is_empty() {
                all = Kind::ALL.map(id_of).into();
            }
            let now = all.iter().position(|id| *id == config.voice);
            all.swap_remove(now.map_or(0, |now| (now + 1) % all.len()))
        };
        self.choose(&next)
    }

    /// O ajuste fino da voz escolhida, em meios-tons.
    pub fn set_tone(&self, tone: i8) -> Result<()> {
        let mut state = self.lock();
        let voice = state.config.voice.clone();
        match tone.clamp(-TONES, TONES) {
            0 => state.config.tones.remove(&voice),
            tone => state.config.tones.insert(voice, tone),
        };
        state.spread();
        self.save(&state)
    }

    pub fn set_favorite(&self, id: &str, on: bool) -> Result<()> {
        let mut state = self.lock();
        let exists = state.config.sound_of(id).is_some();
        state.config.favorites.retain(|other| other != id);
        if on && exists {
            state.config.favorites.push(id.to_owned());
        }
        self.save(&state)
    }

    pub fn set_clean(&self, on: bool) -> Result<()> {
        let mut state = self.lock();
        state.config.clean = on;
        state.spread();
        self.save(&state)
    }

    /// A receita de uma voz, para a pessoa partir dela. Já com o ajuste fino, se for a escolhida.
    pub fn recipe(&self, id: &str) -> Option<Sound> {
        let config = &self.lock().config;
        let mut sound = config.sound_of(id)?;
        sound.pitch += f32::from(config.tones.get(id).copied().unwrap_or(0));
        Some(sound)
    }

    /// Usa uma voz que ainda não foi guardada. `None`: volta para a escolhida.
    pub fn try_out(&self, sound: Option<Sound>) {
        let mut state = self.lock();
        state.asked = self.audio.now_ms();
        state.draft = sound.map(Sound::tame);
        state.spread();
    }

    /// Guarda uma voz da pessoa, nova ou mudada, e passa a usá-la.
    pub fn keep_mine(&self, mine: Mine) -> Result<()> {
        let mut state = self.lock();
        let name: String = mine.name.trim().chars().take(NAME).collect();
        if name.is_empty() {
            return Err(VoiceError::NoName);
        }
        let mut mine = Mine {
            name,
            sound: mine.sound.tame(),
            ..mine
        };
        let config = &mut state.config;
        if let Some(old) = config.mine.iter_mut().find(|old| old.id == mine.id) {
            old.clone_from(&mine);
        } else {
            if config.mine.len() >= MINE {
                return Err(VoiceError::TooMany);
            }
            let number = |mine: &Mine| mine.id.strip_prefix("minha-")?.parse::<u32>().ok();
            let last = config.mine.iter().filter_map(number).max().unwrap_or(0);
            mine.id = format!("minha-{}", last + 1);
            config.mine.push(mine.clone());
        }
        // O ajuste fino já entrou na receita.
        config.tones.remove(&mine.id);
        config.voice = mine.id;
        state.draft = None;
        state.spread();
        self.save(&state)
    }

    /// Apaga uma voz da pessoa. Se era a escolhida, fica a pronta de onde ela partiu.
    pub fn forget_mine(&self, id: &str) -> Result<()> {
        let mut state = self.lock();
        let config = &mut state.config;
        let Some(at) = config.mine.iter().position(|mine| mine.id == id) else {
            return Ok(());
        };
        let mine = config.mine.remove(at);
        config.favorites.retain(|other| other != id);
        config.tones.remove(id);
        config.keys.remove(id);
        if config.voice == id {
            config.voice = id_of(mine.look);
        }
        state.draft = None;
        state.spread();
        self.save(&state)
    }

    pub fn keys(&self) -> BTreeMap<String, String> {
        self.lock().config.keys.clone()
    }

    /// Volta as teclas ao que eram, quando as novas não servem.
    pub fn set_keys(&self, keys: BTreeMap<String, String>) -> Result<()> {
        let mut state = self.lock();
        state.config.keys = keys;
        self.save(&state)
    }

    /// As teclas de uma voz, de [`TOGGLE`] ou de [`NEXT`]. Uma combinação só serve para uma coisa.
    pub fn set_key(&self, what: &str, key: Option<String>) -> Result<()> {
        let mut state = self.lock();
        let config = &mut state.config;
        config.keys.remove(what);
        let known = [TOGGLE, NEXT].contains(&what) || config.sound_of(what).is_some();
        if let Some(key) = key.filter(|_| known) {
            config.keys.retain(|_, other| *other != key);
            config.keys.insert(what.to_owned(), key);
        }
        self.save(&state)
    }

    /// Começa a gravar uma frase, no lugar da de antes.
    pub fn record(&self) -> Result<()> {
        let mut state = self.lock();
        self.look(&mut state)?;
        let mic = state.mic(&*self.audio).ok_or(VoiceError::NoMic)?.id.clone();
        state.phrase = Phrase::Quiet;
        state.hearing = false;
        self.follow(&mut state);
        state.asked = self.audio.now_ms();
        state.unheard = None;
        state.phrase = Phrase::Recording(self.audio.record(&mic, PHRASE)?);
        Ok(())
    }

    /// Toca a frase na voz escolhida, desde o começo.
    pub fn play(&self) -> Result<()> {
        let mut state = self.lock();
        let said = state.said.clone().ok_or(VoiceError::NoPhrase)?;
        self.look(&mut state)?;
        let speaker = self.speaker(&state)?.ok_or(VoiceError::NoSpeaker)?;
        state.phrase = Phrase::Quiet;
        state.hearing = false;
        self.follow(&mut state);
        state.asked = self.audio.now_ms();
        state.phrase = Phrase::Playing(self.audio.play(&speaker, said, state.mix())?);
        Ok(())
    }

    /// Para de gravar, guardando a frase, ou para de tocar.
    pub fn stop(&self) {
        let mut state = self.lock();
        self.end_phrase(&mut state);
    }

    fn end_phrase(&self, state: &mut State) {
        if let Phrase::Recording(recording) = std::mem::take(&mut state.phrase) {
            match trim(&recording.finish()) {
                Some(said) => state.said = Some(said),
                None => {
                    state.unheard = Some(Code::Unheard.into());
                }
            }
        }
    }

    /// Vê se a gravação ou a frase chegou ao fim.
    fn listen(&self, state: &mut State) {
        let over = match &state.phrase {
            Phrase::Recording(recording) => !recording.is_alive(),
            Phrase::Playing(stream) => !stream.is_alive(),
            Phrase::Quiet => false,
        };
        if over {
            self.end_phrase(state);
        }
    }

    pub fn set_mic(&self, mic: Option<String>) -> Result<()> {
        let mut state = self.lock();
        state.config.mic = mic;
        self.save(&state)?;
        self.follow(&mut state);
        Ok(())
    }

    /// Toca a voz mudada para a própria pessoa.
    pub fn hear(&self, on: bool) -> Result<()> {
        let mut state = self.lock();
        if on {
            self.look(&mut state)?;
            state.mic(&*self.audio).ok_or(VoiceError::NoMic)?;
            self.speaker(&state)?.ok_or(VoiceError::NoSpeaker)?;
        }
        state.asked = self.audio.now_ms();
        state.hearing = on;
        if on {
            self.end_phrase(&mut state);
            state.unheard = None;
        }
        state.failed = None;
        self.follow(&mut state);
        Ok(())
    }

    /// Onde a pessoa ouve o PC. Nunca o microfone virtual, que mandaria a voz para o jogo duas vezes.
    fn speaker(&self, state: &State) -> Result<Option<String>> {
        let usual = self.audio.current(Way::Out, Role::Everyday)?;
        let known = state.real(Way::Out).find(|d| Some(&d.id) == usual.as_ref());
        let found = known.or_else(|| state.real(Way::Out).next());
        Ok(found.map(|device| device.id.clone()))
    }

    /// Guarda o que o Windows usa agora, porque instalar o microfone virtual pode trocar.
    pub fn before_install(&self) -> Result<()> {
        let mut state = self.lock();
        state.config.installing = Some([self.defaults(Way::Out)?, self.defaults(Way::In)?]);
        self.save(&state)
    }

    /// O instalador não rodou.
    pub fn cancel_install(&self) -> Result<()> {
        let mut state = self.lock();
        state.config.installing = None;
        self.save(&state)
    }

    /// Lê os aparelhos agora. Devolve se o microfone virtual está lá.
    pub fn find_cable(&self) -> bool {
        let mut state = self.lock();
        if let Err(error) = self.look(&mut state) {
            tracing::warn!("aparelhos de som: {error}");
        }
        state.end(Way::In).is_some() && state.end(Way::Out).is_some()
    }

    /// O microfone virtual apareceu: o som do PC e o microfone voltam para onde estavam. Depois de um tempo,
    /// se a pessoa trocar, a escolha dela fica.
    fn after_install(&self, state: &mut State) -> Result<()> {
        let Some([speakers, mics]) = state.config.installing.clone() else {
            return Ok(());
        };
        if state.end(Way::Out).is_none() || state.end(Way::In).is_none() {
            return Ok(());
        }
        self.put_back(state, Way::Out, &speakers)?;
        if !state.config.on {
            self.put_back(state, Way::In, &mics)?;
        }
        let now = self.audio.now_ms();
        if now - *state.arrived.get_or_insert(now) < SETTLING {
            return Ok(());
        }
        state.config.installing = None;
        self.save(state)
    }

    /// Uma volta. Chame a cada meio segundo. Devolve se algo mudou para quem olha a tela.
    pub fn tick(&self) -> bool {
        let mut state = self.lock();
        if state.closed {
            return false;
        }
        let now = self.audio.now_ms();
        let was = (state.stream.is_some(), state.problem());
        self.listen(&mut state);
        // Sem a janela, ninguém está se ouvindo, criando uma voz nem gravando.
        if now - state.asked >= FORGOTTEN {
            state.hearing = false;
            if state.draft.take().is_some() {
                state.spread();
            }
            self.end_phrase(&mut state);
        }
        let busy = state.config.on || state.hearing;
        if !busy && state.stream.is_none() && state.config.installing.is_none() {
            return false;
        }
        if state.looked.is_none_or(|at| now - at >= LOOK)
            && let Err(error) = self.look(&mut state)
        {
            tracing::warn!("aparelhos de som: {error}");
        }
        if state.config.on {
            self.keep(&mut state, now);
        }
        self.follow(&mut state);
        was != (state.stream.is_some(), state.problem())
    }

    /// Mantém os jogos no microfone virtual e vê se algum está ouvindo.
    fn keep(&self, state: &mut State, now: u64) {
        let Some(cable) = state.end(Way::In).map(|device| device.id.clone()) else {
            state.problem = Some(Code::NoCable.into());
            state.heard = None;
            return;
        };
        let ours = self
            .defaults(Way::In)
            .is_ok_and(|ids| ids.iter().all(|id| id.as_ref() == Some(&cable)));
        let result = if ours || state.taken.is_some_and(|at| now - at < TRUCE) {
            Ok(())
        } else {
            // Primeira volta depois de abrir, ou o Windows trocou porque ligaram um fone.
            self.take(state)
        };
        let heard = self.audio.is_heard(&cable);
        state.problem = result.err().map(Problem::from);
        match heard {
            Ok(true) => state.heard = Some(now),
            Ok(false) if state.heard.is_some_and(|at| now - at >= LINGER) => state.heard = None,
            Ok(false) => {}
            Err(error) => tracing::warn!("quem ouve o microfone: {error}"),
        }
    }

    /// Deixa a voz passando exatamente por onde precisa.
    fn follow(&self, state: &mut State) {
        let now = self.audio.now_ms();
        let mut to = Vec::new();
        if state.heard.is_some() {
            to.extend(state.end(Way::Out).map(|device| device.id.clone()));
        }
        if state.hearing {
            to.extend(self.speaker(state).ok().flatten());
        }
        if to.is_empty() {
            state.stream = None;
            state.failed = None;
            return;
        }
        let Some(mic) = state.mic(&*self.audio).map(|device| device.id.clone()) else {
            state.stream = None;
            state.failed = Some((now, Code::NoMic.into()));
            return;
        };
        let route = Route { mic, to };
        let same = |(now, stream): &(Route, Box<dyn Stream>)| *now == route && stream.is_alive();
        if state.stream.as_ref().is_some_and(same) {
            return;
        }
        state.stream = None;
        if state
            .failed
            .as_ref()
            .is_some_and(|(at, _)| now - at < RETRY)
        {
            return;
        }
        match self.audio.open(&route, state.mix()) {
            Ok(stream) => {
                state.stream = Some((route, stream));
                state.failed = None;
            }
            Err(error) => {
                tracing::warn!("a voz não passou: {error}");
                state.failed = Some((now, VoiceError::from(error).into()));
                // O aparelho pode ter saído da tomada.
                state.looked = None;
            }
        }
    }

    /// O programa vai sair: devolve o microfone, sem esquecer que a voz estava ligada.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.stream = None;
        state.phrase = Phrase::Quiet;
        if let Err(error) = self.give_back(&mut state) {
            tracing::warn!("microfone não devolvido: {error}");
        }
    }
}

/// A frase sem o silêncio das pontas. `None`: não há fala.
fn trim(said: &[f32]) -> Option<Arc<[f32]>> {
    /// Um décimo de segundo, para não cortar o começo de uma palavra.
    const SPARE: usize = sound::RATE / 10;
    let loudest = said.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
    if loudest < 0.01 {
        return None;
    }
    let heard = |x: &f32| x.abs() > loudest / 20.0;
    let first = said.iter().position(heard)?.saturating_sub(SPARE);
    let last = (said.iter().rposition(heard)? + 1 + SPARE).min(said.len());
    Some(said[first..last].into())
}
