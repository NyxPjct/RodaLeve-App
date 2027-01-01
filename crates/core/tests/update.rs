//! Atualização por dentro do app, com um GitHub de mentira.

use serde_json::json;
use smoothvoicer_core::update::{self, Source, UpdateError};
use std::fs;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path},
};

const REPO: &str = "alguem/voz";
const INSTALLER: &[u8] = b"instalador novo";
/// SHA-256 de `INSTALLER`.
const HASH: &str = "sha256:";

fn digest() -> String {
    use sha2::{Digest, Sha256};
    let hex: String = Sha256::digest(INSTALLER)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{HASH}{hex}")
}

struct Hub {
    server: MockServer,
}

impl Hub {
    async fn new() -> Self {
        Self {
            server: MockServer::start().await,
        }
    }
    fn source(&self) -> Source {
        Source::new(&self.server.uri(), &self.server.uri(), REPO)
    }
    fn file(&self, tag: &str) -> String {
        format!(
            "{}/{REPO}/releases/download/{tag}/SmoothVoicer-Setup.exe",
            self.server.uri()
        )
    }
    fn release(&self, tag: &str) -> serde_json::Value {
        json!({
            "tag_name": tag,
            "html_url": format!("{}/{REPO}/releases/tag/{tag}", self.server.uri()),
            "body": "- Mais rápido",
            "assets": [
                { "name": "codigo.zip", "size": 1, "browser_download_url": "x", "digest": null },
                {
                    "name": "SmoothVoicer-Setup.exe",
                    "size": INSTALLER.len(),
                    "browser_download_url": self.file(tag),
                    "digest": digest(),
                },
            ],
        })
    }
    async fn answer(&self, status: u16, body: serde_json::Value) {
        Mock::given(method("GET"))
            // O GitHub recusa pedidos sem nome.
            .and(header("user-agent", "SmoothVoicer"))
            .and(path(format!("/repos/{REPO}/releases/latest")))
            .respond_with(ResponseTemplate::new(status).set_body_json(body))
            .mount(&self.server)
            .await;
    }
    async fn serve(&self, tag: &str, body: &[u8]) {
        Mock::given(method("GET"))
            .and(path(format!(
                "/{REPO}/releases/download/{tag}/SmoothVoicer-Setup.exe"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
            .mount(&self.server)
            .await;
    }
}

#[tokio::test]
async fn finds_a_newer_version_and_downloads_it() {
    let hub = Hub::new().await;
    hub.answer(200, hub.release("v0.10.0")).await;
    hub.serve("v0.10.0", INSTALLER).await;
    // 0.10 vem depois de 0.9, mesmo sendo menor como texto.
    let news = update::newer(&hub.source(), "0.9.1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(news.version, "0.10.0");
    assert_eq!(news.notes, "- Mais rápido");

    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("atualizacao");
    let installer = news.download(&folder, |_, _| {}).await.unwrap();
    assert_eq!(fs::read(&installer).unwrap(), INSTALLER);
    assert_eq!(installer.extension().unwrap(), "exe");
}

/// O repositório mudou de nome depois que esta versão foi montada: o GitHub leva do nome velho para o novo.
#[tokio::test]
async fn a_renamed_repository_still_has_the_news() {
    let hub = Hub::new().await;
    Mock::given(method("GET"))
        .and(path(format!("/repos/{REPO}/releases/latest")))
        .respond_with(ResponseTemplate::new(301).insert_header(
            "location",
            format!("{}/repositories/1/releases/latest", hub.server.uri()),
        ))
        .mount(&hub.server)
        .await;
    let release = hub.release("v9.0.0").to_string();
    let renamed: serde_json::Value =
        serde_json::from_str(&release.replace(REPO, "alguem/voz-nova")).unwrap();
    Mock::given(method("GET"))
        .and(header("user-agent", "SmoothVoicer"))
        .and(path("/repositories/1/releases/latest"))
        .respond_with(ResponseTemplate::new(200).set_body_json(renamed))
        .mount(&hub.server)
        .await;
    let news = update::newer(&hub.source(), "0.5.0").await.unwrap();
    assert_eq!(news.unwrap().version, "9.0.0");
}

#[tokio::test]
async fn the_same_or_an_older_version_is_not_news() {
    for tag in ["v0.5.0", "v0.4.9", "0.5.0"] {
        let hub = Hub::new().await;
        hub.answer(200, hub.release(tag)).await;
        assert!(
            update::newer(&hub.source(), "0.5.0")
                .await
                .unwrap()
                .is_none(),
            "{tag}"
        );
    }
}

#[tokio::test]
async fn no_release_yet_is_not_an_error() {
    let hub = Hub::new().await;
    hub.answer(404, json!({ "message": "Not Found" })).await;
    assert!(
        update::newer(&hub.source(), "0.5.0")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn github_out_of_order_is_an_error_with_words() {
    let hub = Hub::new().await;
    hub.answer(500, json!({})).await;
    let error = update::newer(&hub.source(), "0.5.0").await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "Não consegui procurar versão nova. Confira a internet e tente mais tarde."
    );
}

/// Uma versão sem instalador, sem conferência ou que aponta para outro lugar não é instalada.
#[tokio::test]
async fn an_incomplete_or_strange_release_is_refused() {
    let hub = Hub::new().await;
    let mut without_file = hub.release("v9.0.0");
    without_file["assets"] = json!([]);
    let mut without_digest = hub.release("v9.0.0");
    without_digest["assets"][1]["digest"] = json!(null);
    let mut elsewhere = hub.release("v9.0.0");
    elsewhere["assets"][1]["browser_download_url"] = json!("https://outro.exemplo/x.exe");
    let mut other_repository = hub.release("v9.0.0");
    other_repository["assets"][1]["browser_download_url"] = json!(format!(
        "{}/{REPO}-falso/releases/download/v9.0.0/x.exe",
        hub.server.uri()
    ));
    let mut climbing = hub.release("v9.0.0");
    climbing["assets"][1]["browser_download_url"] = json!(format!(
        "{}/{REPO}/releases/download/../../../outro/x.exe",
        hub.server.uri()
    ));
    let mut strange_page = hub.release("v9.0.0");
    strange_page["html_url"] = json!("https://outro.exemplo/a/b/releases/tag/v9.0.0");
    let mut strange_tag = hub.release("ultima");
    strange_tag["body"] = json!(null);
    for (name, release) in [
        ("sem arquivo", without_file),
        ("sem conferência", without_digest),
        ("outro site", elsewhere),
        ("outro repositório", other_repository),
        ("sobe de pasta", climbing),
        ("página de outro site", strange_page),
        ("número estranho", strange_tag),
    ] {
        let hub_now = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(release))
            .mount(&hub_now)
            .await;
        let source = Source::new(&hub_now.uri(), &hub.server.uri(), REPO);
        let result = update::newer(&source, "0.5.0").await;
        assert!(
            matches!(result, Err(UpdateError::BadRelease)),
            "{name}: {result:?}"
        );
    }
}

#[tokio::test]
async fn a_swapped_file_is_thrown_away() {
    let hub = Hub::new().await;
    hub.answer(200, hub.release("v9.0.0")).await;
    hub.serve("v9.0.0", b"trocado no caminho").await;
    let news = update::newer(&hub.source(), "0.5.0")
        .await
        .unwrap()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("atualizacao");
    assert!(news.download(&folder, |_, _| {}).await.is_err());
    assert!(!folder.exists());
}
