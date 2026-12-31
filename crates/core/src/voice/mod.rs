//! O modificador de voz: o microfone de verdade entra, e a voz mudada sai em um microfone virtual, que os
//! jogos usam como qualquer outro.

pub mod cable;
#[cfg_attr(not(windows), allow(dead_code))]
mod pace;
pub mod sound;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::Windows;

use crate::light::{self, LightError};
use serde::{Deserialize, Serialize};
use sound::Sound;
use std::{
    io,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// As vozes prontas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    Deep,
    Monster,
    Man,
    Woman,
    High,
    Squirrel,
    Robot,
    Radio,
    Cave,
    /// A voz de sempre, para falar sério sem desligar nada.
    Normal,
}

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::Deep,
        Self::Monster,
        Self::Man,
        Self::Woman,
        Self::High,
        Self::Squirrel,
        Self::Robot,
        Self::Radio,
        Self::Cave,
        Self::Normal,
    ];

    /// `tone`: o ajuste fino, em meios-tons.
    pub fn sound(self, tone: f32) -> Sound {
        let voice = |pitch, throat| Sound {
            pitch,
            throat,
            ..Sound::NONE
        };
        let mut sound = match self {
            Self::Deep => voice(0.8, 0.9),
            Self::Monster => Sound {
                growl: 0.8,
                ..voice(0.55, 0.74)
            },
            Self::Man => voice(0.62, 0.86),
            Self::Woman => voice(1.65, 1.16),
            Self::High => voice(1.3, 1.1),
            Self::Squirrel => voice(2.0, 1.5),
            Self::Robot => Sound {
                one_tone: Some(110.0),
                ..Sound::NONE
            },
            Self::Radio => Sound {
                radio: 1.0,
                ..Sound::NONE
            },
            Self::Cave => Sound {
                cave: 1.0,
                ..Sound::NONE
            },
            Self::Normal => return Sound::NONE,
        };
        let times = 2_f32.powf(tone / 12.0);
        sound.pitch *= times;
        sound.one_tone = sound.one_tone.map(|hz| hz * times);
        sound
    }
}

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

/// A voz passando. Para quando sai da memória.
pub trait Stream: Send {
    fn set(&self, sound: Sound);
    /// O volume da pessoa agora, de 0 a 1.
    fn level(&self) -> f32;
    /// `false`: um dos aparelhos foi embora.
    fn is_alive(&self) -> bool;
}

