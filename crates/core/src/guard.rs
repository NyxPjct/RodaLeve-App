//! O vigia: percebe que um jogo abriu, passa a força do PC para ele e segura o resto até a pessoa
//! sair do jogo.

use crate::{
    cores::Cores,
    desk::{self, Desk, Front, Held, How, Program},
    games::GameId,
    light::{self, LightError},
    process::matches,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

/// O que fazer com um programa enquanto o jogo está na frente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Care {
    Leave,
    /// Funciona só com o que o jogo não usar.
    Slow,
    /// As partes que trabalham por trás param; as que têm janela só ficam em segundo plano. Parar
    /// uma janela faz o Windows esperar por ela, e a espera trava o jogo.
    Stop,
}

const BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "opera.exe",
    "brave.exe",
    "firefox.exe",
    "vivaldi.exe",
    "browser.exe",
    "chromium.exe",
];
/// Gastam por trás e podem esperar. Os de nuvem nunca param de vez: o Windows espera por eles
/// quando o jogo lê a pasta Documentos.
const CAN_WAIT: &[&str] = &[
    "onedrive.exe",
    "googledrivefs.exe",
    "dropbox.exe",
    "utorrent*.exe",
    "bittorrent*.exe",
    "qbittorrent.exe",
    "epicgameslauncher.exe",
    "epicwebhelper.exe",
    "eadesktop.exe",
    "eabackgroundservice.exe",
    "origin*.exe",
    "upc.exe",
    "ubisoft*.exe",
    "battle.net.exe",
    "riotclient*.exe",
    "riot client.exe",
    "teams.exe",
    "ms-teams.exe",
    "skype.exe",
    "adobe*.exe",
    "creative cloud*.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "outlook.exe",
    "phoneexperiencehost.exe",
    "wallpaper32.exe",
    "wallpaper64.exe",
    "lively*.exe",
];
/// Conversa, música, gravação e os programas do mouse e do teclado: atrasar um destes se nota no jogo.
const NEEDED: &[&str] = &[
    "discord*.exe",
    "teamspeak*.exe",
    "ts3client*.exe",
    "mumble*.exe",
    "guilded.exe",
    "whatsapp*.exe",
    "zoom.exe",
    "voicemod*.exe",
    "voicemeeter*.exe",
    "steam*.exe",
    "spotify.exe",
    "deezer.exe",
    "obs32.exe",
    "obs64.exe",
    "streamlabs*.exe",
    "lghub*.exe",
    "logi*.exe",
    "razer*.exe",
    "rz*.exe",
    "icue*.exe",
    "corsair*.exe",
    "steelseries*.exe",
    "autohotkey*.exe",
    "powertoys*.exe",
    "sharex.exe",
    // O ArcaneMP: o jogo conversa com o servidor por aqui.
    "hogwartsmp*.exe",
    "cef_subprocess.exe",
];
/// Nunca são tocados nem aparecem na lista: o próprio RodaLeve, placa de vídeo, antitrapaça e antivírus.
const UNTOUCHABLE: &[&str] = &[
    "rodaleve.exe",
    "msedgewebview2.exe",
    "magpie*.exe",
    "presentmon*.exe",
    "radeonsoftware.exe",
    "amd*.exe",
    "cncmd.exe",
    "atie*.exe",
    "nv*.exe",
    "msiafterburner.exe",
    "rtss*.exe",
    "easyanticheat*.exe",
    "beservice*.exe",
    "vg*.exe",
    "faceit*.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "avast*.exe",
    "avg*.exe",
    "avp*.exe",
    "avira*.exe",
    "bdagent.exe",
    "mbam*.exe",
];
/// Ocupam a tela toda ou moram na pasta de uma loja, mas não são jogos.
const NOT_GAMES: &[&str] = &[
    "*launcher.exe",
    "socialclubhelper.exe",
    "vlc.exe",
    "mpc-*.exe",
    "potplayer*.exe",
    "acrord*.exe",
    "acrobat.exe",
    "code.exe",
    "blender*.exe",
    "vr*.exe",
    "losslessscaling.exe",
    "soundpad.exe",
];
const GAME_FOLDERS: &[&str] = &[
    r"\steamapps\common\",
    r"\epic games\",
    r"\riot games\",
    r"\rockstar games\",
    r"\xboxgames\",
    r"\gog games\",
    r"\gog galaxy\games\",
    r"\ubisoft game launcher\games\",
    r"\ea games\",
    r"\origin games\",
    r"\roblox\versions\",
    r"\.minecraft\",
    r"\microsoft.4297127d64ec6_8wekyb3d8bbwe\",
];
/// Acima disto, um programa qualquer está tirando força do jogo.
const HUNGRY_CPU: f64 = 0.03;
const HUNGRY_RAM_MB: u64 = 500;
/// Segundos em tela cheia antes de acreditar que é um jogo.
const SURE: u32 = 3;
/// De quantos em quantos segundos procura programas novos durante o jogo.
const LOOK_AGAIN: u64 = 5;
/// Menos que isto não vale uma linha na lista.
const SHOWN_RAM_MB: u64 = 100;

