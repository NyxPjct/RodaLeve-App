use rodaleve_core::{
    edit::{self, Format, Text},
    games::{Folders, GameId, Level},
    light::{Light, LightError},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const GTA: &[u8] = include_bytes!("dados/gta5_settings.xml");
const HOGWARTS: &[u8] = include_bytes!("dados/GameUserSettings.ini");

struct Pc {
    dir: tempfile::TempDir,
    light: Light,
}

fn pc() -> Pc {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let folders = Folders {
        documents: at("Documentos"),
        roaming: at("Roaming"),
        local: at("Local"),
    };
    let light = Light::new(folders, at("dados"));
    Pc { dir, light }
}

impl Pc {
    fn put(&self, path: &str, content: &[u8]) -> PathBuf {
        let path = self.dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }
    fn fivem(&self) -> PathBuf {
        self.put("Roaming/CitizenFX/gta5_settings.xml", GTA)
    }
    fn hogwarts(&self) -> (PathBuf, PathBuf) {
        let folder = "Local/Hogwarts Legacy/Saved/Config/WindowsNoEditor";
        (
            self.put(&format!("{folder}/GameUserSettings.ini"), HOGWARTS),
            self.dir.path().join(folder).join("Engine.ini"),
        )
    }
}

fn gta(path: &Path, section: &str, key: &str) -> String {
    edit::get(&Text::read(path).unwrap().text, Format::Gta, section, key).unwrap()
}
fn ini(path: &Path, section: &str, key: &str) -> Option<String> {
    edit::get(&Text::read(path).unwrap().text, Format::Ini, section, key)
}

#[test]
fn gta_levels_have_exact_values() {
    let pc = pc();
    let file = pc.fivem();
    let read = |keys: &[&str]| {
        keys.iter()
            .map(|k| gta(&file, "graphics", k))
            .collect::<Vec<_>>()
    };
    let keys = [
        "ShadowQuality",
        "TextureQuality",
        "GrassQuality",
        "SamplingMode",
        "CityDensity",
    ];

    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    assert_eq!(read(&keys), ["1", "1", "0", "0", "0.500000"]);
    pc.light
        .apply(&GameId::FiveM, Level::Lighter, None)
        .unwrap();
    assert_eq!(read(&keys), ["1", "0", "0", "3", "0.000000"]);
    pc.light
        .apply(&GameId::FiveM, Level::Lightest, None)
        .unwrap();
    assert_eq!(read(&keys), ["0", "0", "0", "1", "0.000000"]);
    // Sem ela, a placa desenha quadros que a tela nem mostra e fica no máximo o tempo todo.
    assert_eq!(
        gta(&file, "video", "VSync"),
        "1",
        "a sincronização é da pessoa"
    );
    assert_eq!(
        gta(&file, "video", "ScreenHeight"),
        "1080",
        "a janela não muda"
    );
    assert_eq!(
        pc.light.level(&GameId::FiveM).unwrap(),
        Some(Level::Lightest)
    );
}

#[test]
fn small_screens_are_not_cut_in_half() {
    let pc = pc();
    let small = String::from_utf8_lossy(GTA).replace("\"1080\"", "\"768\"");
    let file = pc.put("Roaming/CitizenFX/gta5_settings.xml", small.as_bytes());
    pc.light
        .apply(&GameId::FiveM, Level::Lightest, None)
        .unwrap();
    assert_eq!(gta(&file, "graphics", "SamplingMode"), "2");
}

#[test]
fn gta_and_fivem_are_separate() {
    let pc = pc();
    let fivem = pc.fivem();
    let gta5 = pc.put("Documentos/Rockstar Games/GTA V/settings.xml", GTA);
    pc.light
        .apply(&GameId::GtaV, Level::Lightest, None)
        .unwrap();
    assert_eq!(fs::read(&fivem).unwrap(), GTA);
    assert_ne!(fs::read(&gta5).unwrap(), GTA);
    assert_eq!(pc.light.level(&GameId::FiveM).unwrap(), None);
}

#[test]
fn undo_gives_back_the_same_bytes() {
    let pc = pc();
    let fivem = pc.fivem();
    let (user, engine) = pc.hogwarts();
    for game in [GameId::FiveM, GameId::Hogwarts] {
        pc.light.apply(&game, Level::Lighter, None).unwrap();
        pc.light.apply(&game, Level::Lightest, None).unwrap();
        pc.light.undo(&game).unwrap();
        assert_eq!(pc.light.level(&game).unwrap(), None);
    }
    assert_eq!(fs::read(&fivem).unwrap(), GTA);
    assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    assert!(!engine.exists(), "o arquivo não existia antes");
}

#[test]
fn undo_keeps_what_the_person_changed_later() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    fs::write(
        &engine,
        "[Core.System]\r\nPaths=../../../Engine/Content\r\nPaths=../../../Phoenix/Content\r\n",
    )
    .unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, Some(2))
        .unwrap();
    // O jogo regrava o arquivo quando a pessoa muda o volume.
    let saved = fs::read_to_string(&user)
        .unwrap()
        .replace("MasterVolume=0.8", "MasterVolume=0.3");
    fs::write(&user, saved).unwrap();
    pc.light.undo(&GameId::Hogwarts).unwrap();
    let expected =
        String::from_utf8_lossy(HOGWARTS).replace("MasterVolume=0.8", "MasterVolume=0.3");
    assert_eq!(fs::read_to_string(&user).unwrap(), expected);
    assert!(
        fs::read_to_string(&engine)
            .unwrap()
            .starts_with("[Core.System]\r\nPaths=../../../Engine")
    );
}

