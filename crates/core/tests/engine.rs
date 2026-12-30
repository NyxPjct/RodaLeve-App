use rodaleve_core::{
    cores::Cores,
    desk::{Before, Desk, Front, Held, Program},
    engine::{Engine, EngineError},
    fps::Fps,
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
        .unwrap()
        .games
        .into_iter()
        .find(|game| game.id == *id)
        .unwrap()
}

#[test]
fn shows_the_pc_and_every_game() {
    let home = home();
    let view = home.engine.view().unwrap();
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
    home.engine
        .install(&GameId::FiveM, Level::Lightest)
        .unwrap();
    let fivem = game(&home, &GameId::FiveM);
    assert_eq!((fivem.level, fivem.holds), (Some(Level::Lightest), true));
    assert_eq!(
        fivem.pixels,
        Some(25),
        "metade da largura e metade da altura"
    );
    home.engine.undo(&GameId::FiveM).unwrap();
    let fivem = game(&home, &GameId::FiveM);
    assert_eq!((fivem.level, fivem.pixels), (None, None));
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    assert_eq!(fs::read(file).unwrap(), GTA);
}

#[test]
fn an_open_game_is_not_touched() {
    let home = home();
    home.engine.install(&GameId::FiveM, Level::Light).unwrap();
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let before = fs::read(&file).unwrap();
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    assert!(game(&home, &GameId::FiveM).open);
    for result in [
        home.engine.install(&GameId::FiveM, Level::Lightest),
        home.engine.undo(&GameId::FiveM),
    ] {
        let error = result.unwrap_err();
        assert!(matches!(error, EngineError::Open(GameId::FiveM)));
        assert_eq!(
            error.to_string(),
            "Feche o FiveM antes. Ele regrava as configurações quando fecha."
        );
    }
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn measures_only_the_game_window_and_remembers_the_level() {
    let home = home();
    let error = home.engine.to_measure(&GameId::FiveM).unwrap_err();
    assert!(error.to_string().contains("Abra o FiveM"));
    // Só o iniciador aberto: ainda não há jogo para medir.
    home.open.lock().unwrap().push("FiveM.exe");
    assert!(home.engine.to_measure(&GameId::FiveM).is_err());
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    let target = home.engine.to_measure(&GameId::FiveM).unwrap();
    assert_eq!(target.programs, ["FiveM_b3258_GTAProcess.exe"]);
    assert_eq!(target.level, None);
    home.engine
        .record(
            &target,
            Fps {
                average: 20.0,
                worst: 9.0,
                limit: None,
            },
        )
        .unwrap();

    home.open.lock().unwrap().clear();
    home.engine.install(&GameId::FiveM, Level::Lighter).unwrap();
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    let target = home.engine.to_measure(&GameId::FiveM).unwrap();
    home.engine
        .record(
            &target,
            Fps {
                average: 38.0,
                worst: 21.0,
                limit: None,
            },
        )
        .unwrap();
    let fivem = game(&home, &GameId::FiveM);
    assert_eq!(fivem.gain, Some(90));
    assert_eq!(fivem.measures.level, Some(Level::Lighter));
}

#[test]
fn unreadable_measures_do_not_block_the_rest() {
    let home = home();
    fs::create_dir_all(home.dir.path().join("dados")).unwrap();
    fs::write(home.dir.path().join("dados/medidas.json"), "{").unwrap();
    assert_eq!(game(&home, &GameId::FiveM).gain, None);
    home.engine.install(&GameId::FiveM, Level::Light).unwrap();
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
    let view = engine.view().unwrap();
    assert!(view.pc.is_none() && view.games[0].verdict.is_none());
    engine.install(&GameId::FiveM, Level::Lighter).unwrap();
}

#[test]
fn a_broken_record_only_blocks_its_own_game() {
    let home = home();
    fs::create_dir_all(home.dir.path().join("dados")).unwrap();
    fs::write(home.dir.path().join("dados/modo-leve-fivem.json"), "{").unwrap();
    let view = home.engine.view().unwrap();
    assert_eq!(view.games.len(), 3);
    assert!(
        view.games[0]
            .problem
            .as_ref()
            .unwrap()
            .contains("originais")
    );
    assert_eq!(view.games[1].problem, None);
}

/// Um Windows que aceita tudo e só guarda o plano de energia.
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
    fn is_laptop(&self) -> bool {
        false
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
    assert!(engine.view().unwrap().games[0].holds);
    assert_ne!(fs::read(&file).unwrap(), before);

    assert_eq!(engine.turn_off().unwrap(), Vec::<String>::new());
    assert!(!engine.monster().unwrap().on);
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(windows.0.lock().unwrap().is_empty());
}

/// Quem já escolheu um nível no jogo continua com ele.
#[test]
fn monster_mode_keeps_the_level_already_chosen() {
    let Home {
        dir: _dir, engine, ..
    } = home();
    let engine = engine.with_system(Box::new(Accepts::default()));
    engine.install(&GameId::FiveM, Level::Lightest).unwrap();
    engine.turn_on(&[], &[GameId::FiveM]).unwrap();
    assert_eq!(engine.view().unwrap().games[0].level, Some(Level::Lightest));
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

/// Quem tirou o modo leve de um jogo não o vê voltar sozinho.
#[test]
fn a_game_the_person_undid_stays_undone() {
    let home = home();
    let engine = &home.engine;
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let both = ["vigia".into(), "leve-sozinho".into()];
    engine.turn_on(&both, &[GameId::FiveM]).unwrap();
    engine.undo(&GameId::FiveM).unwrap();
    assert!(!engine.keep_light());
    assert_eq!(fs::read(&file).unwrap(), GTA);
    engine.install(&GameId::FiveM, Level::Light).unwrap();
    fs::write(&file, GTA).unwrap();
    assert!(
        engine.keep_light(),
        "instalou de novo, então volta a cuidar"
    );
    engine.turn_off().unwrap();

    // Desmarcado na tela do Modo Monstro.
    engine.turn_on(&both, &[]).unwrap();
    assert!(!engine.keep_light());
    assert_eq!(fs::read(&file).unwrap(), GTA);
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

/// Se um arquivo do RodaLeve não puder ser gravado, o resto volta ao normal do mesmo jeito.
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
            cpu_ms: 0,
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
    assert!(engine.view().unwrap().pc.unwrap().two_gpus);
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
