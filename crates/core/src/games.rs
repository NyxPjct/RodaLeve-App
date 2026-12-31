//! Os jogos conhecidos, onde guardam as configurações e o que cada nível muda.

use crate::{
    aim::Tune,
    edit::{self, Format, Text},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum GameId {
    GtaV,
    FiveM,
    Hogwarts,
    /// O Hogwarts Legacy em servidores. É o mesmo jogo, com ajustes só dele.
    ArcaneMp,
    /// Outro jogo feito na Unreal, pelo nome da pasta dele em `AppData\Local`.
    Unreal(String),
}

const UNREAL: &str = "unreal:";

impl From<GameId> for String {
    fn from(game: GameId) -> Self {
        match game {
            GameId::GtaV => "gta-v".into(),
            GameId::FiveM => "fivem".into(),
            GameId::Hogwarts => "hogwarts".into(),
            GameId::ArcaneMp => "arcanemp".into(),
            GameId::Unreal(folder) => format!("{UNREAL}{folder}"),
        }
    }
}

impl TryFrom<String> for GameId {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.as_str() {
            "gta-v" => return Ok(Self::GtaV),
            "fivem" => return Ok(Self::FiveM),
            "hogwarts" => return Ok(Self::Hogwarts),
            "arcanemp" => return Ok(Self::ArcaneMp),
            _ => {}
        }
        match text.strip_prefix(UNREAL) {
            // Vira caminho de pasta, então só vale um nome simples.
            Some(name)
                if !name.trim_matches('.').is_empty() && !name.contains(['/', '\\', ':']) =>
            {
                Ok(Self::Unreal(name.to_owned()))
            }
            _ => Err("jogo desconhecido"),
        }
    }
}

/// Pastas em que a Unreal guarda os ajustes, conforme a versão e a loja.
const UNREAL_CONFIGS: [&str; 4] = ["Windows", "WindowsNoEditor", "WindowsClient", "WinGDK"];
/// Feitos na Unreal, mas não são jogos, ou já têm página própria.
const NOT_UNREAL_GAMES: [&str; 5] = [
    "Hogwarts Legacy",
    "EpicGamesLauncher",
    "UnrealEngine",
    "UnrealEngineLauncher",
    "CrashReportClient",
];
/// Pastas que não têm o nome do jogo.
const UNREAL_NAMES: [(&str, &str); 6] = [
    ("DeadByDaylight", "Dead by Daylight"),
    ("FortniteGame", "Fortnite"),
    ("Pal", "Palworld"),
    ("ReadyOrNot", "Ready or Not"),
    ("SCUM", "SCUM"),
    ("TslGame", "PUBG"),
];

/// Arquivo de ajustes de um jogo da Unreal: o mais novo, porque uma atualização muda de pasta.
fn unreal_settings(folders: &Folders, name: &str) -> PathBuf {
    let config = folders.local.join(name).join("Saved/Config");
    UNREAL_CONFIGS
        .map(|folder| config.join(folder).join("GameUserSettings.ini"))
        .into_iter()
        .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
        .max()
        .map_or_else(
            || config.join("Windows/GameUserSettings.ini"),
            |(_, path)| path,
        )
}

/// O Hogwarts Legacy guarda, além do `.ini`, outra cópia dos ajustes para cada conta que já jogou.
fn saved_options(saved: &Path) -> Vec<SettingsFile> {
    let mut copies: Vec<_> = fs::read_dir(saved.join("SaveGames"))
        .into_iter()
        .flatten()
        .filter_map(|account| {
            let account = account.ok()?;
            let path = account.path().join("SavedUserOptions.sav");
            path.is_file().then(|| SettingsFile {
                path,
                format: Format::Ini,
                kind: Kind::Copy,
                account: account.file_name().to_string_lossy().into_owned(),
            })
        })
        .collect();
    copies.sort_by(|a, b| a.account.cmp(&b.account));
    copies
}