type Result<T> = std::result::Result<T, LightError>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    pub name: String,
    pub exe: String,
    pub minutes: u64,
    /// Programas segurados.
    pub held: Vec<String>,
    pub freed_mb: u64,
}

/// As escolhas da pessoa.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    on: bool,
    auto_light: bool,
    /// Em PC com duas placas, os jogos abrem na mais forte.
    strong_gpu: bool,
    /// Pelo nome do programa em minúsculas.
    programs: BTreeMap<String, Care>,
    games: BTreeMap<String, bool>,
    /// Jogos em que a pessoa não quer o modo leve.
    without_light: BTreeSet<String>,
    last: Option<Last>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HeldView {
    pub name: String,
    pub how: Care,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Playing {
    pub name: String,
    pub exe: String,
    /// A pessoa saiu do jogo por um momento, e tudo voltou ao normal.
    pub away: bool,
    pub freed_mb: u64,
    pub held: Vec<HeldView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgramView {
    pub name: String,
    pub exe: String,
    pub ram_mb: u64,
    pub care: Care,
    /// Foi a pessoa que escolheu.
    pub chosen: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuardView {
    pub on: bool,
    pub auto_light: bool,
    pub playing: Option<Playing>,
    pub last: Option<Last>,
    pub programs: Vec<ProgramView>,
    /// Jogos em que o modo leve entrou sozinho desde que o RodaLeve abriu.
    pub lightened: Vec<String>,
    pub cores: Cores,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tick {
    /// A tela precisa se atualizar.
    pub changed: bool,
    /// Um jogo acabou de fechar.
    pub closed: bool,
    /// Onde fica o jogo que acabou de abrir.
    pub opened: Option<String>,
}

struct Session {
    game: Program,
    name: String,
    since: u64,
    away: bool,
    looked: u64,
    /// Programas desconhecidos que se mostraram gastadores.
    hungry: HashSet<String>,
    /// Memória devolvida por cada programa parado.
    freed: HashMap<(u32, u64), u64>,
    held: BTreeSet<String>,
    /// Programas que não deixam mexer neles, como um jogo com antitrapaça. Não insiste.
    refused: HashSet<(u32, u64)>,
}

#[derive(Default)]
struct State {
    config: Config,
    session: Option<Session>,
    held: Vec<Held>,
    /// A janela da frente que já se sabe não ser um jogo, e quando isso foi visto.
    settled: Option<(Front, u64)>,
    /// Programa em tela cheia e há quantos segundos.
    candidate: Option<(u32, u32)>,
    /// Processador gasto por programa na última olhada.
    cpu: HashMap<(u32, u64), u64>,
    cpu_at: u64,
    lightened: BTreeSet<String>,
    /// O RodaLeve está saindo, então nada mais pode ser segurado.
    closed: bool,
}

pub struct Guard {
    desk: Box<dyn Desk>,
    data: PathBuf,
    state: Mutex<State>,
}

fn any(names: &[&str], name: &str) -> bool {
    names.iter().any(|pattern| matches(pattern, name))
}

fn from_windows(program: &Program) -> bool {
    let path = program.path.to_lowercase();
    path.get(1..)
        .is_some_and(|rest| rest.starts_with(r":\windows\"))
        || path.contains(r"\windows defender\")
}

fn untouchable(program: &Program) -> bool {
    from_windows(program) || any(UNTOUCHABLE, &program.name)
}

/// O nome sem `.exe` nem o que a Unreal acrescenta.
fn short(exe: &str) -> String {
    let stem = match exe.rfind('.') {
        Some(at) if exe[at..].eq_ignore_ascii_case(".exe") => &exe[..at],
        _ => exe,
    };
    stem.strip_suffix("-Win64-Shipping")
        .unwrap_or(stem)
        .to_owned()
}

/// O jogo e o que faz parte dele: quem o abriu, o que ele abriu e o que mora na mesma pasta.
fn family(game: &Program, programs: &[Program]) -> HashSet<u32> {
    let find = |id: u32, child: &Program| {
        programs
            .iter()
            // O número de um programa que fechou pode ser reaproveitado por outro mais novo.
            .find(|p| p.id == id && p.id != child.id && p.started <= child.started)
    };
    let mut root = game;
    while let Some(parent) = find(root.parent, root) {
        // Um navegador pode ter aberto o jogo por um link, mas não faz parte dele.
        if untouchable(parent) || any(BROWSERS, &parent.name) || any(NEEDED, &parent.name) {
            break;
        }
        root = parent;
    }
    let mut family = HashSet::from([root.id, game.id]);
    loop {
        let before = family.len();
        for program in programs {
            if family.contains(&program.parent) && find(program.parent, program).is_some() {
                family.insert(program.id);
            }
        }
        if family.len() == before {
            break;
        }
    }
    if let Some(at) = game.path.rfind('\\') {
        let folder = game.path[..=at].to_lowercase();
        let inside = |p: &&Program| p.path.to_lowercase().starts_with(&folder);
        family.extend(programs.iter().filter(inside).map(|p| p.id));
    }
    family
}

impl Config {
    fn path(data: &Path) -> PathBuf {
        data.join("vigia.json")
    }

    fn save(&self, data: &Path) -> Result<()> {
        save(&Self::path(data), Some(self))
    }

    /// O que costuma ser feito com este programa, sem contar o quanto ele está gastando.
    fn care(&self, name: &str) -> Option<Care> {
        if let Some(care) = self.programs.get(&name.to_lowercase()) {
            Some(*care)
        } else if any(BROWSERS, name) {
            Some(Care::Stop)
        } else if any(CAN_WAIT, name) {
            Some(Care::Slow)
        } else if any(NEEDED, name) {
            Some(Care::Leave)
        } else {
            None
        }
    }

    /// `None`: só se ficar em tela cheia.
    fn is_game(&self, program: &Program) -> Option<bool> {
        let name = &program.name;
        if untouchable(program) {
            return Some(false);
        }
        if let Some(choice) = self.games.get(&name.to_lowercase()) {
            return Some(*choice);
        }
        if known(name).is_some() {
            return Some(true);
        }
        if [BROWSERS, CAN_WAIT, NEEDED, NOT_GAMES]
            .iter()
            .any(|names| any(names, name))
        {
            return Some(false);
        }
        let path = program.path.to_lowercase();
        GAME_FOLDERS
            .iter()
            .any(|folder| path.contains(folder))
            .then_some(true)
    }
}

fn known(name: &str) -> Option<GameId> {
    GameId::KNOWN
        .into_iter()
        .find(|game| game.measured().iter().any(|pattern| matches(pattern, name)))
}

/// `None` apaga.
fn save<T: Serialize>(path: &Path, value: Option<&T>) -> Result<()> {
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
    light::put(path, bytes.as_deref())
}

fn load<T: for<'a> Deserialize<'a> + Default>(path: &Path) -> T {
    let read = light::read(path).and_then(|bytes| {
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

/// Abre o RodaLeve só para [`rescue`], com o número do outro e a pasta dos registros.
pub const RESCUE: &str = "--solta";

/// Roda em um segundo programa, ao lado do RodaLeve: espera ele acabar e solta o que tiver ficado
/// segurado. Se o RodaLeve saiu direito, não sobrou nada.
pub fn rescue(rodaleve: u32, data: PathBuf) {
    desk::wait_for(rodaleve);
    Guard::new(Box::new(desk::Windows), data).release();
}

impl Guard {
    /// Se da outra vez o RodaLeve parou no meio, solta agora o que tinha ficado segurado.
    pub fn new(desk: Box<dyn Desk>, data: PathBuf) -> Self {
        let state = State {
            config: load(&Config::path(&data)),
            held: load(&Self::record(&data)),
            ..State::default()
        };
        let guard = Self {
            desk,
            data,
            state: Mutex::new(state),
        };
        guard.release();
        guard
    }

    fn record(data: &Path) -> PathBuf {
        data.join("vigia-segurados.json")
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Um erro no meio de uma volta não pode impedir de soltar os programas.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save_held(&self, held: &[Held]) -> Result<()> {
        save(
            &Self::record(&self.data),
            (!held.is_empty()).then_some(&held),
        )
    }

    /// Solta os escolhidos. O que não der fica no registro para a próxima volta.
    fn free(&self, state: &mut State, which: impl Fn(&Held) -> bool) {
        if !state.held.iter().any(&which) {
            return;
        }
        state.held.retain(|held| {
            !which(held)
                || self
                    .desk
                    .free(held)
                    .inspect_err(|error| tracing::warn!("{} não foi solto: {error}", held.name))
                    .is_err()
        });
        if let Err(error) = self.save_held(&state.held) {
            tracing::warn!("{error}");
        }
    }

    /// Solta tudo e esquece o jogo.
    pub fn release(&self) {
        let mut state = self.lock();
        state.session = None;
        state.candidate = None;
        self.free(&mut state, |_| true);
    }

    /// Solta tudo e não segura mais nada. Para quando o RodaLeve está saindo.
    pub fn close(&self) {
        self.lock().closed = true;
        self.release();
    }

    /// Dá a prioridade ao jogo e segura os outros. Registra tudo antes de mexer.
    fn hold(&self, state: &mut State, programs: &[Program]) {
        let State {
            config,
            session: Some(session),
            held,
            cpu,
            cpu_at,
            ..
        } = state
        else {
            return;
        };
        let now = self.desk.now_ms();
        let threads = std::thread::available_parallelism().map_or(1, usize::from) as f64;
        let room = now.saturating_sub(*cpu_at) as f64 * threads;
        for program in programs {
            let before = cpu.get(&(program.id, program.started));
            let used = before.map_or(0, |before| program.cpu_ms.saturating_sub(*before));
            if room > 0.0 && used as f64 / room >= HUNGRY_CPU || program.ram_mb >= HUNGRY_RAM_MB {
                session.hungry.insert(program.name.clone());
            }
        }
        *cpu = programs
            .iter()
            .map(|p| ((p.id, p.started), p.cpu_ms))
            .collect();
        *cpu_at = now;

        let family = family(&session.game, programs);
        let how = |program: &Program| {
            if program.id == session.game.id {
                return Some(How::Boost);
            }
            if family.contains(&program.id) || untouchable(program) {
                return None;
            }
            let hungry = || session.hungry.contains(&program.name).then_some(Care::Slow);
            match config.care(&program.name).or_else(hungry)? {
                Care::Leave => None,
                Care::Stop if !program.windowed => Some(How::Freeze),
                Care::Slow | Care::Stop => Some(How::Slow),
            }
        };
        let is = |held: &Held, p: &Program| held.id == p.id && held.started == p.started;
        let mut unread = Vec::new();
        let new: Vec<(Held, &Program)> = programs
            .iter()
            .filter(|program| !held.iter().any(|held| is(held, program)))
            .filter(|program| !session.refused.contains(&(program.id, program.started)))
            .filter_map(|program| Some((program, how(program)?)))
            .filter_map(|(program, how)| {
                let Ok(before) = self.desk.read(program.id, program.started) else {
                    unread.push((program.id, program.started));
                    return None;
                };
                let held = Held {
                    id: program.id,
                    started: program.started,
                    name: program.name.clone(),
                    how,
                    before,
                };
                Some((held, program))
            })
            .collect();
        session.refused.extend(unread);
        if new.is_empty() {
            return;
        }
        let already = held.len();
        held.extend(new.iter().map(|(held, _)| held.clone()));
        if let Err(error) = self.save_held(held) {
            tracing::warn!("{error}");
            held.truncate(already);
            return;
        }
        let mut refused = Vec::new();
        for (item, program) in &new {
            if let Err(error) = self.desk.press(item) {
                tracing::info!("{} não mudou: {error}", item.name);
                // Pode ter mudado em parte.
                let _ = self.desk.free(item);
                refused.push(item.clone());
                continue;
            }
            if item.how != How::Boost {
                session.held.insert(short(&item.name));
            }
            if item.how == How::Freeze {
                session
                    .freed
                    .insert((item.id, item.started), program.ram_mb);
            }
        }
        if !refused.is_empty() {
            session
                .refused
                .extend(refused.iter().map(|held| (held.id, held.started)));
            held.retain(|held| !refused.contains(held));
            if let Err(error) = self.save_held(held) {
                tracing::warn!("{error}");
            }
        }
        // O que os programas parados ainda ocupam não foi devolvido.
        if session.freed.is_empty() {
            return;
        }
        for program in self.desk.programs().unwrap_or_default() {
            let key = (program.id, program.started);
            if new.iter().any(|(new, _)| is(new, &program))
                && let Some(freed) = session.freed.get_mut(&key)
            {
                *freed = freed.saturating_sub(program.ram_mb);
            }
        }
    }

    /// O programa da frente, se for um jogo.
    fn game(&self, state: &mut State, front: Front, programs: &[Program]) -> Option<Program> {
        let program = programs.iter().find(|program| program.id == front.id)?;
        let sure = match state.config.is_game(program) {
            Some(answer) => {
                state.candidate = None;
                answer
            }
            None if front.full_screen => {
                let seconds = match state.candidate {
                    Some((id, seconds)) if id == front.id => seconds + 1,
                    _ => 1,
                };
                state.candidate = Some((front.id, seconds));
                seconds >= SURE
            }
            None => {
                state.candidate = None;
                false
            }
        };
        sure.then(|| program.clone())
    }

    /// Uma volta do vigia. Chame a cada segundo.
    pub fn tick(&self) -> Tick {
        let mut state = self.lock();
        let state = &mut *state;
        let mut tick = Tick::default();
        if !state.config.on || state.closed {
            self.free(state, |_| true);
            return tick;
        }
        let front = self.desk.front();
        let now = self.desk.now_ms();
        // Com o jogo na frente e nada a procurar, não gasta quase nada.
        if let (Some(session), Some(front)) = (&state.session, front)
            && front.id == session.game.id
            && !session.away
            && now < session.looked + LOOK_AGAIN * 1000
        {
            return tick;
        }
        let waiting = state
            .held
            .iter()
            .any(|held| state.session.is_none() || held.how != How::Boost);
        if let (Some((seen, at)), Some(front)) = (state.settled, front)
            && seen == front
            && !waiting
            && now < at + LOOK_AGAIN * 1000
        {
            return tick;
        }
        state.settled = None;
        let Ok(programs) = self
            .desk
            .programs()
            .inspect_err(|error| tracing::warn!("programas não lidos: {error}"))
        else {
            return tick;
        };

        if let Some(session) = &state.session {
            let game = &session.game;
            let is_open = programs
                .iter()
                .any(|p| p.id == game.id && p.started == game.started);
            if !is_open {
                self.finish(state, now);
                tick.changed = true;
                tick.closed = true;
            }
        }
        // Trocando de janela, o Windows fica um instante sem nenhuma na frente.
        let Some(front) = front else {
            return tick;
        };
        let game = self.game(state, front, &programs);
        if let Some(game) = game {
            let same = state
                .session
                .as_ref()
                .is_some_and(|s| (s.game.id, s.game.started) == (game.id, game.started));
            if !same {
                if state.session.is_some() {
                    self.finish(state, now);
                    tick.closed = true;
                }
                tick.opened = Some(game.path.clone());
                state.cpu_at = now;
                state.cpu.clear();
                state.session = Some(Session {
                    name: known(&game.name).map_or_else(|| short(&game.name), |g| g.name()),
                    game,
                    since: now,
                    away: true,
                    looked: now,
                    hungry: HashSet::new(),
                    freed: HashMap::new(),
                    held: BTreeSet::new(),
                    refused: HashSet::new(),
                });
            }
            if let Some(session) = &mut state.session {
                tick.changed |= session.away;
                session.away = false;
                session.looked = now;
            }
            let before = state.held.len();
            self.hold(state, &programs);
            tick.changed |= state.held.len() != before;
        } else {
            if let Some(session) = &mut state.session {
                tick.changed |= !session.away;
                session.away = true;
            }
            if state.candidate.is_none() {
                state.settled = Some((front, now));
            }
            let playing = state.session.is_some();
            self.free(state, |held| !playing || held.how != How::Boost);
        }
        tick
    }

    /// O jogo fechou: solta tudo e guarda o resumo.
    fn finish(&self, state: &mut State, now: u64) {
        self.free(state, |_| true);
        let Some(session) = state.session.take() else {
            return;
        };
        let mut held: Vec<String> = session.held.iter().cloned().collect();
        held.sort_by_key(|name| name.to_lowercase());
        state.config.last = Some(Last {
            minutes: now.saturating_sub(session.since) / 60_000,
            freed_mb: session.freed.values().sum(),
            exe: session.game.name,
            name: session.name,
            held,
        });
        if let Err(error) = state.config.save(&self.data) {
            tracing::warn!("{error}");
        }
    }

    pub fn view(&self) -> GuardView {
        // A lista de programas demora mais, então vem antes de segurar o estado.
        let programs = self.desk.programs().unwrap_or_default();
        let state = self.lock();
        let family = state
            .session
            .as_ref()
            .map(|session| family(&session.game, &programs))
            .unwrap_or_default();
        let mut seen: BTreeMap<String, ProgramView> = BTreeMap::new();
        for program in &programs {
            if untouchable(program)
                || family.contains(&program.id)
                || state.config.is_game(program) == Some(true)
                    && !state
                        .config
                        .games
                        .contains_key(&program.name.to_lowercase())
            {
                continue;
            }
            seen.entry(program.name.to_lowercase())
                .or_insert_with(|| ProgramView {
                    name: short(&program.name),
                    exe: program.name.clone(),
                    ram_mb: 0,
                    care: state.config.care(&program.name).unwrap_or(Care::Leave),
                    chosen: state
                        .config
                        .programs
                        .contains_key(&program.name.to_lowercase()),
                })
                .ram_mb += program.ram_mb;
        }
        let mut shown: Vec<ProgramView> = seen
            .into_values()
            .map(|mut view| {
                if !view.chosen
                    && view.care == Care::Leave
                    && view.ram_mb >= HUNGRY_RAM_MB
                    && state.config.care(&view.exe).is_none()
                {
                    view.care = Care::Slow;
                }
                view
            })
            .filter(|view| view.chosen || view.care != Care::Leave || view.ram_mb >= SHOWN_RAM_MB)
            .collect();
        shown.sort_by_key(|view| std::cmp::Reverse(view.ram_mb));

        let playing = state.session.as_ref().map(|session| {
            let mut held: BTreeMap<String, HeldView> = BTreeMap::new();
            for item in state.held.iter().filter(|item| item.how != How::Boost) {
                let view = held
                    .entry(item.name.to_lowercase())
                    .or_insert_with(|| HeldView {
                        name: short(&item.name),
                        how: Care::Slow,
                        count: 0,
                    });
                view.count += 1;
                if item.how == How::Freeze {
                    view.how = Care::Stop;
                }
            }
            Playing {
                name: session.name.clone(),
                exe: session.game.name.clone(),
                away: session.away,
                freed_mb: session.freed.values().sum(),
                held: held.into_values().collect(),
            }
        });
        GuardView {
            on: state.config.on,
            auto_light: state.config.auto_light,
            playing,
            last: state.config.last.clone(),
            programs: shown,
            lightened: state.lightened.iter().cloned().collect(),
            cores: self.desk.cores(),
        }
    }

    /// Muda uma escolha. Solta tudo para a próxima volta já valer com ela.
    fn change(&self, change: impl FnOnce(&mut Config)) -> Result<()> {
        let mut state = self.lock();
        change(&mut state.config);
        state.settled = None;
        self.free(&mut state, |_| true);
        if let Some(session) = &mut state.session {
            session.away = true;
        }
        if !state.config.on {
            state.session = None;
            state.candidate = None;
        }
        state.config.save(&self.data)
    }

    pub fn set_on(&self, on: bool) -> Result<()> {
        self.change(|config| config.on = on)
    }

    /// `None` volta ao de costume.
    pub fn choose(&self, exe: &str, care: Option<Care>) -> Result<()> {
        let name = exe.to_lowercase();
        self.change(|config| {
            match care {
                Some(care) => config.programs.insert(name, care),
                None => config.programs.remove(&name),
            };
        })
    }

    /// Diz se um programa é um jogo. `None` volta a decidir sozinho.
    pub fn mark_game(&self, exe: &str, is_game: Option<bool>) -> Result<()> {
        let name = exe.to_lowercase();
        let saved = self.change(|config| {
            match is_game {
                Some(is_game) => config.games.insert(name, is_game),
                None => config.games.remove(&name),
            };
        });
        if is_game == Some(false) {
            self.release();
        }
        saved
    }

    pub fn set_auto_light(&self, on: bool) -> Result<()> {
        let mut state = self.lock();
        state.config.auto_light = on;
        if !on {
            state.lightened.clear();
        }
        state.config.save(&self.data)
    }

    pub fn set_strong_gpu(&self, on: bool) -> Result<()> {
        let mut state = self.lock();
        if state.config.strong_gpu == on {
            return Ok(());
        }
        state.config.strong_gpu = on;
        state.config.save(&self.data)
    }

    pub fn wants_strong_gpu(&self) -> bool {
        let state = self.lock();
        state.config.on && state.config.strong_gpu
    }

    pub fn is_on(&self) -> bool {
        self.lock().config.on
    }

    /// Há um jogo aberto, na frente ou não?
    pub fn is_playing(&self) -> bool {
        self.lock().session.is_some()
    }

    pub fn is_auto_light(&self) -> bool {
        let state = self.lock();
        state.config.on && state.config.auto_light
    }

    /// O modo leve deve entrar sozinho neste jogo?
    pub fn wants_light(&self, game: &GameId) -> bool {
        let state = self.lock();
        state.config.on
            && state.config.auto_light
            && state.session.is_none()
            && !state.config.without_light.contains(&game.key())
    }

    /// Lembra se a pessoa quer o modo leve neste jogo.
    pub fn remember_light(&self, game: &GameId, wanted: bool) -> Result<()> {
        let mut state = self.lock();
        let changed = if wanted {
            state.config.without_light.remove(&game.key())
        } else {
            state.config.without_light.insert(game.key())
        };
        if changed {
            state.config.save(&self.data)?;
        }
        Ok(())
    }

    pub fn note_light(&self, game: &GameId) {
        self.lock().lightened.insert(game.name());
    }
}
