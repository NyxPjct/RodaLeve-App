//! Procura, no GitHub, uma versão nova do próprio Smoth RunVoice e baixa o instalador dela.

use crate::download::{self, DownloadError, Package};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Onde ficam as versões.
#[derive(Debug, Clone)]
pub struct Source {
    latest: String,
    files: String,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("Não consegui procurar versão nova. Confira a internet e tente mais tarde.")]
    Network(#[from] reqwest::Error),
    #[error("A versão nova foi publicada com defeito, então não vou instalar.")]
    BadRelease,
}

/// Uma versão mais nova que a instalada.
#[derive(Debug, Clone, Serialize)]
pub struct News {
    pub version: String,
    /// O que mudou, escrito por quem publicou.
    pub notes: String,
    #[serde(skip)]
    package: Package,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// `sha256:` e a conta feita pelo GitHub quando recebeu o arquivo.
    digest: Option<String>,
}

/// Nome do instalador em cada versão publicada.
const INSTALLER: &str = "Smoth-RunVoice-Setup.exe";

impl Source {
    /// `api` e `site` são os endereços do GitHub.
    pub fn new(api: &str, site: &str, repository: &str) -> Self {
        Self {
            latest: format!("{api}/repos/{repository}/releases/latest"),
            files: format!("{site}/{repository}/releases/download/"),
        }
    }

    /// O repositório em que esta versão foi montada. `None`: foi montada fora dele.
    pub fn built_in() -> Option<Self> {
        // As mesmas variáveis que o GitHub define quando monta o programa.
        let repository = option_env!("GITHUB_REPOSITORY").filter(|name| !name.is_empty())?;
        Some(Self::new(
            option_env!("GITHUB_API_URL").unwrap_or("https://api.github.com"),
            option_env!("GITHUB_SERVER_URL").unwrap_or("https://github.com"),
            repository,
        ))
    }
}

/// `v0.5.0` ou `0.5.0`.
fn number(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.strip_prefix('v').unwrap_or(version).split('.');
    let mut next = || parts.next()?.parse().ok();
    let number = [next()?, next()?, next()?];
    parts.next().is_none().then_some(number)
}

/// A versão publicada por último, se for mais nova que `current`.
pub async fn newer(source: &Source, current: &str) -> Result<Option<News>, UpdateError> {
    let response = download::http_client()
        // O GitHub recusa pedidos sem nome.
        .user_agent("SmothRunVoice")
        .build()?
        .get(&source.latest)
        .send()
        .await?;
    // Nada publicado ainda.
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let body = response.error_for_status()?.bytes().await?;
    let release: Release = serde_json::from_slice(&body).map_err(|_| UpdateError::BadRelease)?;
    let found = number(&release.tag_name).ok_or(UpdateError::BadRelease)?;
    if number(current).is_some_and(|current| found <= current) {
        return Ok(None);
    }
    let package = release
        .assets
        .into_iter()
        .find(|asset| asset.name == INSTALLER)
        .and_then(|asset| {
            let url = asset.browser_download_url;
            let inside = url.strip_prefix(&source.files)?;
            let sha256 = asset.digest?.strip_prefix("sha256:")?.to_owned();
            (!inside.contains("..")).then(|| Package {
                url,
                sha256,
                exe: INSTALLER.to_owned(),
                zipped: false,
            })
        })
        .ok_or(UpdateError::BadRelease)?;
    Ok(Some(News {
        version: found.map(|part| part.to_string()).join("."),
        notes: release.body.unwrap_or_default(),
        package,
    }))
}

impl News {
    /// Deixa o instalador pronto em `folder`, já conferido.
    pub async fn download(
        &self,
        folder: &Path,
        progress: impl Fn(u64, Option<u64>),
    ) -> Result<PathBuf, DownloadError> {
        download::ensure(&self.package, folder, progress).await
    }
}