#[test]
fn hogwarts_turns_off_heavy_features() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, Some(2))
        .unwrap();
    let phoenix = "/Script/Phoenix.PhoenixGameSettings";
    assert_eq!(
        ini(&user, phoenix, "UpscaleMode").unwrap(),
        "AMD_FSR2_Performance"
    );
    assert_eq!(
        ini(&user, phoenix, "bIsUpscaleModeModified").unwrap(),
        "True"
    );
    assert_eq!(
        ini(&user, phoenix, "bEnableRaytracingShadows").unwrap(),
        "False"
    );
    assert_eq!(
        ini(&user, "RayTracing", "r.RayTracing.EnableInGame").unwrap(),
        "False"
    );
    assert_eq!(
        ini(&user, "ScalabilityGroups", "sg.PopulationQuality").unwrap(),
        "0"
    );
    assert_eq!(
        ini(&user, "ScalabilityGroups", "sg.ResolutionQuality").unwrap(),
        "100.000000"
    );
    assert_eq!(
        ini(&engine, "SystemSettings", "r.VolumetricFog").unwrap(),
        "0"
    );
    assert_eq!(
        ini(&engine, "SystemSettings", "r.Streaming.PoolSize").unwrap(),
        "1000"
    );
}

#[test]
fn unknown_items_are_not_invented_in_the_games_file() {
    let pc = pc();
    let (user, _) = pc.hogwarts();
    fs::write(&user, "[ScalabilityGroups]\r\nsg.ShadowQuality=2\r\n").unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, None)
        .unwrap();
    assert_eq!(
        fs::read_to_string(&user).unwrap(),
        "[ScalabilityGroups]\r\nsg.ShadowQuality=0\r\n"
    );
}

#[test]
fn utf16_stays_utf16() {
    let pc = pc();
    let (user, _) = pc.hogwarts();
    let wide = |s: &str| -> Vec<u8> {
        std::iter::once(0xFEFF)
            .chain(s.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect()
    };
    let original = wide(&String::from_utf8_lossy(HOGWARTS).replace("0.8", "0.8 ção"));
    fs::write(&user, &original).unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Light, None)
        .unwrap();
    let changed = fs::read(&user).unwrap();
    assert_eq!(&changed[..2], [0xFF, 0xFE]);
    assert_eq!(
        ini(&user, "ScalabilityGroups", "sg.ShadowQuality").unwrap(),
        "1"
    );
    pc.light.undo(&GameId::Hogwarts).unwrap();
    assert_eq!(fs::read(&user).unwrap(), original);
}