/// Jogos da Unreal já abertos neste PC, em ordem de nome.
pub fn discover(folders: &Folders) -> Vec<GameId> {
    let Ok(entries) = fs::read_dir(&folders.local) else {
        return Vec::new();
    };
    let mut games: Vec<GameId> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            !NOT_UNREAL_GAMES
                .iter()
                .any(|other| other.eq_ignore_ascii_case(name))
        })
        .filter(|name| {
            fs::read(unreal_settings(folders, name)).is_ok_and(|bytes| {
                let text = Text::from_bytes(&bytes).text;
                text.contains("[ScalabilityGroups]") && text.contains("sg.")
            })
        })
        .map(GameId::Unreal)
        .collect();
    games.sort_by_key(|game| game.name().to_lowercase());
    games
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    /// Perde um pouco de beleza.
    Light,
    /// Tudo no mínimo e resolução interna menor.
    Lighter,
    /// Abaixo do mínimo do menu do jogo.
    Lightest,
    /// O fundo do poço, só nos jogos em que ainda há o que cortar.
    Supernova,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Light, Self::Lighter, Self::Lightest, Self::Supernova];
}

/// Pastas do usuário no Windows.
#[derive(Debug, Clone)]
pub struct Folders {
    pub documents: PathBuf,
    pub roaming: PathBuf,
    pub local: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// O jogo cria este arquivo. Sem ele, o jogo nunca foi aberto.
    Main,
    /// Outra cópia dos ajustes de [`Self::Main`], que o jogo também lê. Só aparece quando existe.
    Copy,
    /// O jogo aceita este arquivo, mas não cria. O modo leve cria o arquivo e os itens dele.
    Extra,
}

/// Um arquivo de configuração do jogo.
pub struct SettingsFile {
    pub path: PathBuf,
    pub format: Format,
    pub kind: Kind,
    /// De quem é, quando cada conta tem o seu. Vazio: vale para todas.
    pub account: String,
}

