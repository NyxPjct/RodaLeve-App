//! Junta tudo o que a tela precisa.

use crate::{
    exam::{self, Part, Stick},
    facts,
    fps::{Fps, Log, Measures},
    games::{Folders, GameId, Level},
    hardware::Pc,
    light::{Light, LightError},
    monster::{Monster, MonsterError, MonsterView},
    process::{self, Process},
    system::{System, Windows},
    verdict::{Verdict, judge},
};
use serde::Serialize;
use std::{io, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Feche o {} antes. Ele regrava as configurações quando fecha.", .0.name())]
    Open(GameId),
    #[error("Abra o {}, entre no jogo ou no servidor e volte aqui para medir.", .0.name())]
    NotOpen(GameId),
    #[error(transparent)]
    Light(#[from] LightError),
    #[error(transparent)]
    Monster(#[from] MonsterError),
    #[error("Não consegui acessar os dados do RodaLeve: {0}")]
    Io(#[from] io::Error),
}

type Result<T> = std::result::Result<T, EngineError>;
type FindProcesses = Box<dyn Fn(&[&str]) -> io::Result<Vec<Process>> + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
pub struct PcView {
    pub ram_gb: u32,
    pub cpu: String,
    pub gpu: Option<String>,
    /// `None` quando a placa divide a memória do PC.
    pub vram_gb: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GameView {
    pub id: GameId,
    pub name: &'static str,
    /// Já foi aberto neste PC, então tem configurações para mudar.
    pub found: bool,
    pub open: bool,
    pub verdict: Option<Verdict>,
    pub level: Option<Level>,
    /// `false`: o jogo trocou parte do que o modo leve tinha mudado.
    pub holds: bool,
    pub measures: Measures,
    pub gain: Option<i32>,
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
}

/// Um jogo aberto, pronto para medir, e o nível em uso nele.
#[derive(Debug, Clone)]
pub struct Target {
    pub game: GameId,
    pub programs: Vec<String>,
    pub level: Option<Level>,
}

pub struct Engine {
    light: Light,
    monster: Monster,
    data: PathBuf,
    pc: Option<Pc>,
    measures: PathBuf,
    find: FindProcesses,
}

impl Engine {
    pub fn new(folders: Folders, data: PathBuf, pc: io::Result<Pc>) -> Self {
        let pc = pc
            .inspect_err(|error| tracing::warn!("PC não analisado: {error}"))
            .ok();
        Self {
            measures: data.join("medidas.json"),
            light: Light::new(folders, data.clone()),
            monster: Monster::new(Box::new(Windows), data.clone()),
            data,
            pc,
            find: Box::new(process::find),
        }
    }

    /// Troca a busca de programas abertos.
    pub fn with_processes(
        mut self,
        find: impl Fn(&[&str]) -> io::Result<Vec<Process>> + Send + Sync + 'static,
    ) -> Self {
        self.find = Box::new(find);
        self
    }

    /// Troca o Windows em que o Modo Monstro mexe.
    pub fn with_system(mut self, system: Box<dyn System>) -> Self {
        self.monster = Monster::new(system, self.data.clone());
        self
    }

    fn is_open(&self, game: GameId) -> io::Result<bool> {
        Ok(!(self.find)(game.processes())?.is_empty())
    }

    /// Medidas são só um registro: se o arquivo estragar, começa de novo.
    fn log(&self) -> Log {
        Log::load(&self.measures)
            .inspect_err(|error| tracing::warn!("medidas ilegíveis: {error}"))
            .unwrap_or_default()
    }

    pub fn view(&self) -> Result<View> {
        let log = self.log();
        let games = GameId::ALL
            .into_iter()
            .map(|id| {
                let state = self
                    .light
                    .level(id)
                    .and_then(|level| Ok((level, self.light.holds(id)?)));
                let problem = state.as_ref().err().map(ToString::to_string);
                let (level, holds) = state.unwrap_or_default();
                Ok(GameView {
                    id,
                    name: id.name(),
                    found: self.light.is_found(id),
                    open: self.is_open(id)?,
                    verdict: self.pc.as_ref().map(|pc| judge(id, pc)),
                    level,
                    holds,
                    problem,
                    measures: log.get(id),
                    gain: log.gain(id),
                })
            })
            .collect::<Result<_>>()?;
        let pc = self.pc.as_ref().map(|pc| PcView {
            ram_gb: pc.ram_gb(),
            cpu: pc.cpu.clone(),
            gpu: pc.best_gpu().map(|gpu| gpu.name.clone()),
            vram_gb: pc.vram_gb(),
        });
        Ok(View { pc, games })
    }

    fn check_closed(&self, game: GameId) -> Result<()> {
        if self.is_open(game)? {
            Err(EngineError::Open(game))
        } else {
            Ok(())
        }
    }

    pub fn install(&self, game: GameId, level: Level) -> Result<()> {
        self.check_closed(game)?;
        Ok(self
            .light
            .apply(game, level, self.pc.as_ref().and_then(Pc::vram_gb))?)
    }

    pub fn undo(&self, game: GameId) -> Result<()> {
        self.check_closed(game)?;
        Ok(self.light.undo(game)?)
    }

    pub fn to_measure(&self, game: GameId) -> Result<Target> {
        let mut programs: Vec<String> = (self.find)(game.measured())?
            .into_iter()
            .map(|process| process.name)
            .collect();
        programs.sort();
        programs.dedup();
        if programs.is_empty() {
            return Err(EngineError::NotOpen(game));
        }
        Ok(Target {
            game,
            programs,
            level: self.light.level(game)?,
        })
    }

    pub fn record(&self, target: &Target, fps: Fps) -> Result<()> {
        let mut log = self.log();
        log.add(target.game, target.level, fps);
        Ok(log.save(&self.measures)?)
    }

    /// Demora cerca de três segundos. `None`: não deu para analisar este PC.
    pub fn exam(&self) -> Option<Exam> {
        let pc = self.pc.as_ref()?;
        let facts = facts::collect(Some(pc));
        Some(Exam {
            parts: exam::examine(pc, &facts),
            slots: facts.slots,
        })
    }

    fn has_light(&self, game: GameId) -> bool {
        // Registro estragado conta como instalado, para não ser ignorado em silêncio.
        !matches!(self.light.level(game), Ok(None))
    }

    /// Ligado quando existe algo a desfazer, no Windows ou nos jogos.
    pub fn monster(&self) -> Result<MonsterView> {
        let mut view = self.monster.view()?;
        view.on |= GameId::ALL.into_iter().any(|game| self.has_light(game));
        Ok(view)
    }

    /// Prepara o Windows e os jogos escolhidos. Devolve o que não deu certo, sem parar o resto.
    pub fn turn_on(&self, tunings: &[String], games: &[GameId]) -> Result<Vec<String>> {
        let mut problems = self.monster.turn_on(tunings)?;
        for &game in games.iter().filter(|game| !self.has_light(**game)) {
            let level = self
                .pc
                .as_ref()
                .map_or(Level::Lighter, |pc| judge(game, pc).level);
            if let Err(error) = self.install(game, level) {
                problems.push(format!("{}: {error}", game.name()));
            }
        }
        Ok(problems)
    }

    /// Volta tudo o que o RodaLeve mudou, no Windows e nos jogos.
    pub fn turn_off(&self) -> Result<Vec<String>> {
        let mut problems = Vec::new();
        for game in GameId::ALL.into_iter().filter(|game| self.has_light(*game)) {
            if let Err(error) = self.undo(game) {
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