#[test]
fn missing_game_asks_to_open_it_once() {
    let pc = pc();
    let error = pc
        .light
        .apply(&GameId::FiveM, Level::Light, None)
        .unwrap_err();
    assert!(matches!(error, LightError::NeverOpened));
    assert!(error.to_string().contains("Abra o jogo uma vez"));
    assert!(!pc.light.is_found(&GameId::FiveM));
    assert!(matches!(
        pc.light.undo(&GameId::FiveM),
        Err(LightError::NotApplied)
    ));
}

#[test]
fn read_only_file_is_explained_and_nothing_changes() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    let mut locked = fs::metadata(&user).unwrap().permissions();
    locked.set_readonly(true);
    fs::set_permissions(&user, locked).unwrap();
    let error = pc
        .light
        .apply(&GameId::Hogwarts, Level::Light, None)
        .unwrap_err();
    assert!(matches!(error, LightError::ReadOnly(_)));
    assert!(error.to_string().contains("somente leitura"));
    assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    assert!(!engine.exists());
    assert_eq!(pc.light.level(&GameId::Hogwarts).unwrap(), None);
}

/// Arquivo sumido pode ser jogo desinstalado ou pasta que mudou: o original não é jogado fora.
#[test]
fn undo_without_the_file_keeps_the_original() {
    let pc = pc();
    let file = pc.fivem();
    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    let light = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    let error = pc.light.undo(&GameId::FiveM).unwrap_err();
    assert!(error.to_string().contains("continua guardado"), "{error}");
    fs::write(&file, light).unwrap();
    pc.light.undo(&GameId::FiveM).unwrap();
    assert_eq!(fs::read(&file).unwrap(), GTA);
}

/// O OneDrive passou a guardar a pasta Documentos.
#[test]
fn moved_documents_folder_still_undoes() {
    for reinstall in [false, true] {
        let pc = pc();
        let old = pc.put("Documentos/Rockstar Games/GTA V/settings.xml", GTA);
        pc.light
            .apply(&GameId::GtaV, Level::Lightest, None)
            .unwrap();
        let new = pc.put(
            "OneDrive/Documentos/Rockstar Games/GTA V/settings.xml",
            &fs::read(&old).unwrap(),
        );
        fs::remove_file(&old).unwrap();
        let at = |name: &str| pc.dir.path().join(name);
        let folders = Folders {
            documents: at("OneDrive/Documentos"),
            roaming: at("Roaming"),
            local: at("Local"),
        };
        let light = Light::new(folders, at("dados"));
        assert!(light.holds(&GameId::GtaV).unwrap());
        if reinstall {
            light.apply(&GameId::GtaV, Level::Light, None).unwrap();
        }
        light.undo(&GameId::GtaV).unwrap();
        assert_eq!(fs::read(&new).unwrap(), GTA);
    }
}

/// Impede a gravação de um arquivo, como faz um antivírus que o segura.
fn block(path: &Path) -> PathBuf {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".rodaleve");
    let beside = PathBuf::from(beside);
    fs::create_dir(&beside).unwrap();
    beside
}

#[test]
fn failed_level_change_can_still_be_undone() {
    for blocked in [0, 1] {
        let pc = pc();
        let (user, engine) = pc.hogwarts();
        pc.light
            .apply(&GameId::Hogwarts, Level::Lightest, None)
            .unwrap();
        let before = (fs::read(&user).unwrap(), fs::read(&engine).unwrap());
        let beside = block([&user, &engine][blocked]);
        assert!(
            pc.light
                .apply(&GameId::Hogwarts, Level::Light, None)
                .is_err()
        );
        assert_eq!(
            (fs::read(&user).unwrap(), fs::read(&engine).unwrap()),
            before
        );
        assert_eq!(
            pc.light.level(&GameId::Hogwarts).unwrap(),
            Some(Level::Lightest)
        );
        fs::remove_dir(beside).unwrap();
        pc.light.undo(&GameId::Hogwarts).unwrap();
        assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
        assert!(!engine.exists());
    }
}

