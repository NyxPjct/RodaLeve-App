use rodaleve_core::{
    cores::Cores,
    desk::{Before, Desk, Front, Held, Program},
    engine::Engine,
    games::{Folders, GameId, Level},
    hardware::{Gpu, Pc},
    process::{Process, matches},
    system::{Slot, System, Value},
    verdict::Rating,
};
use std::{fs, io, sync::Mutex};

const GTA: &[u8] = include_bytes!("dados/gta5_settings.xml");

static NONE: &[&str] = &[];

struct Home {
    dir: tempfile::TempDir,
    engine: Engine,
    open: &'static Mutex<Vec<&'static str>>,
}

fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let folders = Folders {
        documents: at("Documentos"),
        roaming: at("Roaming"),
        local: at("Local"),
    };
    fs::create_dir_all(at("Roaming/CitizenFX")).unwrap();
    fs::write(at("Roaming/CitizenFX/gta5_settings.xml"), GTA).unwrap();
    let open: &'static Mutex<Vec<&'static str>> = Box::leak(Box::new(Mutex::new(NONE.to_vec())));
    let pc = Pc {
        ram_mb: 8_080,
        cpu: "Intel(R) Core(TM) i3-4170 CPU @ 3.70GHz".into(),
        threads: 4,
        gpus: vec![Gpu {
            name: "NVIDIA GeForce GTX 750 Ti".into(),
            vram_mb: 2_000,
        }],
    };
    let engine = Engine::new(folders, at("dados"), Ok(pc)).with_processes(move |patterns| {
        let open = open.lock().unwrap();
        Ok(open
            .iter()
            .filter(|name| patterns.iter().any(|pattern| matches(pattern, name)))
            .map(|name| Process {
                id: 7,
                parent: 1,
                name: (*name).into(),
            })
            .collect())
    });
    Home { dir, engine, open }
}

fn game(home: &Home, id: &GameId) -> rodaleve_core::engine::GameView {
    home.engine
        .view()
        .games
        .into_iter()
        .find(|game| game.id == *id)
        .unwrap()
}

/// Liga o modo leve em um jogo, pelo Modo Monstro.
fn turn_on(home: &Home, id: GameId) -> Vec<String> {
    home.engine.turn_on(&[], &[id]).unwrap()
}

#[test]
fn shows_the_pc_and_every_game() {
    let home = home();
    let view = home.engine.view();
    assert_eq!(view.pc.unwrap().ram_gb, 8);
    let ids: Vec<_> = view
        .games
        .iter()
        .map(|game| (game.id.clone(), game.found))
        .collect();
    assert_eq!(
        ids,
        [
            (GameId::FiveM, true),
            (GameId::GtaV, false),
            (GameId::ArcaneMp, false),
            (GameId::Hogwarts, false)
        ]
    );
    let fivem = &view.games[0];
    assert_eq!(fivem.verdict.as_ref().unwrap().rating, Rating::Fair);
    assert_eq!(fivem.level, None);
}

#[test]
fn installs_and_undoes() {
    let home = home();
    assert!(turn_on(&home, GameId::FiveM).is_empty());
    let fivem = game(&home, &GameId::FiveM);
    assert_eq!(fivem.level, Some(Level::Lighter), "o indicado para este PC");
    assert!(fivem.pixels.is_some_and(|pixels| pixels < 100));
    assert!(home.engine.turn_off().unwrap().is_empty());
    let fivem = game(&home, &GameId::FiveM);
    assert_eq!((fivem.level, fivem.pixels), (None, None));
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    assert_eq!(fs::read(file).unwrap(), GTA);
}

#[test]
fn an_open_game_is_not_touched() {
    let home = home();
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let open = || home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    let refused = "FiveM: Feche o FiveM antes. Ele regrava as configurações quando fecha.";
    open();
    assert_eq!(turn_on(&home, GameId::FiveM), [refused]);
    assert_eq!(fs::read(&file).unwrap(), GTA);
    home.close_games();
    turn_on(&home, GameId::FiveM);
    let light = fs::read(&file).unwrap();
    open();
    assert_eq!(home.engine.turn_off().unwrap(), [refused]);
    assert_eq!(fs::read(&file).unwrap(), light);
}

