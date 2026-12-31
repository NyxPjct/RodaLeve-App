//! O que a tela pode pedir. Quem muda algo devolve a situação completa e atual.

use rodaleve_core::{
    download::{self, Package},
    engine::{Engine, Exam, View},
    exam::Link,
    fps,
    games::{GameId, Level},
    guard::{Care, Guard, GuardView},
    light::LightError,
    monster::MonsterView,
    update::{self, News, Source},
    upscale,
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
    data: PathBuf,
    /// Uma mudança por vez.
    changing: Mutex<()>,
    /// Uma medição ou download por vez, sem impedir de desfazer.
    tools: Mutex<()>,
    /// Quando a pessoa chamou a janela pela última vez.
    shown: std::sync::Mutex<Instant>,
}

/// O vigia está ligado, ou um ajuste da Supernova espera um jogo fechar.
pub fn is_needed(engine: &Engine) -> bool {
    engine.guard().is_on() || engine.is_waiting()
}

impl App {
    pub fn new(engine: Arc<Engine>, data: PathBuf) -> Self {
        Self {
            engine,
            data,
            changing: Mutex::new(()),
            tools: Mutex::new(()),
            shown: std::sync::Mutex::new(Instant::now()),
        }
    }

    /// Ainda há trabalho com a janela fechada?
    pub fn is_needed(&self) -> bool {
        is_needed(&self.engine)
    }

    /// A pessoa chamou a janela agora.
    pub fn note_shown(&self) {
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }

    /// A janela está parada há `time`: ninguém a chamou, e ela não espera uma medição, um download
    /// nem uma mudança. O jogo pode continuar na frente enquanto ela ainda está abrindo.
    pub fn is_idle(&self, time: Duration) -> bool {
        let shown = *self.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown.elapsed() >= time && self.tools.try_lock().is_ok() && self.changing.try_lock().is_ok()
    }

    /// Solta tudo o que o vigia segura, e nada mais é segurado.
    pub fn close(&self) {
        self.engine.guard().close();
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

    async fn tool(&self, app: &AppHandle, package: Package, folder: &str) -> Reply<PathBuf> {
        download::ensure(&package, &self.data.join(folder), progress(app))
            .await
            .map_err(message)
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

/// Pasta do instalador da versão nova, dentro da pasta do RodaLeve.
pub const UPDATE: &str = "atualizacao";

fn message(error: impl std::error::Error) -> String {
    tracing::warn!("{error:?}");
    error.to_string()
}

#[tauri::command]
pub async fn view(state: State<'_, App>) -> Reply<View> {
    state.run(|engine| engine.view().map_err(message)).await
}

#[tauri::command]
pub async fn install(state: State<'_, App>, game: GameId, level: Level) -> Reply<View> {
    let _busy = state.changing.lock().await;
    state
        .run(move |engine| {
            engine
                .install(&game, level)
                .and_then(|()| engine.view())
                .map_err(message)
        })
        .await
}

#[tauri::command]
pub async fn undo(state: State<'_, App>, game: GameId) -> Reply<View> {
    let _busy = state.changing.lock().await;
    state
        .run(move |engine| {
            engine
                .undo(&game)
                .and_then(|()| engine.view())
                .map_err(message)
        })
        .await
}

/// Quantos quadros por segundo a pessoa quer neste jogo.
#[tauri::command]
pub async fn set_goal(state: State<'_, App>, game: GameId, goal: u32) -> Reply<View> {
    let _busy = state.changing.lock().await;
    state
        .run(move |engine| {
            engine
                .set_goal(&game, goal)
                .and_then(|()| engine.view())
                .map_err(message)
        })
        .await
}

/// Deixa o jogo como está, sem o ajuste que esperava ele fechar.
#[tauri::command]
pub async fn skip(state: State<'_, App>, game: GameId) -> Reply<View> {
    let _busy = state.changing.lock().await;
    state
        .run(move |engine| {
            engine
                .skip(&game)
                .and_then(|()| engine.view())
                .map_err(message)
        })
        .await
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
        view: engine.view().map_err(message)?,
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

#[tauri::command]
pub async fn measure(app: AppHandle, state: State<'_, App>, game: GameId) -> Reply<View> {
    let _busy = state.tools.lock().await;
    let target = state
        .run(move |engine| engine.to_measure(&game).map_err(message))
        .await?;
    let presentmon = state.tool(&app, Package::presentmon(), "medidor").await?;
    let csv = state.data.join("medicao.csv");
    state
        .run(move |engine| {
            let fps = fps::measure(&presentmon, &target.programs, &csv).map_err(message)?;
            engine
                .record(&target, fps)
                .and_then(|()| engine.view())
                .map_err(message)
        })
        .await
}

#[tauri::command]
pub async fn open_upscaler(app: AppHandle, state: State<'_, App>) -> Reply<()> {
    let _busy = state.tools.lock().await;
    let magpie = state.tool(&app, Package::magpie(), "ampliador").await?;
    let folder = magpie
        .parent()
        .ok_or("pasta do ampliador inválida")?
        .to_owned();
    upscale::prepare(&folder).map_err(message)?;
    Command::new(&magpie)
        .current_dir(folder)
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

/// Baixa a versão nova, abre o instalador dela e sai. O instalador abre o RodaLeve de novo.
#[tauri::command]
pub async fn update(app: AppHandle, state: State<'_, App>) -> Reply<()> {
    let _tools = state.tools.lock().await;
    let news = find_update()
        .await?
        .ok_or("O RodaLeve já está na versão mais nova.")?;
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
