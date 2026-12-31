//! Junta tudo o que a tela precisa.

use crate::{
    crash::{self, Crash},
    desk::{self, Desk},
    events::Event,
    exam::{self, Part, Stick},
    facts,
    games::{self, Folders, GameId, Level},
    guard::{Guard, Tick},
    hardware::Pc,
    light::{Light, LightError, Tune},
    monster::{Monster, MonsterError, MonsterView, Tuning},
    process::{self, Process},
    system::{System, Windows},
    verdict::{Verdict, judge},
};
use serde::Serialize;
use std::{
    io,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// Itens do Modo Monstro que não são ajustes do Windows.
pub const GUARD: &str = "vigia";
pub const AUTO_LIGHT: &str = "leve-sozinho";
pub const STRONG_GPU: &str = "placa-forte";

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Feche o {} antes. Ele regrava as configurações quando fecha.", .0.name())]
    Open(GameId),
    #[error(transparent)]
    Light(#[from] LightError),
    #[error(transparent)]
    Monster(#[from] MonsterError),
    #[error("Não consegui acessar os dados do Smoth RunVoice: {0}")]
    Io(#[from] io::Error),
}

type Result<T> = std::result::Result<T, EngineError>;
type FindProcesses = Box<dyn Fn(&[String]) -> io::Result<Vec<Process>> + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
pub struct PcView {
    pub ram_gb: u32,
    pub cpu: String,
    pub gpu: Option<String>,
    /// `None` quando a placa divide a memória do PC.
    pub vram_gb: Option<u32>,
    /// Tem uma placa econômica e outra forte.
    pub two_gpus: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameView {
    pub id: GameId,
    pub name: String,
    /// Já foi aberto neste PC, então tem configurações para mudar.
    pub found: bool,
    pub verdict: Option<Verdict>,
    pub level: Option<Level>,
    /// Quantos por cento dos pontos da tela o jogo desenha com o modo leve; o resto é ampliado.
    pub pixels: Option<u32>,
    /// Algo impede de mexer neste jogo. Os outros continuam funcionando.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub pc: Option<PcView>,
    pub games: Vec<GameView>,
}

/// O resultado do exame do PC.
#[derive(Debug, Clone, Serialize)]
pub struct Exam {
    pub parts: Vec<Part>,
    /// Encaixes de memória da placa-mãe, com `None` nos vazios.
    pub slots: Vec<Option<Stick>>,
    /// Os erros que o Windows anotou nos últimos sete dias.
    pub events: Vec<Event>,
    /// As quedas que os jogos anotaram no mesmo tempo.
    pub crashes: Vec<Crash>,
}

pub struct Engine {
    folders: Folders,
    light: Light,
    monster: Monster,
    guard: Guard,
    /// Uma mudança nos jogos por vez, da tela ou do vigia.
    changing: Mutex<()>,
    data: PathBuf,
    pc: Option<Pc>,
    find: FindProcesses,
}

impl Engine {
    pub fn new(folders: Folders, data: PathBuf, pc: io::Result<Pc>) -> Self {
        let pc = pc
            .inspect_err(|error| tracing::warn!("PC não analisado: {error}"))
            .ok();
        Self {
            light: Light::new(folders.clone(), data.clone()),
            folders,
            monster: Monster::new(Box::new(Windows), data.clone()),
            guard: Guard::new(Box::new(desk::Windows), data.clone()),
            changing: Mutex::new(()),
            data,
            pc,
            find: Box::new(process::find),
        }
    }

    /// Troca a busca de programas abertos.
    pub fn with_processes(
        mut self,
        find: impl Fn(&[String]) -> io::Result<Vec<Process>> + Send + Sync + 'static,
    ) -> Self {
        self.find = Box::new(find);
        self
    }

    /// Troca o Windows em que o Modo Monstro mexe.
    pub fn with_system(mut self, system: Box<dyn System>) -> Self {
        self.monster = Monster::new(system, self.data.clone());
        self
    }

    /// Troca os programas que o vigia vê.
    pub fn with_desk(mut self, desk: Box<dyn Desk>) -> Self {
        self.guard = Guard::new(desk, self.data.clone());
        self
    }

    pub fn guard(&self) -> &Guard {
        &self.guard
    }

    fn change(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Os jogos que ele conhece e os da Unreal achados neste PC.
    fn games(&self) -> Vec<GameId> {
        let mut games = GameId::KNOWN.to_vec();
        games.extend(games::discover(&self.folders));
        games
    }

    fn is_open(&self, game: &GameId) -> io::Result<bool> {
        Ok(!(self.find)(&game.processes())?.is_empty())
    }

    pub fn view(&self) -> View {
        let games = self
            .games()
            .into_iter()
            .map(|id| {
                let level = self.light.level(&id);
                let problem = level.as_ref().err().map(ToString::to_string);
                let level = level.unwrap_or_default();
                GameView {
                    name: id.name(),
                    found: self.light.is_found(&id),
                    verdict: self.pc.as_ref().map(|pc| judge(&id, pc)),
                    level,
                    pixels: level.and_then(|_| self.light.pixels(&id).unwrap_or_default()),
                    problem,
                    id,
                }
            })
            .collect();
        let pc = self.pc.as_ref().map(|pc| PcView {
            ram_gb: pc.ram_gb(),
            cpu: pc.cpu.clone(),
            gpu: pc.best_gpu().map(|gpu| gpu.name.clone()),
            vram_gb: pc.vram_gb(),
            two_gpus: pc.has_two_gpus(),
        });
        View { pc, games }
    }

    fn check_closed(&self, game: &GameId) -> Result<()> {
        if self.is_open(game)? {
            Err(EngineError::Open(game.clone()))
        } else {
            Ok(())
        }
    }

    fn vram_gb(&self) -> Option<u32> {
        self.pc.as_ref().and_then(Pc::vram_gb)
    }

    fn install_now(&self, game: &GameId, tune: impl Into<Tune>) -> Result<()> {
        self.check_closed(game)?;
        Ok(self.light.apply(game, tune, self.vram_gb())?)
    }

    fn undo_now(&self, game: &GameId) -> Result<()> {
        self.check_closed(game)?;
        Ok(self.light.undo(game)?)
    }

    /// A estimativa pelas peças.
    fn best_level(&self, game: &GameId) -> Level {
        self.pc
            .as_ref()
            .map_or(Level::Lighter, |pc| judge(game, pc).level)
    }

    /// Desfaz no Windows o que versões antigas ligavam e esta não liga mais. Chame quando o Smoth RunVoice
    /// abrir. Nos jogos, quem faz isso é [`Self::keep_light`].
    pub fn retire(&self) {
        let _busy = self.change();
        match self.monster.retire() {
            Ok(problems) => problems.iter().for_each(|text| tracing::warn!("{text}")),
            Err(error) => tracing::warn!("ajustes antigos: {error}"),
        }
    }

    /// Com o vigia ligado, ele continua abrindo com o Windows. Chame quando o Smoth RunVoice abrir.
    pub fn keep_startup(&self) {
        let _busy = self.change();
        if self.guard.is_on()
            && let Err(error) = self.monster.keep_startup()
        {
            tracing::warn!("inicialização: {error}");
        }
    }

    /// Uma volta do vigia. Chame a cada segundo.
    pub fn watch(&self) -> Tick {
        let mut tick = self.guard.tick();
        if let Some(program) = &tick.opened
            && self.guard.wants_strong_gpu()
        {
            let _busy = self.change();
            match self.monster.use_strong_gpu(program) {
                Ok(changed) => tick.changed |= changed,
                Err(error) => tracing::warn!("{program}: {error}"),
            }
        }
        tick
    }

    fn has_two_gpus(&self) -> bool {
        self.pc.as_ref().is_some_and(Pc::has_two_gpus)
    }

    /// Deixa o modo leve pronto nos jogos fechados, para já valer quando abrirem. O jogo só lê os
    /// ajustes ao abrir e regrava ao fechar, então é entre um e outro que dá para mexer. Devolve se
    /// mudou algum.
    pub fn keep_light(&self) -> bool {
        let mut changed = false;
        for game in self.games() {
            let outdated = self.light.is_outdated(&game);
            if !(outdated || self.guard.wants_light(&game)) || !self.light.is_found(&game) {
                continue;
            }
            let _busy = self.change();
            let tune = match self.light.tune(&game) {
                Ok(Some(_)) if !outdated && self.light.holds(&game).unwrap_or(true) => continue,
                Ok(tune) => tune.unwrap_or_else(|| self.best_level(&game).into()),
                // Registro estragado: a tela explica.
                Err(_) => continue,
            };
            let done = match self.install_now(&game, tune) {
                // Era só o que esta versão não muda mais.
                Err(EngineError::Light(LightError::NothingToChange)) if outdated => {
                    self.undo_now(&game)
                }
                done => done,
            };
            match done {
                Ok(()) => {
                    if !outdated {
                        self.guard.note_light(&game);
                    }
                    changed = true;
                }
                Err(EngineError::Open(_) | EngineError::Light(LightError::NothingToChange)) => {}
                Err(error) => tracing::warn!("{}: {error}", game.name()),
            }
        }
        changed
    }

    /// Demora cerca de três segundos. `None`: não deu para analisar este PC.
    pub fn exam(&self) -> Option<Exam> {
        let pc = self.pc.as_ref()?;
        let mut facts = facts::collect(Some(pc));
        let now = std::time::UNIX_EPOCH
            .elapsed()
            .map_or(0, |time| time.as_millis() as u64);
        facts.crashes = crash::recent(&self.games(), &self.folders, now);
        Some(Exam {
            parts: exam::examine(pc, &facts),
            slots: facts.slots,
            events: facts.events.unwrap_or_default(),
            crashes: facts.crashes,
        })
    }

    fn has_light(&self, game: &GameId) -> bool {
        // Registro estragado conta como instalado, para não ser ignorado em silêncio.
        !matches!(self.light.level(game), Ok(None))
    }

    /// Ligado quando existe algo a desfazer, no Windows ou nos jogos.
    pub fn monster(&self) -> Result<MonsterView> {
        let mut view = self.monster.view()?;
        let on = self.guard.is_on();
        view.on |= on || self.games().iter().any(|game| self.has_light(game));
        let own = |id: &str, name: &str, about, done| Tuning {
            id: id.to_owned(),
            name: name.to_owned(),
            about,
            done,
            suggested: true,
        };
        view.tunings.splice(
            0..0,
            [
                own(
                    GUARD,
                    "Vigia dos jogos",
                    "Quando qualquer jogo abre, liga a Supernova 5000 e o Kaibam 777 e segura o que gasta por trás.",
                    on,
                ),
                own(
                    AUTO_LIGHT,
                    "Modo leve automático",
                    "Deixa o modo leve pronto antes de o jogo abrir e coloca de volta se o jogo trocar.",
                    self.guard.is_auto_light(),
                ),
            ],
        );
        if self.has_two_gpus() {
            let strong = own(
                STRONG_GPU,
                "Jogos na placa forte",
                "Este PC tem duas placas de vídeo. Cada jogo passa a abrir sempre na mais forte, a partir da segunda vez.",
                self.guard.wants_strong_gpu(),
            );
            view.tunings.insert(2, strong);
        }
        Ok(view)
    }

    /// Prepara o Windows e os jogos escolhidos. Devolve o que não deu certo, sem parar o resto.
    pub fn turn_on(&self, tunings: &[String], games: &[GameId]) -> Result<Vec<String>> {
        let _busy = self.change();
        let mut problems = self.monster.turn_on(tunings)?;
        // Um arquivo que não grava não pode impedir o resto.
        let mut note = |result: std::result::Result<(), LightError>| {
            if let Err(error) = result {
                problems.push(error.to_string());
            }
        };
        let chosen = |id: &str| tunings.iter().any(|tuning| tuning == id);
        if chosen(AUTO_LIGHT) {
            note(self.guard.set_auto_light(true));
        }
        if chosen(STRONG_GPU) {
            note(self.guard.set_strong_gpu(true));
        }
        if [GUARD, AUTO_LIGHT, STRONG_GPU].into_iter().any(chosen) {
            note(self.guard.set_on(true));
        }
        for game in self.games().iter().filter(|game| !self.has_light(game)) {
            let wanted = games.contains(game);
            if self.light.is_found(game)
                && let Err(error) = self.guard.remember_light(game, wanted)
            {
                problems.push(error.to_string());
            }
            if wanted && let Err(error) = self.install_now(game, self.best_level(game)) {
                problems.push(format!("{}: {error}", game.name()));
            }
        }
        problems.dedup();
        Ok(problems)
    }

    /// Volta tudo o que o Smoth RunVoice mudou, no Windows e nos jogos.
    pub fn turn_off(&self) -> Result<Vec<String>> {
        let _busy = self.change();
        let mut problems: Vec<String> = [
            self.guard.set_on(false),
            self.guard.set_auto_light(false),
            self.guard.set_strong_gpu(false),
        ]
        .into_iter()
        .filter_map(|result| result.err().map(|error| error.to_string()))
        .collect();
        problems.dedup();
        for game in self.games().iter().filter(|game| self.has_light(game)) {
            if let Err(error) = self.undo_now(game) {
                problems.push(format!("{}: {error}", game.name()));
            }
        }
        match self.monster.turn_off() {
            Ok(refused) => problems.extend(refused),
            Err(error) => problems.push(error.to_string()),
        }
        Ok(problems)
    }
}
