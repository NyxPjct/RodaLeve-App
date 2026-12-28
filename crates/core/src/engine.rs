//! Junta tudo o que a tela precisa.

use crate::{
    fps::{Fps, Log, Measures},
    games::{Folders, GameId, Level},
    hardware::Pc,
    light::{Light, LightError},
    process::{self, Process},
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

/// Um jogo aberto, pronto para medir, e o nível em uso nele.
#[derive(Debug, Clone)]
pub struct Target {
    pub game: GameId,
    pub programs: Vec<String>,
    pub level: Option<Level>,
}

pub struct Engine {
    light: Light,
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
            light: Light::new(folders, data),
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
}
