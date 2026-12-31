use rodaleve_core::{
    aim::{Status, Step, Tune},
    cores::Cores,
    desk::{Before, Desk, Front, Held, Program},
    engine::{Engine, EngineError},
    fps::{Fps, Limit},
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
    assert_eq!(target.tune, None);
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

const HOGWARTS: &str = "[/Script/Phoenix.PhoenixGameSettings]\r\nUpscaleMode=AMD_FSR2_Quality\r\nFrameRateLimit=0.000000\r\nbUseVSync=True\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n";

impl Home {
    fn hogwarts(&self) -> std::path::PathBuf {
        let folder = self
            .dir
            .path()
            .join("Local/Hogwarts Legacy/Saved/Config/WindowsNoEditor");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("GameUserSettings.ini");
        fs::write(&path, HOGWARTS).unwrap();
        path
    }
    /// Abre o jogo, mede e deixa aberto.
    fn measure(&self, id: &GameId, program: &'static str, average: f64, limit: Limit) {
        self.open.lock().unwrap().push(program);
        let target = self.engine.to_measure(id).unwrap();
        let fps = Fps {
            average,
            worst: average * 0.8,
            limit: Some(limit),
        };
        self.engine.record(&target, fps).unwrap();
    }
    fn close_games(&self) {
        self.open.lock().unwrap().clear();
    }
}

/// O ciclo inteiro: mede, a Supernova escolhe, o ajuste entra quando o jogo fecha, até a meta.
#[test]
fn supernova_walks_to_the_goal() {
    let home = home();
    let file = home.hogwarts();
    let (id, exe) = (GameId::Hogwarts, "HogwartsLegacy.exe");
    let now = || game(&home, &id);
    home.engine.install(&id, Level::Lighter).unwrap();
    assert_eq!(now().aim.goal, 60, "a meta de costume");
    assert!(!home.engine.is_waiting());

    home.measure(&id, exe, 45.0, Limit::Gpu);
    let next = Step::Next(Level::Lightest.into());
    assert_eq!(
        (now().aim.step, now().aim.status),
        (Some(next), Status::Waiting)
    );
    assert!(home.engine.is_waiting());
    let before = fs::read(&file).unwrap();
    assert!(!home.engine.settle(), "com o jogo aberto, não mexe");
    assert_eq!(fs::read(&file).unwrap(), before);

    home.close_games();
    assert!(home.engine.settle());
    assert_eq!(now().level, Some(Level::Lightest));
    assert_eq!(now().aim.status, Status::Applied);
    assert!(!home.engine.is_waiting());
    assert!(!home.engine.settle());

    // Agora sobra: trava na meta, no próprio limite do jogo.
    home.measure(&id, exe, 80.0, Limit::Gpu);
    home.close_games();
    assert!(home.engine.settle());
    assert_eq!(now().cap, Some(60));
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("FrameRateLimit=60.000000")
    );
    home.measure(&id, exe, 60.0, Limit::Cap);
    assert_eq!(
        (now().aim.step, now().aim.status),
        (Some(Step::Reached), Status::Idle)
    );

    // O jogo trocou os ajustes: o que volta é o conjunto todo, com o limite.
    home.close_games();
    home.engine
        .turn_on(&["vigia".into(), "leve-sozinho".into()], &[])
        .unwrap();
    fs::write(&file, HOGWARTS).unwrap();
    assert!(home.engine.keep_light());
    assert_eq!((now().level, now().cap), (Some(Level::Lightest), Some(60)));

    home.engine.undo(&id).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), HOGWARTS);
    assert_eq!((now().aim.step, now().aim.goal), (None, 60));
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

    home.engine.install(&id, Level::Lighter).unwrap();
    let light = by_older_version(false);
    home.open.lock().unwrap().push("FiveM_GTAProcess.exe");
    assert!(!home.engine.keep_light(), "com o jogo aberto, não mexe");
    home.close_games();
    assert!(home.engine.keep_light());
    assert_eq!(fs::read_to_string(&file).unwrap(), light);
    assert_eq!(game(&home, &id).level, Some(Level::Lighter));
    assert!(!home.engine.keep_light(), "uma vez basta");
    home.engine.undo(&id).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
}

/// A medição de antes do modo leve só indica por onde começar.
#[test]
fn measuring_without_light_mode_changes_nothing() {
    let home = home();
    let id = GameId::FiveM;
    home.measure(&id, "FiveM_GTAProcess.exe", 30.0, Limit::Cpu);
    home.close_games();
    assert!(!home.engine.settle());
    let now = game(&home, &id);
    assert_eq!(now.level, None);
    assert_eq!(
        (now.aim.step, now.aim.status),
        (Some(Step::Next(Level::Lightest.into())), Status::Idle)
    );
    // Ligar o Modo Monstro usa o que foi medido, e não a estimativa.
    home.engine.turn_on(&[], std::slice::from_ref(&id)).unwrap();
    assert_eq!(game(&home, &id).level, Some(Level::Lightest));
}

#[test]
fn a_new_goal_is_judged_by_the_last_measure() {
    let home = home();
    home.hogwarts();
    let (id, exe) = (GameId::Hogwarts, "HogwartsLegacy.exe");
    home.engine.install(&id, Level::Light).unwrap();
    home.measure(&id, exe, 62.0, Limit::Gpu);
    assert_eq!(game(&home, &id).aim.step, Some(Step::Reached));
    home.engine.set_goal(&id, 90).unwrap();
    let aim = game(&home, &id).aim;
    assert_eq!(aim.goal, 90);
    assert_eq!(aim.step, Some(Step::Next(Level::Lighter.into())));
    assert_eq!(aim.status, Status::Waiting);
    for odd in [0, 5, 100_000] {
        assert!(home.engine.set_goal(&id, odd).is_err());
    }
}

