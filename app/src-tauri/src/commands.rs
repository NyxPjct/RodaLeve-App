//! O que a tela pode pedir. Quem muda algo devolve a situação completa e atual.

use rodaleve_core::{
    download::{self, Package},
    engine::{Engine, Exam, View},
    exam::Link,
    fps,
    games::{GameId, Level},
    monster::MonsterView,
    upscale,
};
use serde::Serialize;
use std::{path::PathBuf, process::Command, sync::Arc};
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
}

impl App {
    pub fn new(engine: Engine, data: PathBuf) -> Self {
        Self {
            engine: Arc::new(engine),
            data,
            changing: Mutex::new(()),
            tools: Mutex::new(()),
        }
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
        #[derive(Clone, Serialize)]
        struct Progress {
            done: u64,
            total: Option<u64>,
        }
        let send = |done, total| {
            let _ = app.emit("download", Progress { done, total });
        };
        download::ensure(&package, &self.data.join(folder), send)
            .await
            .map_err(message)
    }
}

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
                .install(game, level)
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
                .undo(game)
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
        .run(move |engine| engine.to_measure(game).map_err(message))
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
