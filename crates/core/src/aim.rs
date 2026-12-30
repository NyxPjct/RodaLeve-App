//! A meta de quadros por segundo: depois de cada medição, a Supernova decide o que falta mudar.

use crate::{
    fps::{Fps, Limit},
    games::{GameId, Level},
};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

pub const GOALS: RangeInclusive<u32> = 30..=360;
pub const USUAL_GOAL: u32 = 60;

/// A partir daqui a meta está batida: a tela arredonda, e ninguém nota 59 no lugar de 60.
const CLOSE: f64 = 0.97;
/// Com esta folga, vale limitar na meta.
const SPARE: f64 = 1.1;
/// Os piores momentos abaixo disto se sentem como travada.
const STEADY: f64 = 0.7;
/// Faltando mais que isto, um nível só não resolve.
const FAR: f64 = 1.5;

/// O que o modo leve deixa em um jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tune {
    pub level: Level,
    /// Limite de quadros por segundo, para eles saírem no mesmo ritmo.
    #[serde(default)]
    pub cap: Option<u32>,
}

impl From<Level> for Tune {
    fn from(level: Level) -> Self {
        Self { level, cap: None }
    }
}

/// O que fazer depois de uma medição.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "kebab-case")]
pub enum Step {
    /// Bateu a meta, sem quedas grandes.
    Reached,
    /// O ajuste que falta. Só entra com o jogo fechado.
    Next(Tune),
    /// Um limite que não está nas configurações do jogo.
    Capped,
    /// Não há mais o que cortar neste jogo.
    Floor { limit: Option<Limit> },
}

/// O que aconteceu com o ajuste escolhido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Nada a fazer, ou só uma sugestão.
    #[default]
    Idle,
    /// Entra quando o jogo fechar.
    Waiting,
    /// Entrou. Só outra medição diz se bastou.
    Applied,
    /// Não deu para gravar.
    Failed,
}

/// A meta de um jogo e o que a Supernova decidiu na última medição.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aim {
    pub goal: u32,
    pub step: Option<Step>,
    pub status: Status,
}

impl Default for Aim {
    fn default() -> Self {
        Self {
            goal: USUAL_GOAL,
            step: None,
            status: Status::Idle,
        }
    }
}

impl Aim {
    /// A última decisão não vale mais. A meta continua.
    pub fn forget(&mut self) {
        self.step = None;
        self.status = Status::Idle;
    }
}

/// `now`: o que o modo leve já deixou no jogo. `can_cap`: o jogo tem um limite de quadros próprio.
pub fn next(game: &GameId, now: Option<Tune>, can_cap: bool, fps: Fps, goal: u32) -> Step {
    let wanted = f64::from(goal);
    let reached = fps.average >= wanted * CLOSE;
    let steady = fps.worst >= wanted * STEADY;
    if let Some(now) = now.filter(|now| can_cap && now.cap != Some(goal)) {
        let cap = Step::Next(Tune {
            cap: Some(goal),
            ..now
        });
        let spare = fps.average >= wanted * SPARE;
        if spare || reached && !steady || !reached && fps.limit == Some(Limit::Cap) {
            return cap;
        }
    }
    if reached && steady {
        return Step::Reached;
    }
    let levels = &Level::ALL[..=game.floor() as usize];
    let used = now.map_or(0, |now| now.level as usize + 1);
    let deeper = |steps: usize| match levels.get((used + steps - 1).min(levels.len() - 1)) {
        Some(level) if used < levels.len() => Step::Next(Tune {
            level: *level,
            // O limite acompanha a meta, que pode ter mudado depois dele.
            cap: now.and_then(|now| now.cap).map(|_| goal),
        }),
        _ => Step::Floor { limit: fps.limit },
    };
    let last = Level::Lightest as usize + 1;
    match fps.limit {
        Some(Limit::Cap) if !reached => Step::Capped,
        // Abaixo de "O mais leve", quase tudo o que muda é da placa.
        Some(Limit::Cpu) if used >= last => Step::Floor { limit: fps.limit },
        Some(Limit::Cpu) => deeper(last - used),
        Some(Limit::Gpu) if wanted > fps.average * FAR => deeper(2),
        _ => deeper(1),
    }
}