#[test]
fn unknown_pc_still_installs() {
    let home = home();
    let dir = home.dir.path();
    let folders = Folders {
        documents: dir.join("Documentos"),
        roaming: dir.join("Roaming"),
        local: dir.join("Local"),
    };
    let engine = Engine::new(
        folders,
        dir.join("outros"),
        Err(std::io::Error::other("falhou")),
    );
    let view = engine.view();
    assert!(view.pc.is_none() && view.games[0].verdict.is_none());
    engine.turn_on(&[], &[GameId::FiveM]).unwrap();
    assert_eq!(engine.view().games[0].level, Some(Level::Lighter));
}

#[test]
fn a_broken_record_only_blocks_its_own_game() {
    let home = home();
    fs::create_dir_all(home.dir.path().join("dados")).unwrap();
    fs::write(home.dir.path().join("dados/modo-leve-fivem.json"), "{").unwrap();
    let view = home.engine.view();
    assert_eq!(view.games.len(), GameId::KNOWN.len());
    assert!(
        view.games[0]
            .problem
            .as_ref()
            .unwrap()
            .contains("originais")
    );
    assert_eq!(view.games[1].problem, None);
}

/// Um Windows que aceita tudo.
#[derive(Clone, Default)]
struct Accepts(std::sync::Arc<std::sync::Mutex<Vec<(Slot, Value)>>>);
impl System for Accepts {
    fn read(&self, slot: &Slot) -> std::io::Result<Option<Value>> {
        let values = self.0.lock().unwrap();
        Ok(values
            .iter()
            .find(|(s, _)| s == slot)
            .map(|(_, v)| v.clone()))
    }
    fn write(&self, slot: &Slot, value: Option<&Value>) -> std::io::Result<()> {
        let mut values = self.0.lock().unwrap();
        values.retain(|(s, _)| s != slot);
        values.extend(value.map(|v| (slot.clone(), v.clone())));
        Ok(())
    }
    fn startup(&self) -> std::io::Result<Vec<String>> {
        Ok(Vec::new())
    }
}

#[test]
fn monster_mode_prepares_windows_and_games_and_undoes_both() {
    let Home { dir, engine, .. } = home();
    let windows = Accepts::default();
    let engine = engine.with_system(Box::new(windows.clone()));
    let file = dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let before = fs::read(&file).unwrap();

    let problems = engine
        .turn_on(&["transparencia".into()], &[GameId::FiveM])
        .unwrap();
    assert_eq!(problems, Vec::<String>::new());
    assert!(engine.monster().unwrap().on);
    assert!(engine.view().games[0].level.is_some());
    assert_ne!(fs::read(&file).unwrap(), before);

    assert_eq!(engine.turn_off().unwrap(), Vec::<String>::new());
    assert!(!engine.monster().unwrap().on);
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(windows.0.lock().unwrap().is_empty());
}