impl SettingsFile {
    /// Lê o conteúdo deste arquivo. `None`: ele não existe.
    pub(crate) fn text(&self, bytes: Option<&[u8]>) -> Text {
        let bytes = bytes.unwrap_or_default();
        match self.kind {
            Kind::Copy => Text::from_save(bytes),
            Kind::Main | Kind::Extra => Text::from_bytes(bytes),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    /// Usa este valor.
    Set,
    /// Usa este valor só se ele for menor que o atual.
    AtMost,
    /// Usa este valor só se ele for maior que o atual.
    AtLeast,
    /// Porcentagem da imagem na Unreal. Zero é o automático, que nunca desce de metade.
    AtMostOrAuto,
    /// Escala de imagem do GTA: só muda se a imagem ficar menor.
    SmallerScale,
    /// Ampliador do Hogwarts Legacy: só muda se a imagem interna ficar menor.
    SmallerUpscale,
}

#[derive(Debug, Clone)]
pub(crate) struct Tweak {
    /// Posição do arquivo em [`GameId::files`]. O que vai no primeiro vai também nas cópias dele.
    pub file: usize,
    pub section: String,
    pub key: &'static str,
    pub value: String,
    pub rule: Rule,
}

/// Quanto cada `SamplingMode` do GTA V reduz a imagem (de `fivelaunch.help`).
fn gta_scale(mode: &str) -> f64 {
    match mode.trim() {
        "1" => 0.5,
        "2" => 0.667,
        "3" => 0.75,
        "4" => 0.833,
        "0" => 1.0,
        // Os demais desenham maior que a tela.
        _ => 1.25,
    }
}

/// Quanto o ampliador do Hogwarts Legacy reduz a imagem, como `AMD_FSR2_Quality`.
fn upscale(mode: &str) -> f64 {
    let mode = mode.to_lowercase();
    // "ultraperformance" termina em "performance", então vem antes.
    [
        ("ultraperformance", 0.333),
        ("ultra_performance", 0.333),
        ("performance", 0.5),
        ("balanced", 0.58),
        ("ultraquality", 0.77),
        ("ultra_quality", 0.77),
        ("quality", 0.667),
    ]
    .into_iter()
    .find(|(end, _)| mode.ends_with(end))
    .map_or(1.0, |(_, scale)| scale)
}

impl Tweak {
    /// O valor a gravar, ou `None` se o atual já é tão leve quanto.
    pub(crate) fn wanted(&self, current: Option<&str>) -> Option<&str> {
        let current = match current {
            Some(current) => current,
            None => return Some(&self.value),
        };
        let number = |text: &str| text.trim().parse::<f64>().ok();
        let change = match self.rule {
            Rule::Set => !current.eq_ignore_ascii_case(&self.value),
            Rule::AtMost => match (number(current), number(&self.value)) {
                (Some(now), Some(new)) => new < now,
                _ => true,
            },
            Rule::AtMostOrAuto => match (number(current), number(&self.value)) {
                (Some(now), Some(new)) => new < now || now == 0.0,
                _ => true,
            },
            Rule::AtLeast => match (number(current), number(&self.value)) {
                (Some(now), Some(new)) => new > now,
                _ => true,
            },
            Rule::SmallerScale => gta_scale(&self.value) < gta_scale(current),
            Rule::SmallerUpscale => upscale(&self.value) < upscale(current),
        };
        change.then_some(self.value.as_str())
    }
}

impl GameId {
    /// Os que têm ajustes feitos sob medida.
    pub const KNOWN: [Self; 4] = [Self::FiveM, Self::GtaV, Self::ArcaneMp, Self::Hogwarts];

    /// Nome usado nos arquivos do RodaLeve.
    pub fn key(&self) -> String {
        String::from(self.clone()).replace(':', "-")
    }

    pub fn name(&self) -> String {
        match self {
            Self::GtaV => "GTA V",
            Self::FiveM => "FiveM",
            Self::Hogwarts => "Hogwarts Legacy",
            Self::ArcaneMp => "ArcaneMP",
            Self::Unreal(folder) => UNREAL_NAMES
                .iter()
                .find(|(known, _)| known == folder)
                .map_or(folder.as_str(), |(_, name)| *name),
        }
        .to_owned()
    }

    /// O último nível que ainda muda algo neste jogo.
    pub fn floor(&self) -> Level {
        match self {
            // "O mais leve" já zera tudo e desenha metade da largura e da altura, o mínimo do jogo.
            Self::GtaV | Self::FiveM => Level::Lightest,
            Self::Hogwarts | Self::ArcaneMp | Self::Unreal(_) => Level::Supernova,
        }
    }

    /// Programas do jogo. Enquanto um deles está aberto, nada é alterado.
    pub fn processes(&self) -> Vec<String> {
        let names: &[&str] = match self {
            Self::GtaV => &["GTA5.exe"],
            // O FiveM abre o jogo como FiveM_b<versão>_GTAProcess.exe.
            Self::FiveM => &[
                "FiveM.exe",
                "FiveM_*_GTAProcess.exe",
                "FiveM_GTAProcess.exe",
            ],
            Self::Hogwarts => &["HogwartsLegacy.exe"],
            // Ele carrega o jogo dentro de si, e nenhum HogwartsLegacy.exe chega a abrir.
            Self::ArcaneMp => &["ArcaneMPLauncher.exe"],
            // O nome que a Unreal dá ao programa final.
            Self::Unreal(folder) => {
                return vec![format!("{folder}.exe"), format!("{folder}*Shipping.exe")];
            }
        };
        names.iter().map(ToString::to_string).collect()
    }

    /// O programa que desenha o jogo, para medir os quadros.
    pub fn measured(&self) -> Vec<String> {
        let mut names = self.processes();
        if *self == Self::FiveM {
            names.retain(|name| name != "FiveM.exe");
        }
        names
    }

    pub fn files(&self, folders: &Folders) -> Vec<SettingsFile> {
        let gta = |path| {
            vec![SettingsFile {
                path,
                format: Format::Gta,
                kind: Kind::Main,
                account: String::new(),
            }]
        };
        let phoenix = |saved: &Path| {
            [
                ("GameUserSettings.ini", Kind::Main),
                ("Engine.ini", Kind::Extra),
            ]
            .map(|(name, kind)| SettingsFile {
                path: saved.join("Config/WindowsNoEditor").join(name),
                format: Format::Ini,
                kind,
                account: String::new(),
            })
            .into()
        };
        match self {
            Self::GtaV => gta(folders.documents.join("Rockstar Games/GTA V/settings.xml")),
            Self::FiveM => gta(folders.roaming.join("CitizenFX/gta5_settings.xml")),
            Self::Hogwarts => phoenix(&folders.local.join("Hogwarts Legacy/Saved")),
            Self::ArcaneMp => {
                let saved = folders.local.join("Hogwarts Legacy/ArcaneMP/Saved");
                let mut files: Vec<_> = phoenix(&saved);
                files.extend(saved_options(&saved));
                files
            }
            Self::Unreal(name) => vec![SettingsFile {
                path: unreal_settings(folders, name),
                format: Format::Ini,
                kind: Kind::Main,
                account: String::new(),
            }],
        }
    }

    /// Onde o jogo grava as próprias quedas. `None`: ele não grava de um jeito conhecido.
    pub(crate) fn crashes(&self, folders: &Folders) -> Option<PathBuf> {
        let main = self
            .files(folders)
            .into_iter()
            .find(|file| file.kind == Kind::Main && file.format == Format::Ini)?;
        // Os ajustes ficam em Saved/Config/<sistema>, e as quedas, em Saved/Crashes.
        Some(main.path.ancestors().nth(3)?.join("Crashes"))
    }

    /// O que muda neste nível. `texts` são os textos atuais, na ordem de [`Self::files`].
    pub(crate) fn tweaks(&self, tune: Tune, vram_gb: Option<u32>, texts: &[&str]) -> Vec<Tweak> {
        let level = tune.level;
        let mut tweaks = match self {
            Self::GtaV | Self::FiveM => gta_tweaks(level, texts[0]),
            Self::Hogwarts => hogwarts_tweaks(level, vram_gb, texts[0]),
            Self::ArcaneMp => {
                let mut tweaks = hogwarts_tweaks(level, vram_gb, texts[0]);
                tweaks.retain(|tweak| tweak.key != PEOPLE);
                // Em servidor cheio quem segura é o processador, montando cada pessoa por perto.
                tweaks.push(Tweak {
                    file: ENGINE,
                    section: "SystemSettings".to_owned(),
                    key: PEOPLE,
                    value: pick(level, ["1", "2", "2"]),
                    rule: Rule::AtLeast,
                });
                tweaks
            }
            Self::Unreal(_) => unreal_tweaks(level, vram_gb),
        };
        if let Some(cap) = tune.cap {
            tweaks.extend(self.cap_sections(texts).map(|section| Tweak {
                file: 0,
                section: section.to_owned(),
                key: CAP,
                value: format!("{cap}.000000"),
                rule: Rule::Set,
            }));
        }
        tweaks
    }

    /// As seções em que o jogo guarda o próprio limite de quadros. O GTA V não tem um.
    pub(crate) fn cap_sections<'a>(&self, texts: &[&'a str]) -> impl Iterator<Item = &'a str> {
        let text = match self {
            Self::GtaV | Self::FiveM => "",
            Self::Hogwarts | Self::ArcaneMp | Self::Unreal(_) => {
                texts.first().copied().unwrap_or_default()
            }
        };
        sections_with(text, CAP)
    }
}

