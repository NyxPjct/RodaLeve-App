//! O Modo Monstro: prepara o Windows para jogar e sabe voltar atrás.

use crate::{
    light::{self, LightError},
    system::{RUN, Slot, System, Value},
};
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Do mesmo jeito que o Gerenciador de Tarefas marca um programa pausado. Os 8 bytes finais são a
/// data, que ele só mostra.
const PAUSED: [u8; 12] = [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// O nome do vigia na lista do que abre com o Windows. É o que o programa tinha até a 0.6.0: com outro, quem já
/// ligou ficaria com dois. O desinstalador apaga este mesmo nome.
const SELF: &str = "RodaLeve";
/// O nome do programa, que o modificador de voz usa na mesma lista.
pub(crate) const OWN_NAME: &str = "Smoth RunVoice";
/// Abre só o vigia, sem janela.
pub const HIDDEN: &str = "--vigia";
const STARTUP: &str = "abrir-sozinho";
const DIRECTX: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
/// Onde fica o caminho que os jogos em janela usam para desenhar.
const WINDOWED: &str = "DirectXUserGlobalSettings";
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
    /// Onde o Smoth RunVoice está instalado.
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
        // Número ímpar no começo: pausado, qualquer que seja a data.
        (_, Some(Value::Bytes(bytes))) => bytes.first().is_some_and(|first| first % 2 == 1),
        // O modo de jogo já vem ligado quando ninguém mexeu nele.
        (Slot::User { name, .. }, None) => name == "AutoGameModeEnabled",
        (_, now) => now == Some(wanted),
    }
}

/// Ajustes que o Smoth RunVoice ligava até a 0.5.0. O plano de energia máximo não deixava o processador
/// descansar nem com o Smoth RunVoice fechado, e o outro mudava como os jogos em janela usam a placa.
fn retired(change: &Change) -> bool {
    match &change.slot {
        Slot::PowerPlan => true,
        Slot::User { name, .. } => name == WINDOWED,
    }
}

/// Onde o Windows guarda que o Smoth RunVoice abre com ele.
pub(crate) fn startup() -> Slot {
    Slot::User {
        key: RUN.to_owned(),
        name: SELF.to_owned(),
    }
}

/// O que o Windows roda para abrir só o vigia.
pub(crate) fn start_command(program: &Path) -> Value {
    Value::Text(format!("\"{}\" {HIDDEN}", program.display()))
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
        if let Some(program) = &self.program {
            plans.push(plan(
                STARTUP,
                "Vigia abre com o Windows",
                "Fica só perto do relógio, sem abrir janela.",
                vec![(startup(), start_command(program))],
            ));
        }
        let mut programs = self.system.startup().unwrap_or_else(|error| {
            tracing::warn!("inicialização não lida: {error}");
            Vec::new()
        });
        programs.retain(|name| ![SELF, OWN_NAME].contains(&name.as_str()));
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

    /// Uma atualização pode tirar o vigia da inicialização ou mudar o programa de lugar. A escolha da
    /// pessoa fica.
    pub fn keep_startup(&self) -> Result<()> {
        let slot = startup();
        let mut record = self.record()?;
        let (Some(change), Some(program)) = (
            record.iter_mut().find(|change| change.slot == slot),
            &self.program,
        ) else {
            return Ok(());
        };
        let wanted = start_command(program);
        let now = self.system.read(&slot)?;
        // Depois de uma atualização, o instalador pode já ter apontado para o lugar novo.
        let moved = now.as_ref() == Some(&wanted);
        if !moved && now.is_some_and(|now| now != change.new) {
            return Ok(());
        }
        if change.new != wanted {
            change.new = wanted.clone();
            self.save(&record)?;
        }
        if !moved {
            self.system.write(&slot, Some(&wanted))?;
        }
        Ok(())
    }

    /// Desfaz o que uma versão antiga ligou e esta não liga mais. O resto continua ligado.
    pub fn retire(&self) -> Result<Vec<String>> {
        self.revert(retired)
    }

    /// Volta tudo.
    pub fn turn_off(&self) -> Result<Vec<String>> {
        self.revert(|_| true)
    }

    /// Volta os escolhidos. O que o Windows recusar fica registrado para tentar de novo.
    fn revert(&self, which: impl Fn(&Change) -> bool) -> Result<Vec<String>> {
        let record = self.record()?;
        if !record.iter().any(&which) {
            return Ok(Vec::new());
        }
        let mut problems = Vec::new();
        let mut left = Vec::new();
        for change in record {
            if !which(&change) {
                left.push(change);
                continue;
            }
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
