//! Os jogos conhecidos, onde guardam as configurações e o que cada nível muda.

use crate::edit::{self, Format};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameId {
    GtaV,
    #[serde(rename = "fivem")]
    FiveM,
    Hogwarts,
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
}

/// Pastas do usuário no Windows.
#[derive(Debug, Clone)]
pub struct Folders {
    pub documents: PathBuf,
    pub roaming: PathBuf,
    pub local: PathBuf,
}

/// Um arquivo de configuração do jogo.
pub struct SettingsFile {
    pub path: PathBuf,
    pub format: Format,
    /// O jogo cria este arquivo. Sem ele, o jogo nunca foi aberto.
    pub required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    /// Usa este valor.
    Set,
    /// Usa este valor só se ele for menor que o atual.
    AtMost,
    /// Escala de imagem do GTA: só muda se a imagem ficar menor.
    SmallerScale,
    /// Ampliador do Hogwarts Legacy: só muda se a imagem interna ficar menor.
    SmallerUpscale,
}

#[derive(Debug, Clone)]
pub(crate) struct Tweak {
    /// Posição do arquivo em [`GameId::files`].
    pub file: usize,
    pub section: &'static str,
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
            Rule::SmallerScale => gta_scale(&self.value) < gta_scale(current),
            Rule::SmallerUpscale => upscale(&self.value) < upscale(current),
        };
        change.then_some(self.value.as_str())
    }
}

impl GameId {
    pub const ALL: [Self; 3] = [Self::FiveM, Self::GtaV, Self::Hogwarts];

    /// Nome usado nos arquivos do RodaLeve.
    pub fn key(self) -> &'static str {
        match self {
            Self::GtaV => "gta-v",
            Self::FiveM => "fivem",
            Self::Hogwarts => "hogwarts",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::GtaV => "GTA V",
            Self::FiveM => "FiveM",
            Self::Hogwarts => "Hogwarts Legacy",
        }
    }

    /// Programas do jogo. Enquanto um deles está aberto, nada é alterado.
    pub fn processes(self) -> &'static [&'static str] {
        match self {
            Self::GtaV => &["GTA5.exe"],
            // O FiveM abre o jogo como FiveM_b<versão>_GTAProcess.exe.
            Self::FiveM => &[
                "FiveM.exe",
                "FiveM_*_GTAProcess.exe",
                "FiveM_GTAProcess.exe",
            ],
            Self::Hogwarts => &["HogwartsLegacy.exe"],
        }
    }

    /// O programa que desenha o jogo, para medir os quadros.
    pub fn measured(self) -> &'static [&'static str] {
        match self {
            Self::FiveM => &["FiveM_*_GTAProcess.exe", "FiveM_GTAProcess.exe"],
            other => other.processes(),
        }
    }

    pub fn files(self, folders: &Folders) -> Vec<SettingsFile> {
        let gta = |path| {
            vec![SettingsFile {
                path,
                format: Format::Gta,
                required: true,
            }]
        };
        match self {
            Self::GtaV => gta(folders.documents.join("Rockstar Games/GTA V/settings.xml")),
            Self::FiveM => gta(folders.roaming.join("CitizenFX/gta5_settings.xml")),
            Self::Hogwarts => {
                let folder = folders
                    .local
                    .join("Hogwarts Legacy/Saved/Config/WindowsNoEditor");
                [("GameUserSettings.ini", true), ("Engine.ini", false)]
                    .map(|(name, required)| SettingsFile {
                        path: folder.join(name),
                        format: Format::Ini,
                        required,
                    })
                    .into()
            }
        }
    }

    /// O que muda neste nível. `texts` são os textos atuais, na ordem de [`Self::files`].
    pub(crate) fn tweaks(self, level: Level, vram_gb: Option<u32>, texts: &[&str]) -> Vec<Tweak> {
        match self {
            Self::GtaV | Self::FiveM => gta_tweaks(level, texts[0]),
            Self::Hogwarts => hogwarts_tweaks(level, vram_gb, texts[0]),
        }
    }
}

fn pick(level: Level, values: [&str; 3]) -> String {
    values[level as usize].to_owned()
}

fn gta_tweaks(level: Level, text: &str) -> Vec<Tweak> {
    let tweak = |section, key, values, rule| Tweak {
        file: 0,
        section,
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
    if level == Level::Lightest {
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
    tweaks.push(tweak("video", "VSync", ["0"; 3], Rule::Set));
    tweaks
}

const PHOENIX: &str = "/Script/Phoenix.PhoenixGameSettings";

fn hogwarts_tweaks(level: Level, vram_gb: Option<u32>, text: &str) -> Vec<Tweak> {
    const USER: usize = 0;
    const ENGINE: usize = 1;
    let tweak = |file, section, key, value: String, rule| Tweak {
        file,
        section,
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
        (PHOENIX, "bUseVSync", "False".to_owned()),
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