/// A sincronização com a tela, que o modo leve desligava até a 0.5.0. Sem ela, a placa desenha quadros
/// que a tela nem mostra e fica no máximo o tempo todo.
pub(crate) const RETIRED: [&str; 2] = ["VSync", "bUseVSync"];

/// O limite de quadros dos jogos da Unreal.
const CAP: &str = "FrameRateLimit";

/// As seções de um `.ini` que têm este item.
fn sections_with<'a>(text: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    let mut section = "";
    text.lines().map(str::trim).filter_map(move |line| {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        }
        let (item, _) = line.split_once('=')?;
        (item.trim() == key && !section.is_empty()).then_some(section)
    })
}

impl GameId {
    /// Quantos por cento dos pontos da tela o jogo desenha, segundo os ajustes dele. O resto é
    /// ampliado. `None`: desenha todos, ou não dá para saber.
    pub(crate) fn pixels(&self, texts: &[&str]) -> Option<u32> {
        let text = texts.first()?;
        let scale = match self {
            Self::GtaV | Self::FiveM => {
                gta_scale(&edit::get(text, Format::Gta, "graphics", "SamplingMode")?)
            }
            Self::Hogwarts | Self::ArcaneMp => {
                upscale(&edit::get(text, Format::Ini, PHOENIX, "UpscaleMode")?)
            }
            Self::Unreal(_) => {
                let percent = edit::get(
                    text,
                    Format::Ini,
                    "ScalabilityGroups",
                    "sg.ResolutionQuality",
                )?;
                percent.trim().parse::<f64>().ok()? / 100.0
            }
        };
        // Zero quer dizer que o jogo decide sozinho.
        (scale > 0.0 && scale < 1.0).then(|| (scale * scale * 100.0).round() as u32)
    }
}