#[test]
fn failed_first_install_leaves_nothing_behind() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    let beside = block(&engine);
    assert!(
        pc.light
            .apply(&GameId::Hogwarts, Level::Light, None)
            .is_err()
    );
    assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    assert!(!engine.exists());
    assert_eq!(pc.light.level(&GameId::Hogwarts).unwrap(), None);
    fs::remove_dir(beside).unwrap();
}

#[test]
fn broken_record_points_to_the_saved_original() {
    let pc = pc();
    let file = pc.fivem();
    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    let copy = pc
        .dir
        .path()
        .join("dados/originais/fivem-gta5_settings.xml");
    assert_eq!(fs::read(&copy).unwrap(), GTA);
    fs::write(pc.dir.path().join("dados/modo-leve-fivem.json"), [0; 40]).unwrap();
    for error in [
        pc.light.undo(&GameId::FiveM).unwrap_err(),
        pc.light
            .apply(&GameId::FiveM, Level::Lightest, None)
            .unwrap_err(),
    ] {
        assert!(error.to_string().contains("originais"), "{error}");
    }
    assert_eq!(fs::read(&copy).unwrap(), GTA);
    assert!(file.exists());
}

#[test]
fn hogwarts_never_gets_heavier() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    let lighter = "[SystemSettings]\r\nr.Shadow.MaxCSMResolution=256\r\nr.ViewDistanceScale=0.4\r\nfoliage.DensityScale=0\r\ngrass.DensityScale=0\r\nr.Streaming.PoolSize=700\r\n";
    let phoenix = "/Script/Phoenix.PhoenixGameSettings";
    for level in [Level::Light, Level::Lighter, Level::Lightest] {
        for mode in [
            "DLSS_Performance",
            "DLSS_UltraPerformance",
            "AMD_FSR2_Performance",
        ] {
            let settings = String::from_utf8_lossy(HOGWARTS).replace("AMD_FSR2_Quality", mode);
            fs::write(&user, settings).unwrap();
            fs::write(&engine, lighter).unwrap();
            pc.light.apply(&GameId::Hogwarts, level, Some(2)).unwrap();
            assert_eq!(ini(&user, phoenix, "UpscaleMode").unwrap(), mode);
            for (key, value) in [
                ("r.Shadow.MaxCSMResolution", "256"),
                ("r.ViewDistanceScale", "0.4"),
                ("foliage.DensityScale", "0"),
                ("grass.DensityScale", "0"),
                ("r.Streaming.PoolSize", "700"),
            ] {
                assert_eq!(ini(&engine, "SystemSettings", key).unwrap(), value, "{key}");
            }
            pc.light.undo(&GameId::Hogwarts).unwrap();
        }
    }
}

#[test]
fn upscaler_keeps_the_brand_the_person_uses() {
    let pc = pc();
    let (user, _) = pc.hogwarts();
    let settings = String::from_utf8_lossy(HOGWARTS).replace("AMD_FSR2_Quality", "DLSS_Quality");
    fs::write(&user, settings).unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, None)
        .unwrap();
    let mode = ini(&user, "/Script/Phoenix.PhoenixGameSettings", "UpscaleMode").unwrap();
    assert_eq!(mode, "DLSS_Performance");
}

#[test]
fn image_larger_than_the_screen_is_turned_off() {
    let pc = pc();
    let heavy = String::from_utf8_lossy(GTA)
        .replace("<SamplingMode value=\"0\"", "<SamplingMode value=\"9\"");
    let file = pc.put("Roaming/CitizenFX/gta5_settings.xml", heavy.as_bytes());
    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    assert_eq!(gta(&file, "graphics", "SamplingMode"), "0");
}

#[test]
fn nothing_to_change_is_not_called_installed() {
    let pc = pc();
    pc.put("Roaming/CitizenFX/gta5_settings.xml", b"");
    let error = pc
        .light
        .apply(&GameId::FiveM, Level::Light, None)
        .unwrap_err();
    assert!(matches!(error, LightError::NothingToChange));
    assert_eq!(pc.light.level(&GameId::FiveM).unwrap(), None);
}

