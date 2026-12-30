//! Baixa o medidor e o ampliador: versão fixa, conferida por SHA-256.

use sha2::{Digest, Sha256};
use std::{
    fs, io,
    io::Cursor,
    path::{Path, PathBuf},
    time::Duration,
};

const MARKER: &str = ".versao";
const MAX_SIZE: u64 = 300 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Package {
    pub url: String,
    pub sha256: String,
    /// Caminho do programa dentro da pasta.
    pub exe: String,
    /// O download é um zip, ou já é o programa?
    pub zipped: bool,
}

impl Package {
    /// Medidor de quadros por segundo, da Intel (MIT).
    pub fn presentmon() -> Self {
        Self {
            url: "https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe".into(),
            sha256: "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a".into(),
            exe: "PresentMon.exe".into(),
            zipped: false,
        }
    }

    /// Ampliador de imagem (GPL-3.0).
    pub fn magpie() -> Self {
        Self {
            url:
                "https://github.com/Blinue/Magpie/releases/download/v0.12.1/Magpie-v0.12.1-x64.zip"
                    .into(),
            sha256: "8bc8bc233438f546b7996b00b21d7376f4f7d3d8a4940e6a8800babd2225b2de".into(),
            exe: "Magpie.exe".into(),
            zipped: true,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("Não foi possível baixar. Confira a internet e tente de novo.")]
    Network(#[from] reqwest::Error),
    #[error("O arquivo baixado não é o esperado, então foi descartado. Tente de novo.")]
    WrongHash,
    #[error("Não foi possível abrir o arquivo baixado.")]
    BadZip(#[from] zip::result::ZipError),
    #[error("Não foi possível gravar no disco. Confira o espaço livre.")]
    Disk(#[from] io::Error),
}

/// Usa o `ring`, que compila no Windows sem ferramentas extras. Desiste de uma internet parada.
#[allow(deprecated)]
pub(crate) fn http_client() -> reqwest::ClientBuilder {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// O medidor roda como administrador, então é conferido de novo a cada uso.
fn intact(package: &Package, exe: &Path) -> bool {
    if package.zipped {
        return exe.is_file();
    }
    fs::read(exe).is_ok_and(|bytes| hash(&bytes) == package.sha256)
}

async fn fetch(
    package: &Package,
    progress: &impl Fn(u64, Option<u64>),
) -> Result<Vec<u8>, DownloadError> {
    let mut response = http_client()
        .build()?
        .get(&package.url)
        .send()
        .await?
        .error_for_status()?;
    let total = response.content_length();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() as u64 > MAX_SIZE {
            return Err(DownloadError::WrongHash);
        }
        progress(body.len() as u64, total);
    }
    if hash(&body) != package.sha256 {
        return Err(DownloadError::WrongHash);
    }
    Ok(body)
}

fn extract(body: Vec<u8>, to: &Path) -> Result<(), DownloadError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(body))?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(name) = entry.enclosed_name() else {
            return Err(
                zip::result::ZipError::InvalidArchive("caminho fora da pasta".into()).into(),
            );
        };
        let path = to.join(name);
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
        } else {
            fs::create_dir_all(path.parent().unwrap_or(to))?;
            io::copy(&mut entry, &mut fs::File::create(&path)?)?;
        }
    }
    Ok(())
}

/// Deixa o pacote pronto em `dir` e devolve o caminho do executável.
/// `dir` só passa a existir quando está completo.
pub async fn ensure(
    package: &Package,
    dir: &Path,
    progress: impl Fn(u64, Option<u64>),
) -> Result<PathBuf, DownloadError> {
    let exe = dir.join(&package.exe);
    let installed = fs::read_to_string(dir.join(MARKER)).unwrap_or_default();
    if installed == package.sha256 && intact(package, &exe) {
        return Ok(exe);
    }
    let body = fetch(package, &progress).await?;
    let partial = dir.with_extension("parcial");
    let prepare = || -> Result<(), DownloadError> {
        remove_dir(&partial)?;
        fs::create_dir_all(&partial)?;
        if package.zipped {
            extract(body, &partial)?;
        } else {
            fs::write(partial.join(&package.exe), &body)?;
        }
        fs::write(partial.join(MARKER), &package.sha256)?;
        remove_dir(dir)?;
        fs::rename(&partial, dir)?;
        Ok(())
    };
    let result = prepare();
    if result.is_err() {
        let _ = remove_dir(&partial);
    }
    result.map(|()| exe)
}

fn remove_dir(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    use std::sync::Mutex;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};
    use zip::write::SimpleFileOptions;

    fn zip_with(name: &str, body: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body).unwrap();
        zip.finish().unwrap().into_inner()
    }

    async fn serve(body: Vec<u8>, times: u64) -> (MockServer, Package) {
        let sha256 = hash(&body);
        let server = MockServer::start().await;
        Mock::given(any())
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
            .expect(times)
            .mount(&server)
            .await;
        let package = Package {
            url: server.uri(),
            sha256,
            exe: "App/app.exe".into(),
            zipped: true,
        };
        (server, package)
    }

    #[tokio::test]
    async fn downloads_extracts_and_reports_progress() {
        let (_server, package) = serve(zip_with("App/app.exe", b"oi"), 1).await;
        let dir = tempfile::tempdir().unwrap();
        let seen = Mutex::new(vec![]);
        let exe = ensure(&package, &dir.path().join("p"), |done, total| {
            seen.lock().unwrap().push((done, total))
        })
        .await
        .unwrap();
        assert_eq!(std::fs::read(exe).unwrap(), b"oi");
        let (done, total) = *seen.lock().unwrap().last().unwrap();
        assert_eq!(Some(done), total);
    }

    #[tokio::test]
    async fn ensure_skips_when_present() {
        let (_server, package) = serve(zip_with("App/app.exe", b"oi"), 1).await;
        let dir = tempfile::tempdir().unwrap();
        for _ in 0..2 {
            ensure(&package, &dir.path().join("p"), |_, _| {})
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn new_version_replaces_old() {
        let dir = tempfile::tempdir().unwrap();
        for body in [b"v1", b"v2"] {
            let (_server, package) = serve(zip_with("App/app.exe", body), 1).await;
            let exe = ensure(&package, &dir.path().join("p"), |_, _| {})
                .await
                .unwrap();
            assert_eq!(std::fs::read(exe).unwrap(), body);
        }
    }

    #[tokio::test]
    async fn ensure_rejects_wrong_hash() {
        let (_server, mut package) = serve(zip_with("App/app.exe", b"oi"), 1).await;
        package.sha256 = "0".repeat(64);
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("p");
        let error = ensure(&package, &target, |_, _| {}).await.unwrap_err();
        assert!(matches!(error, DownloadError::WrongHash));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn ensure_rejects_zip_path_escape() {
        let (_server, package) = serve(zip_with("../fora.txt", b"oi"), 1).await;
        let dir = tempfile::tempdir().unwrap();
        assert!(
            ensure(&package, &dir.path().join("p"), |_, _| {})
                .await
                .is_err()
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn tampered_program_is_downloaded_again() {
        let (_server, mut package) = serve(b"medidor".to_vec(), 2).await;
        package.exe = "medidor.exe".into();
        package.zipped = false;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("p");
        let exe = ensure(&package, &target, |_, _| {}).await.unwrap();
        std::fs::write(&exe, "trocado").unwrap();
        let exe = ensure(&package, &target, |_, _| {}).await.unwrap();
        assert_eq!(std::fs::read(exe).unwrap(), b"medidor");
    }
}