/// O valor deste nível. O nível Supernova começa de "O mais leve" e só muda o que ainda dá.
fn pick(level: Level, values: [&str; 3]) -> String {
    values[(level as usize).min(2)].to_owned()
}

fn gta_tweaks(level: Level, text: &str) -> Vec<Tweak> {
    let tweak = |section: &str, key, values, rule| Tweak {
        file: 0,
        section: section.to_owned(),
        key,
        value: pick(level, values),
        rule,
    };
    let height = edit::get(text, Format::Gta, "video", "ScreenHeight")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1080);
    // Metade de uma tela pequena ficaria ilegível.
    let smallest = if height >= 900 { "1" } else { "2" };

    let mut tweaks: Vec<Tweak> = [
        ("ShadowQuality", ["1", "1", "0"]),
        ("TextureQuality", ["1", "0", "0"]),
        ("ShaderQuality", ["1", "0", "0"]),
        ("ParticleQuality", ["1", "0", "0"]),
        ("PostFX", ["1", "0", "0"]),
        ("LodScale", ["0.500000", "0.200000", "0.000000"]),
        ("CityDensity", ["0.500000", "0.000000", "0.000000"]),
        ("PedVarietyMultiplier", ["0.500000", "0.000000", "0.000000"]),
        (
            "VehicleVarietyMultiplier",
            ["0.500000", "0.000000", "0.000000"],
        ),
        ("Shadow_Distance", ["1.000000", "0.500000", "0.100000"]),
        ("PedLodBias", ["0.000000"; 3]),
        ("VehicleLodBias", ["0.000000"; 3]),
        ("MaxLodScale", ["0.000000"; 3]),
        ("MotionBlurStrength", ["0.000000"; 3]),
    ]
    .map(|(key, values)| tweak("graphics", key, values, Rule::AtMost))
    .into();
    // Pesam muito e fazem pouca diferença: saem em todos os níveis.
    for key in [
        "Tessellation",
        "ReflectionQuality",
        "ReflectionMSAA",
        "SSAO",
        "AnisotropicFiltering",
        "MSAA",
        "MSAAFragments",
        "MSAAQuality",
        "WaterQuality",
        "GrassQuality",
        "Shadow_SoftShadows",
    ] {
        tweaks.push(tweak("graphics", key, ["0"; 3], Rule::AtMost));
    }
    for key in [
        "UltraShadows_Enabled",
        "Shadow_LongShadows",
        "TXAA_Enabled",
        "DoF",
        "HdStreamingInFlight",
    ] {
        tweaks.push(tweak("graphics", key, ["false"; 3], Rule::Set));
    }
    if level >= Level::Lightest {
        for key in [
            "Shadow_ParticleShadows",
            "Lighting_FogVolumes",
            "Shader_SSA",
        ] {
            tweaks.push(tweak("graphics", key, ["false"; 3], Rule::Set));
        }
    }
    tweaks.push(tweak(
        "graphics",
        "SamplingMode",
        ["0", "3", smallest],
        Rule::SmallerScale,
    ));
    tweaks
}