#[test]
fn undo_puts_back_items_the_game_dropped() {
    let pc = pc();
    let (_, engine) = pc.hogwarts();
    fs::write(&engine, "[SystemSettings]\r\nr.ViewDistanceScale=1.5\r\n").unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, None)
        .unwrap();
    fs::write(&engine, "[Core.System]\r\nPaths=a\r\n").unwrap();
    pc.light.undo(&GameId::Hogwarts).unwrap();
    assert_eq!(
        ini(&engine, "SystemSettings", "r.ViewDistanceScale").unwrap(),
        "1.5"
    );
}

/// O app fechou depois de guardar o original e antes de terminar a troca.
#[test]
fn interrupted_change_can_still_be_undone() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, None)
        .unwrap();
    fs::write(&user, HOGWARTS).unwrap();
    pc.light.undo(&GameId::Hogwarts).unwrap();
    assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    assert!(!engine.exists());
}

#[test]
fn never_makes_the_game_heavier() {
    let pc = pc();
    let lighter = String::from_utf8_lossy(GTA)
        .replace("<TextureQuality value=\"2\"", "<TextureQuality value=\"0\"")
        .replace("<SamplingMode value=\"0\"", "<SamplingMode value=\"1\"");
    let file = pc.put("Roaming/CitizenFX/gta5_settings.xml", lighter.as_bytes());
    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    assert_eq!(gta(&file, "graphics", "TextureQuality"), "0");
    assert_eq!(gta(&file, "graphics", "SamplingMode"), "1");
}

#[test]
fn notices_when_the_game_replaced_the_settings() {
    let pc = pc();
    let file = pc.fivem();
    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    assert!(pc.light.holds(&GameId::FiveM).unwrap());
    fs::write(&file, GTA).unwrap();
    assert!(!pc.light.holds(&GameId::FiveM).unwrap());
}

#[test]
fn undo_restores_items_even_if_the_game_adjusted_them() {
    let pc = pc();
    let file = pc.fivem();
    pc.light
        .apply(&GameId::FiveM, Level::Lightest, None)
        .unwrap();
    let adjusted = fs::read_to_string(&file)
        .unwrap()
        .replace("<ShadowQuality value=\"0\"", "<ShadowQuality value=\"1\"");
    fs::write(&file, adjusted).unwrap();
    pc.light.undo(&GameId::FiveM).unwrap();
    assert_eq!(fs::read(&file).unwrap(), GTA);
}

/// No Hogwarts Legacy, o nível Supernova corta distância, sombra e detalhe no motor do jogo.
#[test]
fn supernova_cuts_deeper_in_hogwarts() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    let before = fs::read(&user).unwrap();
    let value = |key: &str| ini(&engine, "SystemSettings", key).unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Lightest, Some(8))
        .unwrap();
    assert_eq!(value("r.ViewDistanceScale"), "0.6");
    pc.light
        .apply(&GameId::Hogwarts, Level::Supernova, Some(8))
        .unwrap();
    assert_eq!(value("r.ViewDistanceScale"), "0.4");
    assert_eq!(value("grass.DensityScale"), "0");
    assert_eq!(value("r.StaticMeshLODDistanceScale"), "3");
    assert_eq!(
        ini(&user, "/Script/Phoenix.PhoenixGameSettings", "UpscaleMode").unwrap(),
        "AMD_FSR2_Performance"
    );
    pc.light.undo(&GameId::Hogwarts).unwrap();
    assert_eq!(fs::read(&user).unwrap(), before);
}

/// No GTA V e no FiveM, "O mais leve" já é o fundo: pedir mais dá o mesmo resultado.
#[test]
fn gta_has_nothing_below_the_lightest() {
    let (one, two) = (pc(), pc());
    let (a, b) = (one.fivem(), two.fivem());
    one.light
        .apply(&GameId::FiveM, Level::Lightest, None)
        .unwrap();
    two.light
        .apply(&GameId::FiveM, Level::Supernova, None)
        .unwrap();
    assert_eq!(fs::read(a).unwrap(), fs::read(b).unwrap());
    assert!(!one.light.can_cap(&GameId::FiveM).unwrap());
}

