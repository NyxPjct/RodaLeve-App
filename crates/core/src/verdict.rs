//! O que esperar de cada jogo neste PC, pelas peças. É uma estimativa.

use crate::{
    games::{GameId, Level},
    hardware::{Pc, to_gb},
};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rating {
    Good,
    Fair,
    Poor,
    Unlikely,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Verdict {
    pub rating: Rating,
    pub reasons: Vec<String>,
    /// Nível indicado para este PC.
    pub level: Level,
}

/// Mínimo e recomendado, em GB.
struct Needs {
    ram: (u32, u32),
    vram: (u32, u32),
}

fn needs(game: &GameId) -> Option<Needs> {
    Some(match game {
        // Requisitos da Rockstar.
        GameId::GtaV => Needs {
            ram: (4, 8),
            vram: (1, 2),
        },
        // support.cfx.re, "FiveM system requirements".
        GameId::FiveM => Needs {
            ram: (8, 16),
            vram: (1, 2),
        },
        // Requisitos oficiais do Hogwarts Legacy, que o ArcaneMP abre.
        GameId::Hogwarts | GameId::ArcaneMp => Needs {
            ram: (16, 16),
            vram: (4, 8),
        },
        GameId::Unreal(_) => return None,
    })
}

/// Sem os requisitos do jogo, olha só para a força da placa.
fn guess(pc: &Pc) -> Verdict {
    let level = match pc.best_gpu() {
        Some(gpu) if gpu.is_integrated() || gpu.is_weak() || gpu.vram_mb < 3_000 => Level::Lightest,
        Some(gpu) if gpu.is_fast() => Level::Light,
        _ => Level::Lighter,
    };
    Verdict {
        rating: Rating::Unknown,
        reasons: Vec::new(),
        level,
    }
}

fn rate(mb: u64, (minimum, recommended): (u32, u32)) -> Rating {
    // Folga de 10%: parte da memória é reservada e some da conta do Windows.
    let has = |gb: f64| mb as f64 >= gb * 1024.0 * 0.9;
    if has(recommended.into()) {
        Rating::Good
    } else if has(minimum.into()) {
        Rating::Fair
    } else if has(f64::from(minimum) / 2.0) {
        Rating::Poor
    } else {
        Rating::Unlikely
    }
}

pub fn judge(game: &GameId, pc: &Pc) -> Verdict {
    let Some(needs) = needs(game) else {
        return guess(pc);
    };
    let mut reasons = Vec::new();

    let ram = rate(pc.ram_mb, needs.ram);
    if ram > Rating::Good {
        let wanted = if ram == Rating::Fair {
            needs.ram.1
        } else {
            needs.ram.0
        };
        let kind = if ram == Rating::Fair {
            "o recomendado é"
        } else {
            "o mínimo é"
        };
        reasons.push(format!(
            "Seu PC tem {} GB de memória e {kind} {wanted} GB.",
            pc.ram_gb()
        ));
    }

    // Uma medição publicada do ArcaneMP 1.15.1 achou de 16,6 a 21 GB, conforme a multidão.
    if *game == GameId::ArcaneMp && pc.ram_gb() < 24 {
        reasons.push(format!(
            "Com muita gente por perto, o ArcaneMP pode passar de 16 GB. Com {} GB, ele pode travar ou fechar por falta de memória.",
            pc.ram_gb()
        ));
    }

    let heavy = matches!(game, GameId::Hogwarts | GameId::ArcaneMp);
    let slow = if heavy {
        Rating::Unlikely
    } else {
        Rating::Poor
    };
    let video = match pc.best_gpu() {
        None => {
            reasons.push("Não reconheci a placa de vídeo.".to_owned());
            Rating::Unknown
        }
        Some(gpu) if gpu.is_integrated() => {
            reasons.push(format!(
                "{} é vídeo integrado, bem mais lento que uma placa.",
                gpu.name
            ));
            slow
        }
        Some(gpu) if gpu.is_weak() => {
            reasons.push(format!("{} é uma placa básica ou antiga.", gpu.name));
            slow
        }
        Some(gpu) => {
            let rating = rate(gpu.vram_mb, needs.vram);
            if rating > Rating::Good {
                let wanted = if rating == Rating::Fair {
                    needs.vram.1
                } else {
                    needs.vram.0
                };
                let kind = if rating == Rating::Fair {
                    "o recomendado é"
                } else {
                    "o mínimo é"
                };
                reasons.push(format!(
                    "A placa de vídeo tem {} GB e {kind} {wanted} GB.",
                    to_gb(gpu.vram_mb)
                ));
                rating
            } else if heavy && !gpu.is_fast() {
                reasons.push(format!(
                    "{} fica abaixo da recomendada para este jogo.",
                    gpu.name
                ));
                Rating::Fair
            } else {
                rating
            }
        }
    };

    let mut rating = ram.max(video);
    if pc.threads < 4 {
        reasons.push("O processador tem poucos núcleos para este jogo.".to_owned());
        rating = rating.max(Rating::Poor);
    }
    let level = match rating {
        Rating::Good => Level::Light,
        Rating::Fair | Rating::Unknown => Level::Lighter,
        Rating::Poor => Level::Lightest,
        // Só o fundo do poço dá alguma chance.
        Rating::Unlikely => Level::Supernova.min(game.floor()),
    };
    Verdict {
        rating,
        reasons,
        level,
    }
}