const PHOENIX: &str = "/Script/Phoenix.PhoenixGameSettings";
/// Os arquivos do Hogwarts Legacy, na ordem de [`GameId::files`].
const USER: usize = 0;
const ENGINE: usize = 1;
/// Desenha pessoas e bichos na versão mais simples deles.
const PEOPLE: &str = "r.SkeletalMeshLODBias";

fn hogwarts_tweaks(level: Level, vram_gb: Option<u32>, text: &str) -> Vec<Tweak> {
    let tweak = |file, section: &str, key, value: String, rule| Tweak {
        file,
        section: section.to_owned(),
        key,
        value,
        rule,
    };
    let mut tweaks = Vec::new();

    for (key, values) in [
        ("sg.ViewDistanceQuality", ["1", "0", "0"]),
        ("sg.AntiAliasingQuality", ["1", "0", "0"]),
        ("sg.ShadowQuality", ["1", "0", "0"]),
        ("sg.PostProcessQuality", ["1", "0", "0"]),
        ("sg.TextureQuality", ["1", "0", "0"]),
        ("sg.EffectsQuality", ["1", "0", "0"]),
        ("sg.FoliageQuality", ["1", "0", "0"]),
        ("sg.ShadingQuality", ["1", "0", "0"]),
        ("sg.SkyQuality", ["1", "0", "0"]),
        ("sg.VolumetricsQuality", ["0"; 3]),
        ("sg.PopulationQuality", ["0"; 3]),
        ("sg.RaytracingQuality", ["0"; 3]),
    ] {
        tweaks.push(tweak(
            USER,
            "ScalabilityGroups",
            key,
            pick(level, values),
            Rule::AtMost,
        ));
    }
    let current = edit::get(text, Format::Ini, PHOENIX, "UpscaleMode").unwrap_or_default();
    // Quem já usa o DLSS da NVIDIA continua nele.
    let brand = if current.starts_with("DLSS") {
        "DLSS"
    } else {
        "AMD_FSR2"
    };
    let quality = pick(level, ["Quality", "Performance", "Performance"]);
    let mode = format!("{brand}_{quality}");
    if upscale(&mode) < upscale(&current) {
        let modified = "True".to_owned();
        tweaks.push(tweak(
            USER,
            PHOENIX,
            "bIsUpscaleModeModified",
            modified,
            Rule::Set,
        ));
    }
    tweaks.push(tweak(
        USER,
        PHOENIX,
        "UpscaleMode",
        mode,
        Rule::SmallerUpscale,
    ));
    for (section, key, value) in [
        (PHOENIX, "NvidiaFrameGeneration", "False".to_owned()),
        (PHOENIX, "bEnableRaytracingShadows", "False".to_owned()),
        (PHOENIX, "bEnableRaytracingReflections", "False".to_owned()),
        (PHOENIX, "bEnableRaytracingAO", "False".to_owned()),
        (
            "RayTracing",
            "r.RayTracing.EnableInGame",
            "False".to_owned(),
        ),
    ] {
        tweaks.push(tweak(USER, section, key, value, Rule::Set));
    }

    let mut engine = vec![
        ("r.VolumetricFog", "0"),
        ("r.MotionBlurQuality", "0"),
        ("r.DepthOfFieldQuality", "0"),
    ];
    match level {
        Level::Light => {}
        Level::Lighter => engine.extend([
            ("r.SSR.Quality", "0"),
            ("r.Shadow.MaxCSMResolution", "1024"),
            ("r.Shadow.DistanceScale", "0.7"),
        ]),
        Level::Lightest => engine.extend([
            ("r.SSR.Quality", "0"),
            ("r.Shadow.MaxCSMResolution", "512"),
            ("r.Shadow.DistanceScale", "0.5"),
            ("r.ViewDistanceScale", "0.6"),
            ("foliage.DensityScale", "0.4"),
            ("grass.DensityScale", "0.3"),
        ]),
        Level::Supernova => engine.extend([
            ("r.SSR.Quality", "0"),
            ("r.Shadow.MaxCSMResolution", "256"),
            ("r.Shadow.DistanceScale", "0.3"),
            ("r.ViewDistanceScale", "0.4"),
            ("foliage.DensityScale", "0"),
            ("grass.DensityScale", "0"),
            ("r.AmbientOcclusionLevels", "0"),
            ("r.BloomQuality", "0"),
            ("r.LensFlareQuality", "0"),
            ("r.CapsuleShadows", "0"),
            ("r.ContactShadows", "0"),
            ("r.DistanceFieldAO", "0"),
        ]),
    }
    if level == Level::Supernova {
        // Troca os objetos pela versão simples deles mais perto da câmera.
        for (key, value) in [("r.StaticMeshLODDistanceScale", "3"), (PEOPLE, "1")] {
            let value = value.to_owned();
            tweaks.push(tweak(ENGINE, "SystemSettings", key, value, Rule::AtLeast));
        }
    }
    for (key, value) in engine {
        tweaks.push(tweak(
            ENGINE,
            "SystemSettings",
            key,
            value.to_owned(),
            Rule::AtMost,
        ));
    }
    // Com pouca memória de vídeo, limita as texturas para não transbordar e engasgar.
    if let Some(vram) = vram_gb.filter(|gb| (1..=4).contains(gb)) {
        let pool = (vram * 500).to_string();
        tweaks.push(tweak(
            ENGINE,
            "SystemSettings",
            "r.Streaming.PoolSize",
            pool,
            Rule::AtMost,
        ));
    }
    tweaks
}

