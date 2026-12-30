//! Modo leve em jogos feitos na Unreal, achados sozinhos.

use rodaleve_core::{
    aim::Tune,
    games::{Folders, GameId, Level, discover},
    light::{Light, LightError},
};
use std::{fs, path::PathBuf};

const SETTINGS: &str = "[/Script/Pal.PalGameLocalSettings]\r\nbUseVSync=True\r\nFrameRateLimit=60.000000\r\n\r\n[ScalabilityGroups]\r\nsg.ResolutionQuality=100.000000\r\nsg.ViewDistanceQuality=3\r\nsg.ShadowQuality=3\r\nsg.TextureQuality=3\r\nsg.GlobalIlluminationQuality=0\r\n";

struct Home {
    dir: tempfile::TempDir,
    folders: Folders,
}

fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let folders = Folders {
        documents: dir.path().join("Documentos"),
        roaming: dir.path().join("Roaming"),
        local: dir.path().join("Local"),
    };
    Home { dir, folders }
}

impl Home {
    fn game(&self, name: &str, config: &str, text: &str) -> PathBuf {
        let folder = self
            .folders
            .local
            .join(name)
            .join("Saved/Config")
            .join(config);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("GameUserSettings.ini");
        fs::write(&path, text).unwrap();
        path
    }
    fn light(&self) -> Light {
        Light::new(self.folders.clone(), self.dir.path().join("dados"))
    }
}

#[test]
fn finds_every_unreal_game_and_nothing_else() {
    let home = home();
    home.game("Pal", "Windows", SETTINGS);
    home.game("FortniteGame", "WindowsClient", SETTINGS);
    home.game("OldGame", "WindowsNoEditor", SETTINGS);
    // Já tem página própria, com ajustes melhores.
    home.game("Hogwarts Legacy", "WindowsNoEditor", SETTINGS);
    // A loja da Epic também é feita na Unreal.
    home.game("EpicGamesLauncher", "Windows", SETTINGS);
    home.game("SemQualidade", "Windows", "[Outra]\r\na=1\r\n");
    fs::create_dir_all(home.folders.local.join("Temp")).unwrap();

    let found = discover(&home.folders);
    let names: Vec<String> = found.iter().map(GameId::name).collect();
    assert_eq!(names, ["Fortnite", "OldGame", "Palworld"]);
}

#[test]
fn lightens_and_goes_back_to_the_same_bytes() {
    let home = home();
    let path = home.game("Pal", "Windows", SETTINGS);
    let game = GameId::Unreal("Pal".into());
    let light = home.light();

    light.apply(&game, Level::Lighter, Some(8)).unwrap();
    let now = fs::read_to_string(&path).unwrap();
    for line in [
        "bUseVSync=False",
        "FrameRateLimit=60.000000",
        "sg.ResolutionQuality=85",
        "sg.ViewDistanceQuality=0",
        "sg.ShadowQuality=0",
        // 8 GB de placa: a textura cabe e não custa FPS.
        "sg.TextureQuality=2",
        "sg.GlobalIlluminationQuality=0",
    ] {
        assert!(now.contains(line), "{line}\n{now}");
    }
    assert!(!now.contains("sg.FoliageQuality"), "não inventa item");
    assert!(light.holds(&game).unwrap());

    light.undo(&game).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), SETTINGS);
}

#[test]
fn little_video_memory_lowers_the_textures_too() {
    let home = home();
    let path = home.game("Pal", "Windows", SETTINGS);
    let game = GameId::Unreal("Pal".into());
    home.light().apply(&game, Level::Lighter, Some(2)).unwrap();
    let now = fs::read_to_string(path).unwrap();
    assert!(now.contains("sg.TextureQuality=0"), "{now}");
}