/// A pessoa pode recusar, e o que ela escolhe na lista vale mais que a sugestão.
#[test]
fn the_person_has_the_last_word() {
    let home = home();
    home.hogwarts();
    let (id, exe) = (GameId::Hogwarts, "HogwartsLegacy.exe");
    home.engine.install(&id, Level::Light).unwrap();
    home.measure(&id, exe, 50.0, Limit::Gpu);
    home.engine.skip(&id).unwrap();
    home.close_games();
    assert!(!home.engine.settle());
    assert_eq!(game(&home, &id).level, Some(Level::Light));

    home.measure(&id, exe, 50.0, Limit::Gpu);
    home.close_games();
    home.engine.install(&id, Level::Lightest).unwrap();
    assert!(!home.engine.settle());
    assert_eq!(game(&home, &id).level, Some(Level::Lightest));
}

/// A escolha continua valendo se o RodaLeve fechar antes do jogo.
#[test]
fn what_was_waiting_survives_a_restart() {
    let home = home();
    home.hogwarts();
    let (id, exe) = (GameId::Hogwarts, "HogwartsLegacy.exe");
    home.engine.install(&id, Level::Light).unwrap();
    home.engine.set_goal(&id, 75).unwrap();
    home.measure(&id, exe, 60.0, Limit::Gpu);
    let dir = home.dir.path();
    let folders = Folders {
        documents: dir.join("Documentos"),
        roaming: dir.join("Roaming"),
        local: dir.join("Local"),
    };
    let again = Engine::new(folders, dir.join("dados"), Err(io::Error::other("falhou")))
        .with_processes(|_| Ok(Vec::new()));
    assert!(again.is_waiting());
    assert!(again.settle());
    let view = again.view().unwrap();
    let now = view.games.iter().find(|game| game.id == id).unwrap();
    assert_eq!((now.level, now.aim.goal), (Some(Level::Lighter), 75));
}

/// Um nível que não muda nada neste jogo é pulado, para não pedir medição à toa.
#[test]
fn levels_that_change_nothing_are_skipped() {
    let home = home();
    let folder = home.dir.path().join("Local/Pal/Saved/Config/Windows");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("GameUserSettings.ini"),
        "[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\nsg.ResolutionQuality=60\r\n",
    )
    .unwrap();
    let id = GameId::Unreal("Pal".into());
    home.engine.install(&id, Level::Lighter).unwrap();
    // A imagem já era menor do que "O mais leve" deixaria, então ele não muda nada.
    home.measure(&id, "Pal-Win64-Shipping.exe", 55.0, Limit::Gpu);
    assert_eq!(
        game(&home, &id).aim.step,
        Some(Step::Next(Tune::from(Level::Supernova)))
    );
}

/// Um jogo aberto não segura o ajuste do outro.
#[test]
fn each_game_waits_only_for_itself() {
    let home = home();
    home.hogwarts();
    let games = [
        (GameId::FiveM, "FiveM_GTAProcess.exe"),
        (GameId::Hogwarts, "HogwartsLegacy.exe"),
    ];
    // Nas duas ordens, porque a lista de jogos não tem uma.
    for (open, closed) in [(0, 1), (1, 0)] {
        for (id, exe) in &games {
            home.engine.install(id, Level::Light).unwrap();
            home.measure(id, exe, 50.0, Limit::Gpu);
            home.close_games();
        }
        home.open.lock().unwrap().push(games[open].1);
        home.engine.settle();
        let level = |at: usize| game(&home, &games[at].0).level;
        assert_eq!(level(closed), Some(Level::Lighter));
        assert_eq!(level(open), Some(Level::Light));
        home.close_games();
    }
}

/// O que foi medido em um nível não diz nada sobre outro.
#[test]
fn a_measure_from_another_level_does_not_count() {
    let home = home();
    home.hogwarts();
    let (id, exe) = (GameId::Hogwarts, "HogwartsLegacy.exe");
    home.engine.install(&id, Level::Light).unwrap();
    home.measure(&id, exe, 40.0, Limit::Gpu);
    home.close_games();
    home.engine.install(&id, Level::Lighter).unwrap();
    home.engine.set_goal(&id, 90).unwrap();
    assert_eq!(game(&home, &id).aim.step, None);
    assert!(!home.engine.is_waiting());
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
    home.engine.turn_on(&ids, &[GameId::ArcaneMp]).unwrap();
    home.engine.undo(&GameId::ArcaneMp).unwrap();
    home.engine
        .guard()
        .remember_light(&GameId::ArcaneMp, true)
        .unwrap();

    home.open.lock().unwrap().push("ArcaneMPLauncher.exe");
    assert!(game(&home, &GameId::ArcaneMp).open);
    home.engine.keep_light();
    assert_eq!(fs::read_to_string(&file).unwrap(), HOGWARTS);
    let target = home.engine.to_measure(&GameId::ArcaneMp).unwrap();
    assert_eq!(target.programs, ["ArcaneMPLauncher.exe"]);

    home.close_games();
    assert!(home.engine.keep_light());
    let arcanemp = game(&home, &GameId::ArcaneMp);
    assert!(arcanemp.level.is_some() && arcanemp.holds);
    assert_ne!(fs::read_to_string(&file).unwrap(), HOGWARTS);
}
