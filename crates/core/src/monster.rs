//! O Modo Monstro: prepara o Windows para jogar e sabe voltar atrás.

use crate::{
    light::{self, LightError},
    system::{RUN, Slot, System, Value},
};
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf};

const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Do mesmo jeito que o Gerenciador de Tarefas marca um programa pausado. Os 8 bytes finais são a
/// data, que ele só mostra.
const PAUSED: [u8; 12] = [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// O nome do RodaLeve na lista do que abre com o Windows. O desinstalador apaga este mesmo nome.
const SELF: &str = "RodaLeve";
/// Abre só o vigia, sem janela.
pub const HIDDEN: &str = "--vigia";
const STARTUP: &str = "abrir-sozinho";
const DIRECTX: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const FAST_WINDOW: &str = "SwapEffectUpgradeEnable";
const STRONG_GPU: &str = "GpuPreference";

/// Pesam na inicialização e ninguém sente falta: abrem normalmente quando a pessoa quiser.
const HEAVY_STARTUP: [&str; 16] = [
    "discord",
    "steam",
    "epicgames",
    "spotify",
    "operabrowser",
    "operagx",
    "microsoftedge",
    "googlechrome",
    "teams",
    "msteams",
    "com.squirrel.teams",
    "battle.net",
    "riotclient",
    "ubisoft",
    "utorrent",
    "skype",
];

#[derive(Debug, thiserror::Error)]
pub enum MonsterError {
    #[error(
        "O registro do Modo Monstro estragou, então não mexi em nada. Os ajustes continuam nas Configurações do Windows."
    )]
    BrokenRecord,
    #[error(transparent)]
    File(#[from] LightError),
    #[error("Não consegui guardar o ajuste: {0}")]
    Save(#[from] io::Error),
}

type Result<T> = std::result::Result<T, MonsterError>;

#[derive(Debug, Clone, Serialize)]
pub struct Tuning {
    pub id: String,
    pub name: String,
    pub about: &'static str,
    /// O Windows já está assim.
    pub done: bool,
    /// Vem marcado para a pessoa.
    pub suggested: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonsterView {
    /// Existe algo a desfazer.
    pub on: bool,
    pub tunings: Vec<Tuning>,
    pub problem: Option<String>,
}

/// Uma mudança feita, com o que é preciso para voltar.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Change {
    slot: Slot,
    old: Option<Value>,
    new: Value,
}

struct Plan {
    id: String,
    name: String,
    about: &'static str,
    suggested: bool,
    changes: Vec<(Slot, Value)>,
}

pub struct Monster {
    system: Box<dyn System>,
    data: PathBuf,
    /// Onde o RodaLeve está instalado.
    program: Option<PathBuf>,
}

fn user(key: &str, name: &str, value: u32) -> (Slot, Value) {
    let (key, name) = (key.to_owned(), name.to_owned());
    (Slot::User { key, name }, Value::Number(value))
}

/// Tira o código que alguns programas põem no fim do nome, como `Navegador_5EFC0ECB77A7585F`.
fn readable(name: &str) -> &str {
    match name.rsplit_once('_') {
        Some((start, code))
            if !start.is_empty()
                && code.len() >= 16
                && code.chars().all(|c| c.is_ascii_hexdigit()) =>
        {
            start
        }
        _ => name,
    }
}

/// Troca um dos ajustes de um texto como `A=1;B=0;` e mantém os outros.
fn with_setting(text: &str, name: &str, value: &str) -> String {
    text.split(';')
        .filter(|item| !item.trim().is_empty())
        .filter(|item| item.split('=').next().map(str::trim) != Some(name))
        .chain([format!("{name}={value}").as_str()])
        .map(|item| format!("{item};"))
        .collect()
}

/// O ajuste já vale o que se quer?
fn already(slot: &Slot, now: Option<&Value>, wanted: &Value) -> bool {
    match (slot, now) {
        (Slot::PowerPlan, Some(Value::Text(plan))) => {
            [HIGH_PERFORMANCE, ULTIMATE_PERFORMANCE].contains(&plan.as_str())
        }
        // Número ímpar no começo: pausado, qualquer que seja a data.
        (_, Some(Value::Bytes(bytes))) => bytes.first().is_some_and(|first| first % 2 == 1),
        // O modo de jogo já vem ligado quando ninguém mexeu nele.
        (Slot::User { name, .. }, None) => name == "AutoGameModeEnabled",
        (_, now) => now == Some(wanted),
    }
}

/// Onde o Windows guarda que o RodaLeve abre com ele.
fn startup() -> Slot {
    Slot::User {
        key: RUN.to_owned(),
        name: SELF.to_owned(),
    }
}

impl Monster {
    pub fn new(system: Box<dyn System>, data: PathBuf) -> Self {
        let program = std::env::current_exe().ok();
        Self {
            system,
            data,
            program,
        }
    }

    pub fn with_program(mut self, program: PathBuf) -> Self {
        self.program = Some(program);
        self
    }

    fn path(&self) -> PathBuf {
        self.data.join("modo-monstro.json")
    }

    fn record(&self) -> Result<Vec<Change>> {
        let Some(bytes) = light::read(&self.path())? else {
            return Ok(Vec::new());
        };
        serde_json::from_slice(&bytes).map_err(|error| {
            tracing::warn!("registro ilegível: {error}");
            MonsterError::BrokenRecord
        })
    }

    fn save(&self, changes: &[Change]) -> Result<()> {
        std::fs::create_dir_all(&self.data)?;
        let bytes = if changes.is_empty() {
            None
        } else {
            Some(serde_json::to_vec(changes).map_err(io::Error::from)?)
        };
        Ok(light::put(&self.path(), bytes.as_deref())?)
    }

    fn plans(&self) -> Vec<Plan> {
        let plan = |id: &str, name: &str, about, changes| Plan {
            id: id.to_owned(),
            name: name.to_owned(),
            about,
            suggested: true,
            changes,
        };
        let capture = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
        let mut plans = vec![
            Plan {
                suggested: !self.system.is_laptop(),
                ..plan(
                    "energia",
                    "Energia no máximo",
                    "O processador para de economizar no meio do jogo. Gasta um pouco mais de luz.",
                    vec![(Slot::PowerPlan, Value::Text(HIGH_PERFORMANCE.to_owned()))],
                )
            },
            plan(
                "gravacao",
                "Parar a gravação escondida",
                "O Windows para de gravar o jogo por trás. O atalho de gravar a tela da Xbox deixa de funcionar.",
                vec![
                    user(capture, "AppCaptureEnabled", 0),
                    user(capture, "HistoricalCaptureEnabled", 0),
                    user(r"System\GameConfigStore", "GameDVR_Enabled", 0),
                ],
            ),
            plan(
                "modo-jogo",
                "Prioridade para o jogo",
                "Liga o Modo de Jogo, que segura atualizações e tarefas do Windows enquanto você joga.",
                vec![user(
                    r"Software\Microsoft\GameBar",
                    "AutoGameModeEnabled",
                    1,
                )],
            ),
            plan(
                "transparencia",
                "Janelas sem transparência",
                "Tira o efeito de vidro do Windows, que gasta placa de vídeo à toa.",
                vec![user(
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "EnableTransparency",
                    0,
                )],
            ),
        ];
        let slot = Slot::User {
            key: DIRECTX.to_owned(),
            name: "DirectXUserGlobalSettings".to_owned(),
        };
        let now = match self.system.read(&slot) {
            Ok(Some(Value::Text(text))) => text,
            _ => String::new(),
        };
        let wanted = if now.contains(&format!("{FAST_WINDOW}=1")) {
            now
        } else {
            with_setting(&now, FAST_WINDOW, "1")
        };
        plans.push(plan(
            "janela",
            "Jogo em janela pelo caminho rápido",
            "No Windows 11, jogos em janela sem borda respondem mais rápido. No Windows 10 não muda nada.",
            vec![(slot, Value::Text(wanted))],
        ));
        if let Some(program) = &self.program {
            plans.push(plan(
                STARTUP,
                "Vigia abre com o Windows",
                "Fica só perto do relógio, sem abrir janela.",
                vec![(
                    startup(),
                    Value::Text(format!("\"{}\" {HIDDEN}", program.display())),
                )],
            ));
        }
        let mut programs = self.system.startup().unwrap_or_else(|error| {
            tracing::warn!("inicialização não lida: {error}");
            Vec::new()
        });
        programs.retain(|name| name != SELF);
        plans.extend(programs.into_iter().map(|name| {
            let plain = name.to_lowercase().replace(' ', "");
            Plan {
                id: format!("inicio:{name}"),
                suggested: HEAVY_STARTUP.iter().any(|heavy| plain.starts_with(heavy)),
                about: "",
                changes: vec![(
                    Slot::User {
                        key: APPROVED.to_owned(),
                        name: name.clone(),
                    },
                    Value::Bytes(PAUSED.to_vec()),
                )],
                name: readable(&name).to_owned(),
            }
        }));
        plans
    }

    pub fn view(&self) -> Result<MonsterView> {
        let (on, problem) = match self.record() {
            Ok(changes) => (!changes.is_empty(), None),
            Err(error) => (false, Some(error.to_string())),
        };
        let tunings = self
            .plans()
            .into_iter()
            .map(|plan| Tuning {
                done: plan.changes.iter().all(|(slot, wanted)| {
                    self.system
                        .read(slot)
                        .is_ok_and(|now| already(slot, now.as_ref(), wanted))
                }),
                id: plan.id,
                name: plan.name,
                about: plan.about,
                suggested: plan.suggested,
            })
            .collect();
        Ok(MonsterView {
            on,
            tunings,
            problem,
        })
    }

    /// Faz os ajustes escolhidos. Devolve o que o Windows recusou, sem parar os outros.
    pub fn turn_on(&self, ids: &[String]) -> Result<Vec<String>> {
        let mut record = self.record()?;
        let mut problems = Vec::new();
        for plan in self
            .plans()
            .into_iter()
            .filter(|plan| ids.contains(&plan.id))
        {
            let refused = |error: io::Error| {
                tracing::warn!("{}: {error}", plan.id);
                format!("{}: o Windows não deixou. {error}", plan.name)
            };
            for (slot, new) in &plan.changes {
                let now = match self.system.read(slot) {
                    Ok(now) => now,
                    Err(error) => {
                        problems.push(refused(error));
                        break;
                    }
                };
                if already(slot, now.as_ref(), new) {
                    continue;
                }
                // Se o valor não é o que deixamos, é uma escolha da pessoa: é para ele que se volta.
                record.retain(|change| change.slot != *slot);
                record.push(Change {
                    slot: slot.clone(),
                    old: now,
                    new: new.clone(),
                });
                self.save(&record)?;
                if let Err(error) = self.system.write(slot, Some(new)) {
                    record.pop();
                    self.save(&record)?;
                    problems.push(refused(error));
                    break;
                }
            }
        }
        Ok(problems)
    }

    /// Pede ao Windows para abrir este programa na placa de vídeo mais forte. Vale na próxima vez
    /// que ele abrir. Devolve se mudou algo.
    pub fn use_strong_gpu(&self, program: &str) -> Result<bool> {
        // Os da loja da Microsoft não são achados pela pasta.
        if program.contains(r"\WindowsApps\") {
            return Ok(false);
        }
        let slot = Slot::User {
            key: DIRECTX.to_owned(),
            name: program.to_owned(),
        };
        let old = self.system.read(&slot)?;
        let text = match &old {
            Some(Value::Text(text)) => text.as_str(),
            _ => "",
        };
        // Já está certo, ou foi a pessoa que escolheu nas Configurações do Windows.
        if text.contains(&format!("{STRONG_GPU}=")) {
            return Ok(false);
        }
        let new = Value::Text(with_setting(text, STRONG_GPU, "2"));
        let mut record = self.record()?;
        record.retain(|change| change.slot != slot);
        record.push(Change {
            slot: slot.clone(),
            old,
            new: new.clone(),
        });
        self.save(&record)?;
        if let Err(error) = self.system.write(&slot, Some(&new)) {
            record.pop();
            self.save(&record)?;
            return Err(error.into());
        }
        Ok(true)
    }

    /// O desinstalador de uma versão antiga, usado para atualizar, tira o vigia da inicialização.
    pub fn keep_startup(&self) -> Result<()> {
        let slot = startup();
        let asked = self.record()?.iter().any(|change| change.slot == slot);
        if asked && self.system.read(&slot)?.is_none() {
            self.turn_on(&[STARTUP.to_owned()])?;
        }
        Ok(())
    }

    /// Volta tudo. O que o Windows recusar fica registrado para tentar de novo.
    pub fn turn_off(&self) -> Result<Vec<String>> {
        let mut problems = Vec::new();
        let mut left = Vec::new();
        for change in self.record()? {
            let result = self.system.read(&change.slot).and_then(|now| {
                // A pessoa trocou depois: a escolha dela fica.
                if now.as_ref() != Some(&change.new) {
                    return Ok(());
                }
                self.system.write(&change.slot, change.old.as_ref())
            });
            if let Err(error) = result {
                let what = match &change.slot {
                    Slot::PowerPlan => "Plano de energia",
                    Slot::User { name, .. } => name,
                };
                problems.push(format!("{what}: o Windows não deixou voltar. {error}"));
                left.push(change);
            }
        }
        self.save(&left)?;
        Ok(problems)
    }
}
