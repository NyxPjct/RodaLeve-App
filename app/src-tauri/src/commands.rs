//! O que a tela pode pedir. Quem muda algo devolve a situação completa e atual.

use crate::{keys, tray};
use serde::{Deserialize, Serialize};
use smoothvoicer_core::{
    problem::{Code, Problem},
    program::Language,
    update::{self, News, Source},
    voice::{Mine, Voice, VoiceError, VoiceView, cable, sound::Sound},
};
use std::{path::PathBuf, process::Command, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;

type Reply<T> = Result<T, Problem>;

pub struct App {
    voice: Arc<Voice>,
    data: PathBuf,
    /// Um download por vez.
    tools: Mutex<()>,
}

impl App {
    pub fn new(voice: Arc<Voice>, data: PathBuf) -> Self {
        Self {
            voice,
            data,
            tools: Mutex::new(()),
        }
    }

    pub fn voice(&self) -> &Arc<Voice> {
        &self.voice
    }

    /// Ainda há trabalho com a janela fechada? Um atalho também precisa do programa aberto.
    pub fn is_needed(&self) -> bool {
        self.voice.is_on() || !self.voice.keys().is_empty()
    }

    /// Faz fora da linha da tela, para a janela não congelar.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Voice) -> T + Send + 'static,
    ) -> Reply<T> {
        let voice = Arc::clone(&self.voice);
        tauri::async_runtime::spawn_blocking(move || work(&voice))
            .await
            .map_err(other)
    }

    /// Muda a voz e devolve como ela ficou.
    async fn change(
        &self,
        change: impl FnOnce(&Voice) -> Result<(), VoiceError> + Send + 'static,
    ) -> Reply<VoiceView> {
        self.run(move |voice| {
            change(voice).map_err(problem)?;
            Ok(voice.view())
        })
        .await?
    }

    /// Roda o instalador do microfone virtual e espera ele aparecer, ou sumir.
    async fn cable(&self, app: &AppHandle, install: bool) -> Reply<VoiceView> {
        let _tools = self.tools.lock().await;
        let folder = self.data.join(CABLE);
        let setup = cable::download(&folder, progress(app))
            .await
            .map_err(problem)?;
        let view = self
            .change(move |voice| {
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

/// Pasta do instalador da versão nova, dentro da pasta dos ajustes.
pub const UPDATE: &str = "atualizacao";
/// Pasta do instalador do microfone virtual.
const CABLE: &str = "microfone-virtual";

/// Anota no diário o que deu errado e prepara para a tela.
fn problem(error: impl std::error::Error + Into<Problem>) -> Problem {
    tracing::warn!("{error:?}");
    error.into()
}

/// O mesmo, para o que não tem um código.
fn other(error: impl std::error::Error) -> Problem {
    tracing::warn!("{error:?}");
    Code::Other.with(error)
}

#[tauri::command]
pub async fn voice(state: State<'_, App>) -> Reply<VoiceView> {
    state.run(Voice::view).await
}

#[tauri::command]
pub async fn set_language(
    app: AppHandle,
    state: State<'_, App>,
    language: Language,
) -> Reply<VoiceView> {
    let view = state
        .change(move |voice| voice.set_language(language))
        .await?;
    tray::speak(&app, view.language);
    Ok(view)
}

/// O volume da fala, de 0 a 1.
#[tauri::command]
pub async fn level(state: State<'_, App>) -> Reply<f32> {
    Ok(state.voice.level())
}

#[tauri::command]
pub async fn set_voice(state: State<'_, App>, on: bool) -> Reply<VoiceView> {
    state.change(move |voice| voice.set_on(on)).await
}

#[tauri::command]
pub async fn choose_voice(state: State<'_, App>, id: String) -> Reply<VoiceView> {
    state.change(move |voice| voice.choose(&id)).await
}

/// O ajuste fino da voz escolhida, em meios-tons.
#[tauri::command]
pub async fn set_tone(state: State<'_, App>, tone: i8) -> Reply<VoiceView> {
    state.change(move |voice| voice.set_tone(tone)).await
}

#[tauri::command]
pub async fn set_favorite(state: State<'_, App>, id: String, on: bool) -> Reply<VoiceView> {
    state.change(move |voice| voice.set_favorite(&id, on)).await
}

#[tauri::command]
pub async fn set_clean(state: State<'_, App>, on: bool) -> Reply<VoiceView> {
    state.change(move |voice| voice.set_clean(on)).await
}

/// `None`: o microfone que o Windows usa.
#[tauri::command]
pub async fn choose_mic(state: State<'_, App>, mic: Option<String>) -> Reply<VoiceView> {
    state.change(move |voice| voice.set_mic(mic)).await
}

#[tauri::command]
pub async fn hear_voice(state: State<'_, App>, on: bool) -> Reply<VoiceView> {
    state.change(move |voice| voice.hear(on)).await
}

/// A receita de uma voz, para a pessoa partir dela.
#[tauri::command]
pub async fn recipe(state: State<'_, App>, id: String) -> Reply<Option<Sound>> {
    state.run(move |voice| voice.recipe(&id)).await
}

/// Ouve uma voz que ainda não foi guardada. `None`: volta para a escolhida.
#[tauri::command]
pub async fn try_voice(state: State<'_, App>, sound: Option<Sound>) -> Reply<()> {
    state.run(move |voice| voice.try_out(sound)).await
}

#[tauri::command]
pub async fn keep_voice(state: State<'_, App>, mine: Mine) -> Reply<VoiceView> {
    state.change(move |voice| voice.keep_mine(mine)).await
}

#[tauri::command]
pub async fn forget_voice(app: AppHandle, state: State<'_, App>, id: String) -> Reply<VoiceView> {
    state
        .change(move |voice| {
            voice.forget_mine(&id)?;
            // Ela podia ter um atalho.
            keys::listen(&app, voice);
            Ok(())
        })
        .await
}

/// Grava uma frase, no lugar da de antes.
#[tauri::command]
pub async fn record_phrase(state: State<'_, App>) -> Reply<VoiceView> {
    state.change(Voice::record).await
}

#[tauri::command]
pub async fn play_phrase(state: State<'_, App>) -> Reply<VoiceView> {
    state.change(Voice::play).await
}

/// Para de gravar ou de tocar.
#[tauri::command]
pub async fn stop_phrase(state: State<'_, App>) -> Reply<VoiceView> {
    state
        .change(|voice| {
            voice.stop();
            Ok(())
        })
        .await
}

/// A tela vai ler uma combinação de teclas, ou desistiu.
#[tauri::command]
pub async fn read_keys(app: AppHandle, state: State<'_, App>, on: bool) -> Reply<()> {
    state
        .run(move |voice| {
            if on {
                keys::hush(&app);
            } else {
                keys::listen(&app, voice);
            }
        })
        .await
}

/// O atalho de uma voz, de ligar e desligar (`toggle`) ou da próxima favorita (`next`).
#[tauri::command]
pub async fn set_key(
    app: AppHandle,
    state: State<'_, App>,
    what: String,
    key: Option<String>,
) -> Reply<VoiceView> {
    state
        .run(move |voice| {
            let key = key.map(|key| keys::check(&key)).transpose();
            let before = voice.keys();
            let result = key.and_then(|key| {
                voice.set_key(&what, key.clone()).map_err(problem)?;
                let taken = keys::listen(&app, voice);
                match key.filter(|key| taken.contains(key)) {
                    Some(_) => Err(Code::KeyTaken.into()),
                    None => Ok(()),
                }
            });
            if result.is_err() {
                voice.set_keys(before).map_err(problem)?;
                keys::listen(&app, voice);
            }
            result.map(|()| voice.view())
        })
        .await?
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

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Link {
    Cable,
    MicSettings,
    Project,
}

/// Abre uma das páginas conhecidas; a tela não escolhe o endereço.
#[tauri::command]
pub fn open_link(link: Link) -> Reply<()> {
    let address = match link {
        Link::Cable => cable::PAGE,
        Link::MicSettings => "ms-settings:privacy-microphone",
        Link::Project => "https://github.com/NyxPjct/SmoothVoicer",
    };
    Command::new("explorer.exe")
        .arg(address)
        .spawn()
        .map(drop)
        .map_err(other)
}

/// A versão instalada.
#[tauri::command]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// `None`: esta já é a mais nova.
#[tauri::command]
pub async fn find_update() -> Reply<Option<News>> {
    let source = Source::built_in().ok_or(Code::NoSource)?;
    update::newer(&source, version()).await.map_err(problem)
}

/// Baixa a versão nova, abre o instalador dela e sai. O instalador abre o programa de novo.
#[tauri::command]
pub async fn update(app: AppHandle, state: State<'_, App>) -> Reply<()> {
    let _tools = state.tools.lock().await;
    let news = find_update().await?.ok_or(Code::Newest)?;
    let folder = state.data.join(UPDATE);
    let installer = news
        .download(&folder, progress(&app))
        .await
        .map_err(problem)?;
    Command::new(&installer)
        // Só uma barra de progresso; mantém os ajustes e os atalhos; abre de novo no fim.
        .args(["/P", "/UPDATE", "/NS", "/R"])
        .current_dir(&folder)
        .spawn()
        .map_err(other)?;
    app.exit(0);
    Ok(())
}
