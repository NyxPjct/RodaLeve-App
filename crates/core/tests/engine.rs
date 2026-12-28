use rodaleve_core::{
    engine::{Engine, EngineError},
    fps::Fps,
    games::{Folders, GameId, Level},
    hardware::{Gpu, Pc},
    process::{Process, matches},
    verdict::Rating,
};
use std::{fs, sync::Mutex};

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
                name: (*name).into(),
            })
            .collect())
    });
    Home { dir, engine, open }
}

fn game(home: &Home, id: GameId) -> rodaleve_core::engine::GameView {
    home.engine
        .view()
        .unwrap()
        .games
        .into_iter()
        .find(|game| game.id == id)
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
        .map(|game| (game.id, game.found))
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
    home.engine.install(GameId::FiveM, Level::Lightest).unwrap();
    let fivem = game(&home, GameId::FiveM);
    assert_eq!((fivem.level, fivem.holds), (Some(Level::Lightest), true));
    home.engine.undo(GameId::FiveM).unwrap();
    assert_eq!(game(&home, GameId::FiveM).level, None);
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    assert_eq!(fs::read(file).unwrap(), GTA);
}

#[test]
fn an_open_game_is_not_touched() {
    let home = home();
    home.engine.install(GameId::FiveM, Level::Light).unwrap();
    let file = home.dir.path().join("Roaming/CitizenFX/gta5_settings.xml");
    let before = fs::read(&file).unwrap();
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    assert!(game(&home, GameId::FiveM).open);
    for result in [
        home.engine.install(GameId::FiveM, Level::Lightest),
        home.engine.undo(GameId::FiveM),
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
    let error = home.engine.to_measure(GameId::FiveM).unwrap_err();
    assert!(error.to_string().contains("Abra o FiveM"));
    // Só o iniciador aberto: ainda não há jogo para medir.
    home.open.lock().unwrap().push("FiveM.exe");
    assert!(home.engine.to_measure(GameId::FiveM).is_err());
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    let target = home.engine.to_measure(GameId::FiveM).unwrap();
    assert_eq!(target.programs, ["FiveM_b3258_GTAProcess.exe"]);
    assert_eq!(target.level, None);
    home.engine
        .record(
            &target,
            Fps {
                average: 20.0,
                worst: 9.0,
            },
        )
        .unwrap();

    home.open.lock().unwrap().clear();
    home.engine.install(GameId::FiveM, Level::Lighter).unwrap();
    home.open.lock().unwrap().push("FiveM_b3258_GTAProcess.exe");
    let target = home.engine.to_measure(GameId::FiveM).unwrap();
    home.engine
        .record(
            &target,
            Fps {
                average: 38.0,
                worst: 21.0,
            },
        )
        .unwrap();
    let fivem = game(&home, GameId::FiveM);
    assert_eq!(fivem.gain, Some(90));
    assert_eq!(fivem.measures.level, Some(Level::Lighter));
}

#[test]
fn unreadable_measures_do_not_block_the_rest() {
    let home = home();
    fs::create_dir_all(home.dir.path().join("dados")).unwrap();
    fs::write(home.dir.path().join("dados/medidas.json"), "{").unwrap();
    assert_eq!(game(&home, GameId::FiveM).gain, None);
    home.engine.install(GameId::FiveM, Level::Light).unwrap();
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
    engine.install(GameId::FiveM, Level::Lighter).unwrap();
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