/// Um registro da versão 0.4 não tem o limite de quadros.
#[test]
fn records_from_the_previous_version_still_work() {
    let pc = pc();
    let file = pc.fivem();
    let before = fs::read(&file).unwrap();
    pc.light.apply(&GameId::FiveM, Level::Light, None).unwrap();
    let record = pc.dir.path().join("dados/modo-leve-fivem.json");
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    assert!(old.as_object_mut().unwrap().remove("cap").is_some());
    fs::write(&record, old.to_string()).unwrap();
    assert!(pc.light.holds(&GameId::FiveM).unwrap());
    assert_eq!(
        pc.light.tune(&GameId::FiveM).unwrap(),
        Some(Level::Light.into())
    );
    pc.light.undo(&GameId::FiveM).unwrap();
    assert_eq!(fs::read(&file).unwrap(), before);
}

/// Quem já simplificou mais os objetos por conta própria não volta atrás.
#[test]
fn supernova_keeps_what_was_already_simpler() {
    let pc = pc();
    let (_, engine) = pc.hogwarts();
    fs::write(
        &engine,
        "[SystemSettings]\r\nr.StaticMeshLODDistanceScale=5\r\nr.SkeletalMeshLODBias=0\r\n",
    )
    .unwrap();
    pc.light
        .apply(&GameId::Hogwarts, Level::Supernova, Some(8))
        .unwrap();
    let value = |key: &str| ini(&engine, "SystemSettings", key).unwrap();
    assert_eq!(value("r.StaticMeshLODDistanceScale"), "5");
    assert_eq!(value("r.SkeletalMeshLODBias"), "1");
}

fn arcanemp() -> GameId {
    "arcanemp".to_owned().try_into().expect("o ArcaneMP")
}

const PHOENIX: &str = "/Script/Phoenix.PhoenixGameSettings";

impl Pc {
    /// O ArcaneMP abre o Hogwarts Legacy com uma pasta só dele.
    fn arcanemp(&self) -> (PathBuf, PathBuf) {
        let folder = "Local/Hogwarts Legacy/ArcaneMP/Saved/Config/WindowsNoEditor";
        (
            self.put(&format!("{folder}/GameUserSettings.ini"), HOGWARTS),
            self.dir.path().join(folder).join("Engine.ini"),
        )
    }
    fn saved_options(&self, account: &str, content: &[u8]) -> PathBuf {
        let folder = "Local/Hogwarts Legacy/ArcaneMP/Saved/SaveGames";
        self.put(&format!("{folder}/{account}/SavedUserOptions.sav"), content)
    }
}

fn name(text: &str) -> Vec<u8> {
    let mut bytes = (text.len() as u32 + 1).to_le_bytes().to_vec();
    bytes.extend(text.as_bytes());
    bytes.push(0);
    bytes
}

/// Um arquivo salvo da Unreal: um item qualquer, os ajustes como texto e o fim.
fn sav(settings: &[u8]) -> Vec<u8> {
    [
        b"GVAS\x02\0\0\0".to_vec(),
        name("SavedUserOptions"),
        name("Version"),
        name("IntProperty"),
        4_u64.to_le_bytes().to_vec(),
        vec![0, 7, 0, 0, 0],
        name("SettingsData"),
        name("ArrayProperty"),
        (settings.len() as u64 + 4).to_le_bytes().to_vec(),
        name("ByteProperty"),
        vec![0],
        (settings.len() as u32).to_le_bytes().to_vec(),
        settings.to_vec(),
        name("None"),
        vec![0; 4],
    ]
    .concat()
}

