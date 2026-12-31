//! Lê as quedas que os jogos da Unreal gravam na própria pasta.

use crate::games::{Folders, GameId};
use serde::Serialize;
use std::{cmp::Reverse, fs, time::UNIX_EPOCH};

/// O que derrubou o jogo, pelo que ele mesmo gravou.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    Memory,
    VideoMemory,
    /// A placa de vídeo parou de responder.
    Card,
    Other,
}

/// Uma queda. O arquivo do jogo também guarda nome, conta e pastas da pessoa, que ficam lá.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Crash {
    pub game: String,
    /// Milissegundos desde 1970, no horário universal.
    pub when: u64,
    pub cause: Cause,
    /// Quanto tempo o jogo ficou aberto.
    pub minutes: Option<u64>,
    /// A placa em que ele estava rodando.
    pub card: Option<String>,
    /// A memória do PC na hora da queda.
    pub free_mb: Option<u64>,
    pub total_mb: Option<u64>,
}

const MB: u64 = 1024 * 1024;
const WEEK: u64 = 7 * 24 * 60 * 60 * 1000;
/// De quantos milissegundos o relógio da Unreal, que começa no ano 1, está à frente do de 1970.
const YEAR_ONE: u64 = 62_135_596_800_000;
/// O texto de uma queda tem menos de 1 MB. Muito maior que isso, não é um.
const LARGEST: u64 = 8 * MB;

/// Com letras de fora do inglês no caminho, a Unreal grava com dois bytes por letra.
fn decode(bytes: &[u8]) -> String {
    let Some(wide) = bytes.strip_prefix(&[0xFF, 0xFE]) else {
        return String::from_utf8_lossy(bytes).into_owned();
    };
    let units: Vec<u16> = wide
        .as_chunks()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    String::from_utf16_lossy(&units)
}

/// O jogo pode ter caído no meio da gravação, então um leitor de XML recusaria o arquivo inteiro.
fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text.split_once(&format!("<{name}>"))?.1;
    let value = rest.split_once(&format!("</{name}>"))?.0.trim();
    (!value.is_empty()).then_some(value)
}

fn cause(text: &str) -> Cause {
    let said = ["CrashType", "ErrorMessage"]
        .map(|name| value(text, name).unwrap_or_default().to_lowercase())
        .join(" ");
    let says = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if says(&["out of video memory"]) {
        Cause::VideoMemory
    } else if value(text, "MemoryStats.bIsOOM") == Some("1")
        || says(&["out of memory", "e_outofmemory"])
    {
        Cause::Memory
    } else if says(&["gpucrash", "gpu crash", "dxgi_error", "d3d device"]) {
        Cause::Card
    } else {
        Cause::Other
    }
}

/// `saved`: quando o arquivo foi gravado, para quando ele mesmo não diz.
fn read(game: &GameId, text: &str, saved: u64) -> Crash {
    let number = |name: &str| value(text, name)?.parse::<u64>().ok();
    let mb = |name: &str| number(name).filter(|bytes| *bytes > 0).map(|b| b / MB);
    Crash {
        game: game.name().to_owned(),
        when: number("TimeOfCrash")
            .and_then(|ticks| (ticks / 10_000).checked_sub(YEAR_ONE))
            .unwrap_or(saved),
        cause: cause(text),
        minutes: number("SecondsSinceStart").map(|seconds| seconds / 60),
        card: value(text, "RHI.AdapterName").map(str::to_owned),
        free_mb: mb("MemoryStats.AvailablePhysical"),
        total_mb: mb("MemoryStats.TotalPhysical"),
    }
}

/// As quedas dos últimos sete dias, da mais nova à mais antiga. `now`: milissegundos desde 1970.
pub fn recent(games: &[GameId], folders: &Folders, now: u64) -> Vec<Crash> {
    let mut found = Vec::new();
    for game in games {
        let Some(crashes) = game.crashes(folders) else {
            continue;
        };
        for entry in fs::read_dir(crashes).into_iter().flatten().flatten() {
            let path = entry.path().join("CrashContext.runtime-xml");
            let Ok(about) = fs::metadata(&path) else {
                continue;
            };
            let saved = about
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |time| time.as_millis() as u64);
            if about.len() > LARGEST || saved + WEEK < now {
                continue;
            }
            if let Ok(bytes) = fs::read(&path) {
                found.push(read(game, &decode(&bytes), saved));
            }
        }
    }
    found.retain(|crash: &Crash| crash.when + WEEK >= now);
    found.sort_by_key(|crash| Reverse(crash.when));
    found
}