/// O som do PC.
pub trait Audio: Send + Sync {
    fn now_ms(&self) -> u64;
    fn devices(&self) -> io::Result<Vec<Device>>;
    /// O aparelho que os programas usam quando ninguém escolhe outro.
    fn current(&self, way: Way, role: Role) -> io::Result<Option<String>>;
    fn set_default(&self, id: &str, role: Role) -> io::Result<()>;
    /// Algum outro programa está gravando deste microfone?
    fn is_heard(&self, id: &str) -> io::Result<bool>;
    /// Liga ou tira este programa do que abre com o Windows, por causa da voz.
    fn start_with_windows(&self, on: bool) -> io::Result<()>;
    fn open(&self, route: &Route, sound: Sound) -> io::Result<Box<dyn Stream>>;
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
    File(#[from] LightError),
    #[error(transparent)]
    Cable(#[from] cable::CableError),
}

type Result<T> = std::result::Result<T, VoiceError>;

/// Um aparelho para cada caso, na ordem de [`Role::ALL`].
type Pair = [Option<String>; 2];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    on: bool,
    kind: Kind,
    tone: i8,
    /// O microfone escolhido. `None`: o que o Windows usa.
    mic: Option<String>,
    /// Os microfones que o Windows usava, para devolver. `None`: não há nada a devolver.
    before: Option<Pair>,
    /// O som do PC e o microfone de antes de instalar o microfone virtual.
    installing: Option<[Pair; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mic {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceView {
    pub on: bool,
    pub kind: Kind,
    pub tone: i8,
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
    pub level: f32,
    pub problem: Option<String>,
}

struct State {
    config: Config,
    devices: Vec<Device>,
    /// Quando a lista de aparelhos foi lida.
    looked: Option<u64>,
    /// Quando o microfone virtual recém-instalado apareceu.
    arrived: Option<u64>,
    stream: Option<(Route, Box<dyn Stream>)>,
    /// Quando um programa gravou pela última vez.
    heard: Option<u64>,
    /// Quando a tela perguntou pela última vez, se a pessoa está se ouvindo.
    hearing: Option<u64>,
    /// Quando o microfone do Windows foi trocado pela última vez.
    taken: Option<u64>,
    /// Quando tentou abrir e não deu.
    failed: Option<u64>,
    problem: Option<String>,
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

/// Devolve o microfone que uma queda do programa deixou trocado.
pub fn rescue(audio: Box<dyn Audio>, data: PathBuf) {
    Voice::new(audio, data).close();
}

impl State {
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
    pub fn new(audio: Box<dyn Audio>, data: PathBuf) -> Self {
        let path = data.join("voz.json");
        let state = State {
            config: light::load(&path),
            devices: Vec::new(),
            looked: None,
            arrived: None,
            stream: None,
            heard: None,
            hearing: None,
            taken: None,
            failed: None,
            problem: None,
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
        Ok(light::save(&self.path, Some(&state.config))?)
    }

    pub fn is_on(&self) -> bool {
        self.lock().config.on
    }

    /// Com a voz ligada, o programa abre com o Windows: sem ele, os jogos ouviriam um microfone vazio.
    /// Chame quando o programa abrir e quando o Modo Monstro mudar.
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
        if state.hearing.is_some() {
            state.hearing = Some(now);
        }
        let to_cable = state.end(Way::Out).map(|device| device.id.clone());
        let playing = state.stream.as_ref();
        VoiceView {
            on: state.config.on,
            kind: state.config.kind,
            tone: state.config.tone,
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
            hearing: state.hearing.is_some(),
            level: playing.map_or(0.0, |(_, stream)| stream.level()),
            problem: state.problem.clone(),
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

    /// `tone`: o ajuste fino, em meios-tons.
    pub fn choose(&self, kind: Kind, tone: i8) -> Result<()> {
        let mut state = self.lock();
        state.config.kind = kind;
        state.config.tone = tone.clamp(-TONES, TONES);
        if let Some((_, stream)) = &state.stream {
            stream.set(kind.sound(state.config.tone.into()));
        }
        self.save(&state)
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
        state.hearing = on.then(|| self.audio.now_ms());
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
        let was = (state.stream.is_some(), state.problem.clone());
        let busy = state.config.on || state.hearing.is_some();
        if !busy && state.stream.is_none() && state.config.installing.is_none() {
            return false;
        }
        if state.looked.is_none_or(|at| now - at >= LOOK)
            && let Err(error) = self.look(&mut state)
        {
            tracing::warn!("aparelhos de som: {error}");
        }
        if state.hearing.is_some_and(|at| now - at >= FORGOTTEN) {
            state.hearing = None;
        }
        if state.config.on {
            self.keep(&mut state, now);
        }
        self.follow(&mut state);
        was != (state.stream.is_some(), state.problem.clone())
    }

    /// Mantém os jogos no microfone virtual e vê se algum está ouvindo.
    fn keep(&self, state: &mut State, now: u64) {
        let Some(cable) = state.end(Way::In).map(|device| device.id.clone()) else {
            state.problem = Some(VoiceError::NoCable.to_string());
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
        state.problem = result.err().map(|error| error.to_string());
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
        if state.hearing.is_some() {
            to.extend(self.speaker(state).ok().flatten());
        }
        if to.is_empty() {
            state.stream = None;
            state.failed = None;
            return;
        }
        let Some(mic) = state.mic(&*self.audio).map(|device| device.id.clone()) else {
            state.stream = None;
            state.problem = Some(VoiceError::NoMic.to_string());
            return;
        };
        let route = Route { mic, to };
        let same = |(now, stream): &(Route, Box<dyn Stream>)| *now == route && stream.is_alive();
        if state.stream.as_ref().is_some_and(same) {
            return;
        }
        state.stream = None;
        if state.failed.is_some_and(|at| now - at < RETRY) {
            return;
        }
        let sound = state.config.kind.sound(state.config.tone.into());
        match self.audio.open(&route, sound) {
            Ok(stream) => {
                state.stream = Some((route, stream));
                state.failed = None;
            }
            Err(error) => {
                tracing::warn!("a voz não passou: {error}");
                state.failed = Some(now);
                state.problem = Some(VoiceError::from(error).to_string());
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
        if let Err(error) = self.give_back(&mut state) {
            tracing::warn!("microfone não devolvido: {error}");
        }
    }
}