/// Até a 0.5.2 o modo leve mudava só a pasta do jogo normal, que o ArcaneMP nem abre.
#[test]
fn light_mode_reaches_the_folder_arcanemp_really_uses() {
    let pc = pc();
    let (normal, _) = pc.hogwarts();
    let (user, engine) = pc.arcanemp();
    pc.light
        .apply(&arcanemp(), Level::Lightest, Some(8))
        .unwrap();
    assert_eq!(
        fs::read(&normal).unwrap(),
        HOGWARTS,
        "o jogo normal não muda"
    );
    assert_eq!(
        ini(&user, PHOENIX, "UpscaleMode").unwrap(),
        "AMD_FSR2_Performance"
    );
    // Todas as formas de gerar quadros derrubam o ArcaneMP.
    assert_eq!(
        ini(&user, PHOENIX, "NvidiaFrameGeneration").unwrap(),
        "False"
    );
    assert_eq!(
        ini(&engine, "SystemSettings", "r.VolumetricFog").unwrap(),
        "0"
    );
    assert!(pc.light.holds(&arcanemp()).unwrap());

    pc.light.undo(&arcanemp()).unwrap();
    assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    assert!(!engine.exists());
}

/// Com muita gente perto quem segura é o processador, e o que pesa são os personagens.
#[test]
fn arcanemp_draws_simpler_people() {
    let pc = pc();
    let (_, engine) = pc.arcanemp();
    for (level, bias) in [
        (Level::Light, "1"),
        (Level::Lighter, "2"),
        (Level::Lightest, "2"),
        (Level::Supernova, "2"),
    ] {
        pc.light.apply(&arcanemp(), level, None).unwrap();
        let value = ini(&engine, "SystemSettings", "r.SkeletalMeshLODBias");
        assert_eq!(value.unwrap(), bias, "{level:?}");
    }
}

/// O jogo guarda os ajustes em dois lugares, e o arquivo salvo vale mais que o `.ini`.
#[test]
fn the_second_copy_of_the_settings_changes_too() {
    let pc = pc();
    pc.arcanemp();
    let file = pc.saved_options("76561190000000000", &sav(HOGWARTS));
    pc.light.apply(&arcanemp(), Level::Lighter, None).unwrap();
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();

    let mut expected = String::from_utf8(HOGWARTS.to_vec()).unwrap();
    for (section, key, value) in [
        (PHOENIX, "UpscaleMode", "AMD_FSR2_Performance"),
        ("ScalabilityGroups", "sg.ShadowQuality", "0"),
    ] {
        assert_eq!(ini(&file, section, key).unwrap(), value);
        assert!(edit::set(&mut expected, Format::Ini, section, key, value));
    }
    // Os dois tamanhos que o arquivo guarda têm de bater com o texto novo.
    let now = fs::read(&file).unwrap();
    let text = Text::from_bytes(&now).text;
    assert_eq!(now, sav(text.as_bytes()));
    assert!(pc.light.holds(&arcanemp()).unwrap());

    pc.light.undo(&arcanemp()).unwrap();
    assert_eq!(fs::read(&file).unwrap(), sav(HOGWARTS));
}

#[test]
fn undo_keeps_what_the_game_saved_in_the_second_copy() {
    let pc = pc();
    pc.arcanemp();
    let file = pc.saved_options("1", &sav(HOGWARTS));
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
    let quieter = |bytes: &[u8]| {
        Text::from_bytes(bytes)
            .text
            .replace("MasterVolume=0.8", "MasterVolume=0.25")
    };
    let now = fs::read(&file).unwrap();
    fs::write(&file, sav(quieter(&now).as_bytes())).unwrap();
    pc.light.undo(&arcanemp()).unwrap();
    assert_eq!(fs::read(&file).unwrap(), sav(quieter(HOGWARTS).as_bytes()));
}

/// É um arquivo salvo da pessoa: se algo nele não for como se espera, nem um byte muda.
#[test]
fn a_second_copy_that_is_not_understood_is_left_alone() {
    let good = sav(HOGWARTS);
    let at = |text: &str| good.windows(text.len()).position(|w| w == text.as_bytes());
    let count = at("ByteProperty").unwrap() + "ByteProperty\0\0".len();
    let mut wrong_count = good.clone();
    wrong_count[count] ^= 1;
    let twice = [good.clone(), good.clone()].concat();
    let followed = [good.clone(), name("Outro")].concat();
    let not_a_save = good[1..].to_vec();
    let cut = good[..good.len() - 200].to_vec();
    for strange in [wrong_count, twice, followed, not_a_save, cut, Vec::new()] {
        let pc = pc();
        let (user, _) = pc.arcanemp();
        let file = pc.saved_options("1", &strange);
        pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
        assert_eq!(fs::read(&file).unwrap(), strange);
        assert_ne!(fs::read(&user).unwrap(), HOGWARTS, "o resto muda");
        assert!(pc.light.holds(&arcanemp()).unwrap());
        pc.light.undo(&arcanemp()).unwrap();
        assert_eq!(fs::read(&file).unwrap(), strange);
        assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    }
}

