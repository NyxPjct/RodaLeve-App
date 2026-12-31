//! O que a tela pode pedir. Quem muda algo devolve a situação completa e atual.

use rodaleve_core::{
    engine::{Engine, Exam, View},
    exam::Link,
    games::GameId,
    guard::{Care, Guard, GuardView},
    light::LightError,
    monster::MonsterView,
    update::{self, News, Source},
    voice::{Kind, Voice, VoiceError, VoiceView, cable},
};
use serde::Serialize;
use std::{
    path::PathBuf,
    process::Command,
    sync::{Arc, PoisonError},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;

type Reply<T> = Result<T, String>;

pub struct App {
    engine: Arc<Engine>,
    voice: Arc<Voice>,
    data: PathBuf,
    /// Uma mudança por vez.
    changing: Mutex<()>,
    /// Um download por vez, sem impedir de desfazer.
    tools: Mutex<()>,
    /// Quando a pessoa chamou a janela pela última vez.
    shown: std::sync::Mutex<Instant>,
}

impl App {
    pub fn new(engine: Arc<Engine>, voice: Arc<Voice>, data: PathBuf) -> Self {
        Self {
            engine,
            voice,
            data,
            changing: Mutex::new(()),
            tools: Mutex::new(()),
            shown: std::sync::Mutex::new(Instant::now()),
        }
    }

    /// Ainda há trabalho com a janela fechada?
    pub fn is_needed(&self) -> bool {
        self.engine.guard().is_on() || self.voice.is_on()
    }

    /// A pessoa chamou a janela agora.
    pub fn note_shown(&self) {
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    /// A janela está parada há `time`: ninguém a chamou, e ela não espera um download nem uma
    /// mudança. O jogo pode continuar na frente enquanto ela ainda está abrindo.
    pub fn is_idle(&self, time: Duration) -> bool {
        let shown = *self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.elapsed() >= time && self.tools.try_lock().is_ok() && self.changing.try_lock().is_ok()
    }

    /// Solta tudo o que o vigia segura e devolve o microfone de verdade aos jogos.
    pub fn close(&self) {
        self.engine.guard().close();
        self.voice.close();
    }

    /// Muda o modificador de voz e devolve como ele ficou.
    async fn voice(
        &self,
        change: impl FnOnce(&Voice) -> Result<(), VoiceError> + Send + 'static,
    ) -> Reply<VoiceView> {
        let voice = Arc::clone(&self.voice);
        tauri::async_runtime::spawn_blocking(move || {
            change(&voice).map_err(message)?;
            Ok(voice.view())
        })
        .await
        .map_err(message)?
    }

    /// Roda o instalador do microfone virtual e espera ele aparecer, ou sumir.
    async fn cable(&self, app: &AppHandle, install: bool) -> Reply<VoiceView> {
        let _tools = self.tools.lock().await;
        let folder = self.data.join(CABLE);
        let setup = cable::download(&folder, progress(app))
            .await
            .map_err(message)?;
        let view = self
            .voice(move |voice| {
                let done = if install {
                    voice.before_install()?;
                    cable::install(&setup).inspect_err(|_| {
                        let _ = voice.cancel_install();
                    })
                } else {
                    voice.set_on(false)?;
                    cable::remove(&setup)
                };
                done?;
                for _ in 0..20 {
                    if voice.find_cable() == install {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                Ok(())
            })
            .await;
        let _ = std::fs::remove_dir_all(folder);
        view
    }

    /// Muda o vigia e devolve como ele ficou.
    async fn guard(
        &self,
        change: impl FnOnce(&Guard) -> Result<(), LightError> + Send + 'static,
    ) -> Reply<GuardView> {
        self.run(move |engine| {
            change(engine.guard()).map_err(message)?;
            Ok(engine.guard().view())
        })
        .await
    }

    /// Faz fora da linha da tela, para a janela não congelar.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Engine) -> Reply<T> + Send + 'static,
    ) -> Reply<T> {
        let engine = Arc::clone(&self.engine);
        tauri::async_runtime::spawn_blocking(move || work(&engine))
            .await
            .map_err(message)?
    }
}

/// Conta para a tela quanto já baixou.
fn progress(app: &AppHandle) -> impl Fn(u64, Option<u64>) + '_ {
    #[derive(Clone, Serialize)]
    struct Progress {
        done: u64,
        total: Option<u64>,
    }
    move |done, total| {
        let _ = app.emit("download", Progress { done, total });
    }
}

/// Pasta do instalador da versão nova, dentro da pasta do Smoth RunVoice.
pub const UPDATE: &str = "atualizacao";
/// Pasta do instalador do microfone virtual.
const CABLE: &str = "microfone-virtual";

fn message(error: impl std::error::Error) -> String {
    tracing::warn!("{error:?}");
    error.to_string()
}

#[tauri::command]
pub async fn view(state: State<'_, App>) -> Reply<View> {
    state.run(|engine| Ok(engine.view())).await
}

/// Situação depois de ligar ou desligar o Modo Monstro.
#[derive(Serialize)]
pub struct Changed {
    view: View,
    monster: MonsterView,
    problems: Vec<String>,
}

fn changed(engine: &Engine, problems: Vec<String>) -> Reply<Changed> {
    Ok(Changed {
        view: engine.view(),
        monster: engine.monster().map_err(message)?,
        problems,
    })
}

#[tauri::command]
pub async fn exam(state: State<'_, App>) -> Reply<Option<Exam>> {
    state.run(|engine| Ok(engine.exam())).await
}

#[tauri::command]
pub async fn monster(state: State<'_, App>) -> Reply<MonsterView> {
    state.run(|engine| engine.monster().map_err(message)).await
}

#[tauri::command]
pub async fn turn_on(
    state: State<'_, App>,
    tunings: Vec<String>,
    games: Vec<GameId>,
) -> Reply<Changed> {
    let _busy = state.changing.lock().await;
    state
        .run(move |engine| {
            let problems = engine.turn_on(&tunings, &games).map_err(message)?;
            changed(engine, problems)
        })
        .await
}

#[tauri::command]
pub async fn turn_off(state: State<'_, App>) -> Reply<Changed> {
    let _busy = state.changing.lock().await;
    state
        .run(|engine| {
            let problems = engine.turn_off().map_err(message)?;
            changed(engine, problems)
        })
        .await
        // O Modo Monstro tira o programa da inicialização, e a voz ainda precisa dele.
        .inspect(|_| state.voice.keep_startup())
}

#[tauri::command]
pub async fn guard(state: State<'_, App>) -> Reply<GuardView> {
    state.guard(|_| Ok(())).await
}

#[tauri::command]
pub async fn set_guard(state: State<'_, App>, on: bool) -> Reply<GuardView> {
    state.guard(move |guard| guard.set_on(on)).await
}

#[tauri::command]
pub async fn set_auto_light(state: State<'_, App>, on: bool) -> Reply<GuardView> {
    state.guard(move |guard| guard.set_auto_light(on)).await
}

#[tauri::command]
pub async fn choose_care(
    state: State<'_, App>,
    exe: String,
    care: Option<Care>,
) -> Reply<GuardView> {
    state.guard(move |guard| guard.choose(&exe, care)).await
}

#[tauri::command]
pub async fn mark_game(
    state: State<'_, App>,
    exe: String,
    is_game: Option<bool>,
) -> Reply<GuardView> {
    state
        .guard(move |guard| guard.mark_game(&exe, is_game))
        .await
}

#[tauri::command]
pub async fn voice(state: State<'_, App>) -> Reply<VoiceView> {
    state.voice(|_| Ok(())).await
}

#[tauri::command]
pub async fn set_voice(state: State<'_, App>, on: bool) -> Reply<VoiceView> {
    state.voice(move |voice| voice.set_on(on)).await
}

#[tauri::command]
pub async fn choose_voice(state: State<'_, App>, kind: Kind, tone: i8) -> Reply<VoiceView> {
    state.voice(move |voice| voice.choose(kind, tone)).await
}

/// `None`: o microfone que o Windows usa.
#[tauri::command]
pub async fn choose_mic(state: State<'_, App>, mic: Option<String>) -> Reply<VoiceView> {
    state.voice(move |voice| voice.set_mic(mic)).await
}

#[tauri::command]
pub async fn hear_voice(state: State<'_, App>, on: bool) -> Reply<VoiceView> {
    state.voice(move |voice| voice.hear(on)).await
}

/// Baixa o microfone virtual do site da VB-Audio e abre o instalador dela.
#[tauri::command]
pub async fn install_cable(app: AppHandle, state: State<'_, App>) -> Reply<VoiceView> {
    state.cable(&app, true).await
}

#[tauri::command]
pub async fn remove_cable(app: AppHandle, state: State<'_, App>) -> Reply<VoiceView> {
    state.cable(&app, false).await
}

/// O programa da AMD, que vem com o driver.
#[tauri::command]
pub fn open_amd() -> Reply<()> {
    let program = std::path::Path::new(r"C:\Program Files\AMD\CNext\CNext\RadeonSoftware.exe");
    if !program.is_file() {
        return Err(
            "Não achei o AMD Software neste PC. Ele vem junto com o driver, na página da AMD."
                .to_owned(),
        );
    }
    Command::new(program).spawn().map(drop).map_err(message)
}

/// Abre uma das páginas conhecidas; a tela não escolhe o endereço.
#[tauri::command]
pub fn open_link(link: Link) -> Reply<()> {
    Command::new("explorer.exe")
        .arg(link.address())
        .spawn()
        .map(drop)
        .map_err(message)
}

/// A versão instalada.
#[tauri::command]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// `None`: esta já é a mais nova.
#[tauri::command]
pub async fn find_update() -> Reply<Option<News>> {
    let source = Source::built_in().ok_or(
        "Esta cópia foi montada fora do repositório, então não sabe onde procurar versão nova.",
    )?;
    update::newer(&source, version()).await.map_err(message)
}

/// Baixa a versão nova, abre o instalador dela e sai. O instalador abre o Smoth RunVoice de novo.
#[tauri::command]
pub async fn update(app: AppHandle, state: State<'_, App>) -> Reply<()> {
    let _tools = state.tools.lock().await;
    let news = find_update()
        .await?
        .ok_or("O Smoth RunVoice já está na versão mais nova.")?;
    let folder = state.data.join(UPDATE);
    let installer = news
        .download(&folder, progress(&app))
        .await
        .map_err(message)?;
    // Espera terminar uma mudança que esteja no meio.
    let _busy = state.changing.lock().await;
    if state.engine.guard().is_playing() {
        return Err("Feche o jogo antes de atualizar.".to_owned());
    }
    Command::new(&installer)
        // Só uma barra de progresso; mantém os ajustes e os atalhos; abre de novo no fim.
        .args(["/P", "/UPDATE", "/NS", "/R"])
        .current_dir(&folder)
        .spawn()
        .map_err(message)?;
    app.exit(0);
    Ok(())
}