/// Na Unreal 5, zero quer dizer "automático", e não a menor imagem.
#[test]
fn automatic_resolution_is_left_alone() {
    let home = home();
    let text = SETTINGS.replace("=100.000000", "=0");
    let path = home.game("Pal", "Windows", &text);
    let game = GameId::Unreal("Pal".into());
    home.light().apply(&game, Level::Lightest, None).unwrap();
    let now = fs::read_to_string(&path).unwrap();
    assert!(now.contains("sg.ResolutionQuality=0\r\n"), "{now}");
    // Metade nunca é mais do que o automático escolhe.
    home.light().apply(&game, Level::Supernova, None).unwrap();
    let now = fs::read_to_string(&path).unwrap();
    assert!(now.contains("sg.ResolutionQuality=50\r\n"), "{now}");
    home.light().undo(&game).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn already_light_game_is_left_alone() {
    let home = home();
    let text = "[ScalabilityGroups]\r\nsg.ShadowQuality=0\r\n";
    let path = home.game("Pal", "Windows", text);
    let game = GameId::Unreal("Pal".into());
    let result = home.light().apply(&game, Level::Lightest, None);
    assert!(matches!(result, Err(LightError::NothingToChange)));
    assert_eq!(fs::read_to_string(path).unwrap(), text);
}

#[test]
fn the_name_travels_as_text_and_cannot_leave_the_folder() {
    let game = GameId::Unreal("Pal".into());
    assert_eq!(serde_json::to_string(&game).unwrap(), "\"unreal:Pal\"");
    let read = |text: &str| serde_json::from_str::<GameId>(text);
    assert_eq!(read("\"unreal:Pal\"").unwrap(), game);
    assert_eq!(read("\"fivem\"").unwrap(), GameId::FiveM);
    for bad in [
        "\"unreal:..\"",
        "\"unreal:a/b\"",
        "\"unreal:a\\\\b\"",
        "\"unreal:\"",
        "\"outro\"",
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

/// O nível Supernova desenha um quarto dos pontos da tela.
#[test]
fn supernova_goes_below_the_lightest() {
    let home = home();
    let path = home.game("Pal", "Windows", SETTINGS);
    let game = GameId::Unreal("Pal".into());
    let light = home.light();
    light.apply(&game, Level::Lightest, Some(8)).unwrap();
    assert_eq!(light.pixels(&game).unwrap(), Some(45));
    light.apply(&game, Level::Supernova, Some(8)).unwrap();
    assert_eq!(light.pixels(&game).unwrap(), Some(25));
    light.undo(&game).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), SETTINGS);
}

#[test]
fn the_cap_uses_the_games_own_limit_and_goes_back() {
    let home = home();
    let text = SETTINGS.replace("FrameRateLimit=60", "FrameRateLimit=0");
    let path = home.game("Pal", "Windows", &text);
    let game = GameId::Unreal("Pal".into());
    let light = home.light();
    assert!(light.can_cap(&game).unwrap());
    let tune = Tune {
        level: Level::Light,
        cap: Some(75),
    };
    light.apply(&game, tune, Some(8)).unwrap();
    let now = fs::read_to_string(&path).unwrap();
    assert!(now.contains("FrameRateLimit=75.000000"), "{now}");
    assert_eq!(light.tune(&game).unwrap(), Some(tune));
    // O jogo grava do jeito dele, e continua valendo.
    fs::write(&path, now.replace("75.000000", "75.0")).unwrap();
    assert!(light.holds(&game).unwrap());
    light.undo(&game).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_game_without_its_own_limit_is_not_given_one() {
    let home = home();
    let text = SETTINGS.replace("FrameRateLimit=60.000000\r\n", "");
    let path = home.game("Pal", "Windows", &text);
    let game = GameId::Unreal("Pal".into());
    let light = home.light();
    assert!(!light.can_cap(&game).unwrap());
    let tune = Tune {
        level: Level::Light,
        cap: Some(60),
    };
    light.apply(&game, tune, None).unwrap();
    assert!(
        !fs::read_to_string(&path)
            .unwrap()
            .contains("FrameRateLimit")
    );
}