/// Quem já escolheu um nível no jogo continua com ele.
#[test]
fn monster_mode_keeps_the_level_already_chosen() {
    let Home { dir, engine, .. } = home();
    let engine = engine.with_system(Box::new(Accepts::default()));
    let light = |level: &str| {
        let record = dir.path().join("dados/modo-leve-fivem.json");
        let text = fs::read_to_string(&record).unwrap();
        fs::write(record, text.replace(r#""level":"lighter""#, level)).unwrap();
    };
    engine.turn_on(&[], &[GameId::FiveM]).unwrap();
    // Escolhido na página que os jogos tinham até a 0.6.0.
    light(r#""level":"lightest""#);
    engine.turn_on(&[], &[GameId::FiveM]).unwrap();
    assert_eq!(engine.view().games[0].level, Some(Level::Lightest));
}

#[test]
fn an_open_game_does_not_stop_the_rest_of_monster_mode() {
    let Home {
        dir: _dir, engine, ..
    } = home();
    let windows = Accepts::default();
    let engine = engine
        .with_system(Box::new(windows.clone()))
        .with_processes(|_| {
            Ok(vec![Process {
                id: 1,
                parent: 0,
                name: "FiveM.exe".into(),
            }])
        });
    let problems = engine
        .turn_on(&["transparencia".into()], &[GameId::FiveM])
        .unwrap();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("Feche o FiveM"), "{problems:?}");
    assert_eq!(windows.0.lock().unwrap().len(), 1);
}

/// O vigia deixa o modo leve pronto antes de o jogo abrir, e coloca de volta quando o jogo troca.
#[test]
fn light_mode_gets_in_by_itself() {
    let home = home();
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let unreal = home.dir.path().join("Local/Pal/Saved/Config/Windows");
    fs::create_dir_all(&unreal).unwrap();
    let unreal = unreal.join("GameUserSettings.ini");
    fs::write(&unreal, "[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n").unwrap();
    assert!(!home.engine.keep_light(), "desligado não faz nada");

    let engine = &home.engine;
    engine
        .turn_on(
            &["vigia".into(), "leve-sozinho".into()],
            &[GameId::FiveM, GameId::Unreal("Pal".into())],
        )
        .unwrap();
    let light = fs::read(&file).unwrap();
    assert_ne!(light, GTA);
    assert!(!engine.keep_light(), "já está tudo no lugar");

    // O jogo regravou os ajustes ao fechar. Enquanto está aberto, ninguém mexe.
    fs::write(&file, GTA).unwrap();
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    assert!(!engine.keep_light());
    assert_eq!(fs::read(&file).unwrap(), GTA);
    home.open.lock().unwrap().clear();
    assert!(engine.keep_light());
    assert_eq!(fs::read(&file).unwrap(), light);
    assert_eq!(engine.guard().view().lightened, ["FiveM"]);

    // Um jogo novo, aberto pela primeira vez depois.
    let new = home.dir.path().join("Local/Novo/Saved/Config/Windows");
    fs::create_dir_all(&new).unwrap();
    fs::write(
        new.join("GameUserSettings.ini"),
        "[ScalabilityGroups]\nsg.ShadowQuality=3\n",
    )
    .unwrap();
    assert!(engine.keep_light());
    assert_eq!(
        game(&home, &GameId::Unreal("Novo".into())).level,
        Some(Level::Lightest)
    );

    assert_eq!(engine.turn_off().unwrap(), Vec::<String>::new());
    assert_eq!(fs::read(&file).unwrap(), GTA);
    assert_eq!(
        fs::read_to_string(&unreal).unwrap(),
        "[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n"
    );
    assert!(!engine.keep_light());
    assert_eq!(fs::read(&file).unwrap(), GTA);
}

/// Quem não quer o modo leve em um jogo não o vê entrar sozinho.
#[test]
fn a_game_the_person_left_out_stays_out() {
    let home = home();
    let engine = &home.engine;
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let both = ["vigia".into(), "leve-sozinho".into()];
    engine.turn_on(&both, &[]).unwrap();
    assert!(!engine.keep_light());
    assert_eq!(fs::read(&file).unwrap(), GTA);
    engine.turn_on(&both, &[GameId::FiveM]).unwrap();
    fs::write(&file, GTA).unwrap();
    assert!(engine.keep_light(), "marcou, então ele cuida");
}

#[test]
fn monster_mode_shows_the_guard_first() {
    let home = home();
    let ids = |engine: &Engine| {
        let view = engine.monster().unwrap();
        let first = &view.tunings[..2];
        (
            view.on,
            first
                .iter()
                .map(|t| (t.id.clone(), t.done))
                .collect::<Vec<_>>(),
        )
    };
    let state = |done| {
        [
            ("vigia".to_owned(), done),
            ("leve-sozinho".to_owned(), done),
        ]
        .to_vec()
    };
    assert_eq!(ids(&home.engine), (false, state(false)));
    home.engine.turn_on(&["leve-sozinho".into()], &[]).unwrap();
    assert_eq!(
        ids(&home.engine),
        (true, state(true)),
        "o automático precisa do vigia"
    );
}

/// Se um arquivo do Smoth RunVoice não puder ser gravado, o resto volta ao normal do mesmo jeito.
#[test]
fn turning_off_goes_on_when_one_thing_fails() {
    let Home { dir, engine, .. } = home();
    let windows = Accepts::default();
    let engine = engine.with_system(Box::new(windows.clone()));
    let file = dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    engine
        .turn_on(&["vigia".into(), "transparencia".into()], &[GameId::FiveM])
        .unwrap();
    let choices = dir.path().join("dados/vigia.json");
    fs::remove_file(&choices).unwrap();
    fs::create_dir_all(choices.join("ocupada")).unwrap();

    let problems = engine.turn_off().unwrap();
    assert!(!problems.is_empty(), "a pessoa fica sabendo");
    assert!(!engine.guard().is_on());
    assert_eq!(fs::read(&file).unwrap(), GTA);
    assert!(windows.0.lock().unwrap().is_empty());

    let problems = engine.turn_on(&["vigia".into()], &[GameId::FiveM]).unwrap();
    assert!(!problems.is_empty());
    assert_ne!(fs::read(&file).unwrap(), GTA, "o modo leve entrou");
}

/// Só um jogo aberto, em tela cheia.
struct OneGame;

const GAME: &str = r"D:\SteamLibrary\steamapps\common\Jogo\jogo.exe";

impl Desk for OneGame {
    fn now_ms(&self) -> u64 {
        1000
    }
    fn front(&self) -> Option<Front> {
        Some(Front {
            id: 9,
            full_screen: true,
        })
    }
    fn programs(&self) -> io::Result<Vec<Program>> {
        Ok(vec![Program {
            id: 9,
            parent: 0,
            name: "jogo.exe".into(),
            path: GAME.into(),
            started: 1,
            ram_mb: 900,
            windowed: true,
        }])
    }
    fn read(&self, _: u32, _: u64) -> io::Result<Before> {
        Ok(Before::default())
    }
    fn press(&self, _: &Held) -> io::Result<()> {
        Ok(())
    }
    fn free(&self, _: &Held) -> io::Result<()> {
        Ok(())
    }
    fn cores(&self) -> Cores {
        Cores::default()
    }
}

fn laptop(gpus: &[(&str, u64)]) -> (tempfile::TempDir, Engine, Accepts) {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let folders = Folders {
        documents: at("Documentos"),
        roaming: at("Roaming"),
        local: at("Local"),
    };
    let pc = Pc {
        ram_mb: 16_000,
        cpu: "AMD Ryzen 5 5600H".into(),
        threads: 12,
        gpus: gpus
            .iter()
            .map(|(name, vram_mb)| Gpu {
                name: (*name).into(),
                vram_mb: *vram_mb,
            })
            .collect(),
    };
    let windows = Accepts::default();
    let engine = Engine::new(folders, at("dados"), Ok(pc))
        .with_system(Box::new(windows.clone()))
        .with_desk(Box::new(OneGame));
    (dir, engine, windows)
}

/// A Supernova 5000 em um notebook: qualquer jogo que abre passa a usar a placa forte.
#[test]
fn games_open_on_the_strong_gpu_of_a_laptop() {
    let (_dir, engine, windows) = laptop(&[
        ("AMD Radeon(TM) Graphics", 512),
        ("NVIDIA GeForce GTX 1650", 3_900),
    ]);
    assert!(engine.view().pc.unwrap().two_gpus);
    engine.turn_on(&["placa-forte".into()], &[]).unwrap();
    let is_done = || {
        let view = engine.monster().unwrap();
        view.tunings.iter().any(|t| t.id == "placa-forte" && t.done)
    };
    assert!(is_done());
    assert_eq!(engine.watch().opened.as_deref(), Some(GAME));
    let changed = windows.0.lock().unwrap().clone();
    assert_eq!(changed.len(), 1);
    assert!(format!("{changed:?}").contains("GpuPreference=2;"));

    assert!(engine.turn_off().unwrap().is_empty());
    assert!(!is_done());
    assert!(windows.0.lock().unwrap().is_empty());
}

#[test]
fn one_gpu_leaves_nothing_to_choose() {
    let (_dir, engine, windows) = laptop(&[("Radeon RX 580 Series", 8_100)]);
    let view = engine.monster().unwrap();
    assert!(!view.tunings.iter().any(|t| t.id == "placa-forte"));
    engine.turn_on(&["vigia".into()], &[]).unwrap();
    assert!(engine.watch().opened.is_some());
    assert!(windows.0.lock().unwrap().is_empty());
}

const HOGWARTS: &str = "[/Script/Phoenix.PhoenixGameSettings]\r\nUpscaleMode=AMD_FSR2_Quality\r\nFrameRateLimit=0.000000\r\nbUseVSync=True\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n";

impl Home {
    fn close_games(&self) {
        self.open.lock().unwrap().clear();
    }
}

/// Até a 0.5.0, o modo leve desligava a sincronização com a tela, e a placa ficava no máximo o tempo
/// todo. Atualizar devolve isso, com o vigia ligado ou não, e o resto do modo leve fica.
#[test]
fn an_update_gives_the_vertical_sync_back() {
    let home = home();
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let record = home.dir.path().join("dados/modo-leve-fivem.json");
    let original = fs::read_to_string(&file).unwrap();
    let (on, off) = (r#"<VSync value="1" />"#, r#"<VSync value="0" />"#);
    assert!(original.contains(on));
    let by_older_version = |only_sync: bool| {
        let mut saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        let light = fs::read_to_string(&file).unwrap();
        let text = if only_sync { &original } else { &light }.replace(on, off);
        let current = &mut saved["files"][0]["current"];
        let items = current["items"].as_array_mut().unwrap();
        if only_sync {
            items.clear();
        }
        items.push(serde_json::json!({"section": "video", "key": "VSync", "old": "1", "new": "0"}));
        current["content"] = serde_json::json!(text.as_bytes());
        fs::write(&record, saved.to_string()).unwrap();
        fs::write(&file, text).unwrap();
        light
    };
    let id = GameId::FiveM;

    turn_on(&home, id.clone());
    let light = by_older_version(false);
    home.open.lock().unwrap().push("FiveM_GTAProcess.exe");
    assert!(!home.engine.keep_light(), "com o jogo aberto, não mexe");
    home.close_games();
    assert!(home.engine.keep_light());
    assert_eq!(fs::read_to_string(&file).unwrap(), light);
    assert_eq!(game(&home, &id).level, Some(Level::Lighter));
    assert!(!home.engine.keep_light(), "uma vez basta");
    home.engine.turn_off().unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

/// O ArcaneMP roda dentro do iniciador dele, e é ele que lê e regrava os ajustes.
#[test]
fn arcanemp_gets_light_mode_by_itself_once_closed() {
    let home = home();
    let folder = home
        .dir
        .path()
        .join("Local/Hogwarts Legacy/ArcaneMP/Saved/Config/WindowsNoEditor");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("GameUserSettings.ini");
    fs::write(&file, HOGWARTS).unwrap();
    let ids = ["vigia".to_owned(), "leve-sozinho".to_owned()];
    home.open.lock().unwrap().push("ArcaneMPLauncher.exe");
    let problems = home.engine.turn_on(&ids, &[GameId::ArcaneMp]).unwrap();
    assert!(problems[0].contains("Feche o ArcaneMP"), "{problems:?}");
    home.engine.keep_light();
    assert_eq!(fs::read_to_string(&file).unwrap(), HOGWARTS);

    home.close_games();
    assert!(home.engine.keep_light());
    assert!(game(&home, &GameId::ArcaneMp).level.is_some());
    assert_ne!(fs::read_to_string(&file).unwrap(), HOGWARTS);
}
