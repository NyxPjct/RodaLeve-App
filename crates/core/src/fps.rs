//! Mede os quadros por segundo com o PresentMon e compara antes e depois.

use crate::games::{GameId, Level};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

/// Tempo para a pessoa voltar ao jogo depois de clicar em medir.
pub const DELAY_SECONDS: u32 = 15;
pub const MEASURE_SECONDS: u32 = 30;
/// Menos que isso em 30 segundos: o jogo estava parado ou minimizado.
const MIN_FRAMES: usize = 60;
/// Uma pausa maior que isso é a pessoa fora do jogo, e não uma travada.
const MAX_GAP_MS: f64 = 3000.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fps {
    pub average: f64,
    /// Média do 1% de quadros mais lentos: é onde se sente a travada.
    pub worst: f64,
    /// Quem segurou o FPS, quando o medidor informa.
    #[serde(default)]
    pub limit: Option<Limit>,
}

/// O que impede o jogo de desenhar mais quadros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Limit {
    Gpu,
    Cpu,
    /// Limite de FPS ou sincronização com a tela.
    Cap,
}

/// Taxas em que os jogos e as telas costumam ser travados.
const COMMON_CAPS: [f64; 9] = [30.0, 60.0, 75.0, 90.0, 100.0, 120.0, 144.0, 165.0, 240.0];

/// `gpu` e `cpu`: parte do tempo de cada quadro em que trabalharam, de 0 a 1.
fn limit(average: f64, gpu: f64, cpu: f64) -> Limit {
    if gpu >= 0.9 {
        Limit::Gpu
    } else if cpu < 0.8
        || COMMON_CAPS
            .iter()
            .any(|cap| (average / cap - 1.0).abs() < 0.015)
    {
        Limit::Cap
    } else {
        Limit::Cpu
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FpsError {
    #[error(
        "O jogo quase não desenhou nada durante a medição. Deixe o jogo na tela até ela acabar."
    )]
    NoFrames,
    #[error(
        "O jogo ficou parado durante a medição. Volte para ele em até 15 segundos e fique até acabar."
    )]
    Paused,
    #[error("A medição precisa da permissão do Windows. Tente de novo e responda Sim.")]
    Denied,
    #[error("Não consegui medir: {0}")]
    Failed(#[from] io::Error),
}

/// Lê o arquivo do PresentMon. Exige ao menos `min_frames` quadros.
pub fn read_csv(csv: &str, min_frames: usize) -> Result<Fps, FpsError> {
    let mut lines = csv.trim_start_matches('\u{feff}').lines();
    let columns: Vec<&str> = lines.next().unwrap_or_default().split(',').collect();
    let column = |name: &str| columns.iter().position(|c| c.eq_ignore_ascii_case(name));
    let time = column("MsBetweenPresents").or_else(|| column("FrameTime"));
    let (Some(time), Some(window)) = (time, column("SwapChainAddress")) else {
        return Err(FpsError::NoFrames);
    };
    let program = column("ProcessID");
    let any = |names: [&str; 2]| names.into_iter().find_map(&column);
    let (gpu, cpu) = (any(["MsGPUBusy", "GPUBusy"]), any(["MsCPUBusy", "CPUBusy"]));
    // O jogo pode ter outras janelas, ou um iniciador com o mesmo nome: vale a que mais desenhou.
    let mut windows: HashMap<(&str, &str), Vec<[Option<f64>; 3]>> = HashMap::new();
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        let (Some(window), Some(ms)) = (cells.get(window), cells.get(time)) else {
            continue;
        };
        let program = program
            .and_then(|at| cells.get(at))
            .copied()
            .unwrap_or_default();
        if let Ok(ms) = ms.trim().parse::<f64>()
            && ms > 0.0
        {
            let frames = windows.entry((program, window)).or_default();
            // A pausa antes do primeiro quadro aconteceu fora da medição.
            if ms <= MAX_GAP_MS || !frames.is_empty() {
                let number = |at: Option<usize>| cells.get(at?)?.trim().parse::<f64>().ok();
                frames.push([Some(ms), number(gpu), number(cpu)]);
            }
        }
    }
    let window = windows
        .into_values()
        .max_by_key(Vec::len)
        .unwrap_or_default();
    let mut frames: Vec<f64> = window.iter().filter_map(|frame| frame[0]).collect();
    if frames.len() < min_frames.max(1) {
        return Err(FpsError::NoFrames);
    }
    frames.sort_by(|a, b| b.total_cmp(a));
    if frames[0] > MAX_GAP_MS {
        return Err(FpsError::Paused);
    }
    let rate = |frames: &[f64]| 1000.0 * frames.len() as f64 / frames.iter().sum::<f64>();
    let slowest = frames.len().div_ceil(100);
    let average = rate(&frames);
    // Quadros que o medidor não acompanhou ficam de fora, desde que sejam poucos.
    let watched: Vec<[f64; 3]> = window
        .iter()
        .filter_map(|frame| Some([frame[0]?, frame[1]?, frame[2]?]))
        .collect();
    let total = |at: usize| watched.iter().map(|frame| frame[at]).sum::<f64>();
    let limit = (watched.len() * 2 > window.len())
        .then(|| limit(average, total(1) / total(0), total(2) / total(0)));
    Ok(Fps {
        average,
        worst: rate(&frames[..slowest]),
        limit,
    })
}

