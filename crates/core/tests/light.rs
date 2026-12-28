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

    pc.light.apply(GameId::FiveM, Level::Light, None).unwrap();
    assert_eq!(read(&keys), ["1", "1", "0", "0", "0.500000"]);
    pc.light.apply(GameId::FiveM, Level::Lighter, None).unwrap();
    assert_eq!(read(&keys), ["1", "0", "0", "3", "0.000000"]);
    pc.light
        .apply(GameId::FiveM, Level::Lightest, None)
        .unwrap();
    assert_eq!(read(&keys), ["0", "0", "0", "1", "0.000000"]);
    assert_eq!(gta(&file, "video", "VSync"), "0");
    assert_eq!(
        gta(&file, "video", "ScreenHeight"),
        "1080",
        "a janela não muda"
    );
    assert_eq!(
        pc.light.level(GameId::FiveM).unwrap(),
        Some(Level::Lightest)
    );
}

#[test]
fn small_screens_are_not_cut_in_half() {
    let pc = pc();
    let small = String::from_utf8_lossy(GTA).replace("\"1080\"", "\"768\"");
    let file = pc.put("Roaming/CitizenFX/gta5_settings.xml", small.as_bytes());
    pc.light
        .apply(GameId::FiveM, Level::Lightest, None)
        .unwrap();
    assert_eq!(gta(&file, "graphics", "SamplingMode"), "2");
}

#[test]
fn gta_and_fivem_are_separate() {
    let pc = pc();
    let fivem = pc.fivem();
    let gta5 = pc.put("Documentos/Rockstar Games/GTA V/settings.xml", GTA);
    pc.light.apply(GameId::GtaV, Level::Lightest, None).unwrap();
    assert_eq!(fs::read(&fivem).unwrap(), GTA);
    assert_ne!(fs::read(&gta5).unwrap(), GTA);
    assert_eq!(pc.light.level(GameId::FiveM).unwrap(), None);
}

#[test]
fn undo_gives_back_the_same_bytes() {
    let pc = pc();
    let fivem = pc.fivem();
    let (user, engine) = pc.hogwarts();
    for game in [GameId::FiveM, GameId::Hogwarts] {
        pc.light.apply(game, Level::Lighter, None).unwrap();
        pc.light.apply(game, Level::Lightest, None).unwrap();
        pc.light.undo(game).unwrap();
        assert_eq!(pc.light.level(game).unwrap(), None);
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
        .apply(GameId::Hogwarts, Level::Lightest, Some(2))
        .unwrap();
    // O jogo regrava o arquivo quando a pessoa muda o volume.
    let saved = fs::read_to_string(&user)
        .unwrap()
        .replace("MasterVolume=0.8", "MasterVolume=0.3");
    fs::write(&user, saved).unwrap();
    pc.light.undo(GameId::Hogwarts).unwrap();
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
        .apply(GameId::Hogwarts, Level::Lightest, Some(2))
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
        .apply(GameId::Hogwarts, Level::Lightest, None)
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
        .apply(GameId::Hogwarts, Level::Light, None)
        .unwrap();
    let changed = fs::read(&user).unwrap();
    assert_eq!(&changed[..2], [0xFF, 0xFE]);
    assert_eq!(
        ini(&user, "ScalabilityGroups", "sg.ShadowQuality").unwrap(),
        "1"
    );
    pc.light.undo(GameId::Hogwarts).unwrap();
    assert_eq!(fs::read(&user).unwrap(), original);
}

#[test]
fn missing_game_asks_to_open_it_once() {
    let pc = pc();
    let error = pc
        .light
        .apply(GameId::FiveM, Level::Light, None)
        .unwrap_err();
    assert!(matches!(error, LightError::NeverOpened));
    assert!(error.to_string().contains("Abra o jogo uma vez"));
    assert!(!pc.light.is_found(GameId::FiveM));
    assert!(matches!(
        pc.light.undo(GameId::FiveM),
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
        .apply(GameId::Hogwarts, Level::Light, None)
        .unwrap_err();
    assert!(matches!(error, LightError::ReadOnly(_)));
    assert!(error.to_string().contains("somente leitura"));
    assert_eq!(fs::read(&user).unwrap(), HOGWARTS);
    assert!(!engine.exists());
    assert_eq!(pc.light.level(GameId::Hogwarts).unwrap(), None);
}

#[test]
fn undo_after_the_game_was_uninstalled_only_forgets() {
    let pc = pc();
    let file = pc.fivem();
    pc.light.apply(GameId::FiveM, Level::Light, None).unwrap();
    fs::remove_file(&file).unwrap();
    pc.light.undo(GameId::FiveM).unwrap();
    assert!(!file.exists());
    assert_eq!(pc.light.level(GameId::FiveM).unwrap(), None);
}

/// O app fechou depois de guardar o original e antes de terminar a troca.
#[test]
fn interrupted_change_can_still_be_undone() {
    let pc = pc();
    let (user, engine) = pc.hogwarts();
    pc.light
        .apply(GameId::Hogwarts, Level::Lightest, None)
        .unwrap();
    fs::write(&user, HOGWARTS).unwrap();
    pc.light.undo(GameId::Hogwarts).unwrap();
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
    pc.light.apply(GameId::FiveM, Level::Light, None).unwrap();
    assert_eq!(gta(&file, "graphics", "TextureQuality"), "0");
    assert_eq!(gta(&file, "graphics", "SamplingMode"), "1");
}

#[test]
fn notices_when_the_game_replaced_the_settings() {
    let pc = pc();
    let file = pc.fivem();
    pc.light.apply(GameId::FiveM, Level::Light, None).unwrap();
    assert!(pc.light.holds(GameId::FiveM).unwrap());
    fs::write(&file, GTA).unwrap();
    assert!(!pc.light.holds(GameId::FiveM).unwrap());
}

#[test]
fn undo_restores_items_even_if_the_game_adjusted_them() {
    let pc = pc();
    let file = pc.fivem();
    pc.light
        .apply(GameId::FiveM, Level::Lightest, None)
        .unwrap();
    let adjusted = fs::read_to_string(&file)
        .unwrap()
        .replace("<ShadowQuality value=\"0\"", "<ShadowQuality value=\"1\"");
    fs::write(&file, adjusted).unwrap();
    pc.light.undo(GameId::FiveM).unwrap();
    assert_eq!(fs::read(&file).unwrap(), GTA);
}