/// Só mexe no que o menu do próprio jogo mexe, porque muitos destes jogos são de disputa on-line.
fn unreal_tweaks(level: Level, vram_gb: Option<u32>) -> Vec<Tweak> {
    // Com memória de sobra na placa, a textura não custa quadros.
    let textures = if vram_gb.is_some_and(|gb| gb >= 6) {
        ["2", "2", "1"]
    } else {
        ["1", "0", "0"]
    };
    let mut tweaks: Vec<Tweak> = [("sg.TextureQuality", textures)]
        .into_iter()
        .chain(
            [
                "sg.ViewDistanceQuality",
                "sg.AntiAliasingQuality",
                "sg.ShadowQuality",
                "sg.GlobalIlluminationQuality",
                "sg.ReflectionQuality",
                "sg.PostProcessQuality",
                "sg.EffectsQuality",
                "sg.FoliageQuality",
                "sg.ShadingQuality",
                "sg.LandscapeQuality",
            ]
            .map(|key| (key, ["1", "0", "0"])),
        )
        .map(|(key, values)| Tweak {
            file: 0,
            section: "ScalabilityGroups".to_owned(),
            key,
            value: pick(level, values),
            rule: Rule::AtMost,
        })
        .collect();
    // Porcentagem da imagem desenhada antes de esticar para a tela.
    let (percent, rule) = match level {
        Level::Supernova => ("50".to_owned(), Rule::AtMostOrAuto),
        _ => (pick(level, ["100", "85", "67"]), Rule::AtMost),
    };
    tweaks.push(Tweak {
        file: 0,
        section: "ScalabilityGroups".to_owned(),
        key: "sg.ResolutionQuality",
        value: percent,
        rule,
    });
    tweaks
}