/// O jogo só cria a segunda cópia depois. Desfazer não pode apagar um arquivo que é dele.
#[test]
fn a_second_copy_that_appeared_later_is_never_deleted() {
    for content in [sav(HOGWARTS), sav(b""), b"outra coisa".to_vec(), Vec::new()] {
        let pc = pc();
        pc.arcanemp();
        pc.light.apply(&arcanemp(), Level::Light, None).unwrap();
        let file = pc.saved_options("1", &content);
        pc.light.undo(&arcanemp()).unwrap();
        assert_eq!(fs::read(&file).unwrap(), content);
    }
}

/// Só o `.ini` já estava leve: a outra cópia ainda precisa mudar, porque é ela que vale.
#[test]
fn a_heavy_second_copy_is_enough_to_change() {
    let pc = pc();
    let (user, _) = pc.arcanemp();
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
    let light = fs::read(&user).unwrap();
    pc.light.undo(&arcanemp()).unwrap();
    fs::write(&user, &light).unwrap();
    let file = pc.saved_options("1", &sav(HOGWARTS));
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
    assert_eq!(
        ini(&file, "ScalabilityGroups", "sg.ShadowQuality").unwrap(),
        "0"
    );
}

/// Cada conta tem a própria cópia. O original de uma nunca pode ir parar na outra.
#[test]
fn every_account_gets_its_own_settings_back() {
    let other = String::from_utf8(HOGWARTS.to_vec())
        .unwrap()
        .replace("sg.ShadowQuality=2", "sg.ShadowQuality=3");
    assert_ne!(other.as_bytes(), HOGWARTS);
    let shadows = |file: &Path| ini(file, "ScalabilityGroups", "sg.ShadowQuality").unwrap();

    let pc = pc();
    pc.arcanemp();
    let first = pc.saved_options("111", &sav(HOGWARTS));
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
    assert!(pc.light.holds(&arcanemp()).unwrap());

    // Outra pessoa da casa joga pela primeira vez, e a cópia dela nasce pesada.
    let second = pc.saved_options("222", &sav(other.as_bytes()));
    assert!(!pc.light.holds(&arcanemp()).unwrap(), "falta a conta nova");
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
    assert_eq!(
        (shadows(&first), shadows(&second)),
        ("0".into(), "0".into())
    );
    assert!(pc.light.holds(&arcanemp()).unwrap());

    let kept = |account: &str| {
        let name = format!("dados/originais/arcanemp-{account}-SavedUserOptions.sav");
        fs::read(pc.dir.path().join(name)).unwrap()
    };
    assert_eq!(kept("111"), sav(HOGWARTS));
    assert_eq!(kept("222"), sav(other.as_bytes()));

    pc.light.undo(&arcanemp()).unwrap();
    assert_eq!(fs::read(&first).unwrap(), sav(HOGWARTS));
    assert_eq!(fs::read(&second).unwrap(), sav(other.as_bytes()));
}

#[test]
fn an_account_that_was_deleted_is_not_brought_back() {
    let pc = pc();
    pc.arcanemp();
    let first = pc.saved_options("111", &sav(HOGWARTS));
    let second = pc.saved_options("222", &sav(HOGWARTS));
    pc.light.apply(&arcanemp(), Level::Lightest, None).unwrap();
    fs::remove_dir_all(first.parent().unwrap()).unwrap();
    assert!(pc.light.holds(&arcanemp()).unwrap());
    pc.light.undo(&arcanemp()).unwrap();
    assert!(!first.exists());
    assert_eq!(fs::read(&second).unwrap(), sav(HOGWARTS));
}