/// Linha de comando do PresentMon.
pub fn arguments(programs: &[String], csv: &Path) -> String {
    let programs: String = programs
        .iter()
        .map(|name| format!("--process_name \"{name}\" "))
        .collect();
    format!(
        "{programs}--output_file \"{}\" --delay {DELAY_SECONDS} --timed {MEASURE_SECONDS} \
         --terminate_after_timed --no_console_stats --session_name RodaLeve --stop_existing_session",
        csv.display()
    )
}

/// Espera a pessoa voltar ao jogo, mede e devolve o resultado. Bloqueia até acabar.
pub fn measure(presentmon: &Path, programs: &[String], csv: &Path) -> Result<Fps, FpsError> {
    match fs::remove_file(csv) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    run_as_admin(presentmon, &arguments(programs, csv))?;
    let content = match fs::read_to_string(csv) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(io::Error::other("o medidor não gravou nada").into());
        }
        Err(error) => return Err(error.into()),
    };
    let _ = fs::remove_file(csv);
    read_csv(&content, MIN_FRAMES)
}

#[cfg(not(windows))]
fn run_as_admin(_: &Path, _: &str) -> Result<(), FpsError> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "a medição só funciona no Windows",
    )
    .into())
}

/// Abre o programa pedindo a permissão do Windows e espera ele terminar.
#[cfg(windows)]
fn run_as_admin(exe: &Path, arguments: &str) -> Result<(), FpsError> {
    use windows::{
        Win32::{
            Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0},
            System::Threading::WaitForSingleObject,
            UI::{
                Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
                WindowsAndMessaging::SW_HIDE,
            },
        },
        core::{HSTRING, PCWSTR, w},
    };

    let (exe, arguments) = (HSTRING::from(exe), HSTRING::from(arguments));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: os textos vivem até o fim da função, e o processo é fechado no fim.
    unsafe {
        ShellExecuteExW(&mut info).map_err(|error| {
            if error.code() == ERROR_CANCELLED.to_hresult() {
                FpsError::Denied
            } else {
                FpsError::Failed(error.into())
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err(io::Error::other("o medidor não abriu").into());
        }
        let limit = (DELAY_SECONDS + MEASURE_SECONDS + 60) * 1000;
        let ended = WaitForSingleObject(info.hProcess, limit);
        let _ = CloseHandle(info.hProcess);
        if ended != WAIT_OBJECT_0 {
            return Err(io::Error::other("o medidor demorou demais").into());
        }
    }
    Ok(())
}

/// Última medição de um jogo sem e com o modo leve.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Measures {
    pub without: Option<Fps>,
    pub with: Option<Fps>,
    /// Nível em uso na medição com o modo leve.
    pub level: Option<Level>,
}

#[derive(Debug, Default)]
pub struct Log(HashMap<GameId, Measures>);

impl Log {
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(Self(serde_json::from_slice(&bytes)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside: PathBuf = path.with_extension("parcial");
        fs::write(&beside, serde_json::to_vec_pretty(&self.0)?)?;
        fs::rename(&beside, path)
    }

    pub fn get(&self, game: GameId) -> Measures {
        self.0.get(&game).cloned().unwrap_or_default()
    }

    pub fn add(&mut self, game: GameId, level: Option<Level>, fps: Fps) {
        let measures = self.0.entry(game).or_default();
        match level {
            None => measures.without = Some(fps),
            Some(level) => {
                measures.with = Some(fps);
                measures.level = Some(level);
            }
        }
    }

    /// Ganho em porcentagem, quando há as duas medições.
    pub fn gain(&self, game: GameId) -> Option<i32> {
        let measures = self.0.get(&game)?;
        let (without, with) = (measures.without?, measures.with?);
        Some(((with.average / without.average - 1.0) * 100.0).round() as i32)
    }
}
