//! O vigia, com um Windows de mentira.

use rodaleve_core::{
    cores::{Cores, Thread, split},
    desk::{Before, Desk, Front, Held, How, Program},
    guard::{Care, Guard, Playing},
};
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct State {
    now: u64,
    front: Option<Front>,
    programs: Vec<Program>,
    /// O que está sendo feito com cada programa agora.
    pressed: BTreeMap<u32, How>,
    refuse: Vec<u32>,
    refuse_free: bool,
    /// O registro no disco na hora de cada mudança.
    record_at_press: Vec<String>,
    record: std::path::PathBuf,
    /// Quantas vezes olhou todos os programas.
    looks: u32,
    /// Quantas vezes pediu a um programa que não deixa.
    denied: u32,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

impl Desk for Fake {
    fn now_ms(&self) -> u64 {
        self.0.lock().unwrap().now
    }
    fn front(&self) -> Option<Front> {
        self.0.lock().unwrap().front
    }
    fn programs(&self) -> io::Result<Vec<Program>> {
        let mut state = self.0.lock().unwrap();
        state.looks += 1;
        Ok(state.programs.clone())
    }
    fn read(&self, id: u32, _: u64) -> io::Result<Before> {
        assert!(!self.0.lock().unwrap().pressed.contains_key(&id));
        Ok(Before::default())
    }
    fn press(&self, held: &Held) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        if state.refuse.contains(&held.id) {
            state.denied += 1;
            return Err(io::Error::other("recusado"));
        }
        let record = std::fs::read_to_string(&state.record).unwrap_or_default();
        state.record_at_press.push(record);
        assert!(
            state.pressed.insert(held.id, held.how).is_none(),
            "duas vezes"
        );
        Ok(())
    }
    fn free(&self, held: &Held) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        if state.refuse_free {
            return Err(io::Error::other("recusado"));
        }
        state.pressed.remove(&held.id);
        Ok(())
    }
    fn cores(&self) -> Cores {
        let thread = |id: u32| Thread {
            id,
            group: 0,
            core: id as u8,
            cache: 0,
            strength: 0,
        };
        split(&(0..4).map(thread).collect::<Vec<_>>())
    }
}

fn program(id: u32, parent: u32, path: &str) -> Program {
    Program {
        id,
        parent,
        name: path.rsplit('\\').next().unwrap().into(),
        path: path.into(),
        started: u64::from(id),
        ram_mb: 50,
        windowed: true,
    }
}

const GAME: u32 = 100;
const FIVEM: &str =
    r"C:\Users\eu\AppData\Local\FiveM\FiveM.app\data\cache\subprocess\FiveM_b3095_GTAProcess.exe";

/// Navegador com janela (30) e duas partes por trás (31 e 32), Discord, torrent (40) e o jogo.
fn world() -> Vec<Program> {
    let hidden = |id, parent, path| Program {
        windowed: false,
        ram_mb: 300,
        ..program(id, parent, path)
    };
    vec![
        program(1, 0, r"C:\Windows\explorer.exe"),
        program(2, 0, r"C:\Windows\System32\svchost.exe"),
        program(20, 1, r"C:\Users\eu\AppData\Local\Discord\Discord.exe"),
        program(
            30,
            1,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ),
        hidden(
            31,
            30,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ),
        hidden(
            32,
            30,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        ),
        Program {
            windowed: false,
            ..program(40, 1, r"C:\Program Files\qBittorrent\qbittorrent.exe")
        },
        program(50, 1, r"C:\Program Files\Editor\editor.exe"),
        program(90, 1, r"C:\Users\eu\AppData\Local\FiveM\FiveM.exe"),
        hidden(
            91,
            90,
            r"C:\Users\eu\AppData\Local\FiveM\FiveM.app\data\FiveM_ChromeBrowser.exe",
        ),
        program(GAME, 90, FIVEM),
    ]
}

struct Home {
    dir: tempfile::TempDir,
    windows: Fake,
    guard: Guard,
}

fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let windows = Fake::default();
    {
        let mut state = windows.0.lock().unwrap();
        state.programs = world();
        state.record = dir.path().join("vigia-segurados.json");
    }
    let guard = Guard::new(Box::new(windows.clone()), dir.path().to_owned());
    guard.set_on(true).unwrap();
    Home {
        dir,
        windows,
        guard,
    }
}

impl Home {
    fn set(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.windows.0.lock().unwrap());
    }
    fn front(&self, id: u32) {
        self.set(|state| {
            state.front = Some(Front {
                id,
                full_screen: false,
            })
        });
    }
    fn ticks(&self, count: u64) {
        for _ in 0..count {
            self.set(|state| state.now += 1000);
            self.guard.tick();
        }
    }
    fn pressed(&self) -> Vec<(u32, How)> {
        self.windows
            .0
            .lock()
            .unwrap()
            .pressed
            .clone()
            .into_iter()
            .collect()
    }
    fn playing(&self) -> Option<Playing> {
        self.guard.view().playing
    }
}

/// O jogo e o que faz parte dele não entram: o vigia nem encosta neles.
const HOLDING: [(u32, How); 4] = [
    (30, How::Slow),
    (31, How::Slow),
    (32, How::Slow),
    (40, How::Slow),
];

#[test]
fn a_game_in_front_gets_everything_and_the_rest_is_held() {
    let home = home();
    home.front(30);
    home.ticks(5);
    assert!(home.pressed().is_empty(), "sem jogo, nada muda");

    home.front(GAME);
    home.ticks(1);
    // Discord, Windows, programa desconhecido e as partes do próprio FiveM ficam em paz.
    assert_eq!(home.pressed(), HOLDING);
    let playing = home.playing().unwrap();
    assert_eq!(playing.name, "FiveM");
    assert!(!playing.away);
}

#[test]
fn everything_comes_back_when_the_person_leaves_the_game_for_a_moment() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    home.front(30);
    home.ticks(1);
    assert!(home.pressed().is_empty(), "o navegador volta na hora");
    assert!(home.playing().unwrap().away);
    home.front(GAME);
    home.ticks(1);
    assert_eq!(home.pressed(), HOLDING);
}

#[test]
fn everything_comes_back_when_the_game_closes() {
    let home = home();
    home.front(GAME);
    home.ticks(120);
    home.set(|state| {
        state.programs.retain(|p| p.id != GAME);
        state.front = Some(Front {
            id: 1,
            full_screen: false,
        });
        state.now += 1000;
    });
    assert!(home.guard.tick().closed);
    assert!(home.pressed().is_empty());
    assert!(!home.dir.path().join("vigia-segurados.json").exists());
    let view = home.guard.view();
    assert!(view.playing.is_none());
    let last = view.last.unwrap();
    assert_eq!((last.name.as_str(), last.minutes), ("FiveM", 2));
    assert_eq!(last.held, ["chrome", "qbittorrent"]);
    assert!(!home.guard.tick().closed, "avisa uma vez só");
}

/// O registro vem antes da mudança: se o Smoth RunVoice cair, ele sabe o que soltar ao voltar.
#[test]
fn a_crash_does_not_leave_anything_held() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    let state = &home.windows.0;
    assert!(
        state
            .lock()
            .unwrap()
            .record_at_press
            .iter()
            .all(|r| r.contains("\"Slow\""))
    );

    let again = Guard::new(Box::new(home.windows.clone()), home.dir.path().to_owned());
    assert!(home.pressed().is_empty());
    assert!(again.view().on, "a escolha de vigiar continua");
}

#[test]
fn what_could_not_be_released_is_tried_again() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    home.set(|state| state.refuse_free = true);
    home.front(1);
    home.ticks(1);
    assert_eq!(home.pressed().len(), 4);
    home.set(|state| state.refuse_free = false);
    home.ticks(1);
    assert!(home.pressed().is_empty());
}

#[test]
fn one_refusal_does_not_stop_the_others() {
    let home = home();
    home.set(|state| state.refuse = vec![31]);
    home.front(GAME);
    home.ticks(1);
    assert_eq!(
        home.pressed(),
        [(30, How::Slow), (32, How::Slow), (40, How::Slow)]
    );
    home.guard.release();
    assert!(home.pressed().is_empty());
}

#[test]
fn programs_that_open_during_the_game_are_held_too() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    home.set(|state| {
        state.programs.push(Program {
            windowed: false,
            ..program(
                133,
                30,
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            )
        });
    });
    home.ticks(6);
    assert!(home.pressed().contains(&(133, How::Slow)));
}

/// Pode ser o programa de um controle, fone ou teclado. Segurado, o aparelho desconecta.
#[test]
fn an_unknown_program_is_never_touched_however_much_it_uses() {
    let home = home();
    home.set(|state| {
        for p in state.programs.iter_mut().filter(|p| p.id == 50) {
            p.ram_mb = 900;
        }
    });
    home.front(GAME);
    home.ticks(1);
    home.ticks(12);
    assert_eq!(home.pressed(), HOLDING);
    let programs = home.guard.view().programs;
    let editor = programs.iter().find(|p| p.name == "editor").unwrap();
    assert_eq!((editor.care, editor.chosen), (Care::Leave, false));
}

/// Até a 0.5.0 dava para parar um programa de vez. Quem escolheu isso continua com ele segurado, e as
/// outras escolhas não se perdem.
#[test]
fn an_old_choice_to_stop_a_program_only_holds_it() {
    let home = home();
    std::fs::write(
        home.dir.path().join("vigia.json"),
        r#"{"on":true,"auto_light":true,"programs":{"discord.exe":"stop","qbittorrent.exe":"leave"}}"#,
    )
    .unwrap();
    let guard = Guard::new(Box::new(home.windows.clone()), home.dir.path().to_owned());
    home.front(GAME);
    home.set(|state| state.now += 1000);
    guard.tick();
    let pressed = home.pressed();
    assert!(pressed.contains(&(20, How::Slow)), "{pressed:?}");
    assert!(!pressed.iter().any(|(id, _)| *id == 40), "{pressed:?}");
}

#[test]
fn the_person_decides_what_happens_to_each_program() {
    let home = home();
    home.guard.choose("chrome.exe", Some(Care::Leave)).unwrap();
    home.guard.choose("discord.exe", Some(Care::Slow)).unwrap();
    home.guard.choose("svchost.exe", Some(Care::Slow)).unwrap();
    home.front(GAME);
    home.ticks(1);
    // O Windows nunca é tocado, nem a pedido.
    assert_eq!(home.pressed(), [(20, How::Slow), (40, How::Slow)]);
    let view = home.guard.view();
    let care = |name: &str| {
        view.programs
            .iter()
            .find(|p| p.name == name)
            .map(|p| p.care)
    };
    assert_eq!(care("chrome"), Some(Care::Leave));
    assert_eq!(care("svchost"), None);
    assert_eq!(care("FiveM_ChromeBrowser"), None);
}

/// Entrar no servidor por um link do navegador faz dele o pai do jogo.
#[test]
fn a_browser_that_opened_the_game_is_still_held() {
    let home = home();
    home.set(|state| {
        for p in state.programs.iter_mut().filter(|p| p.id == 90) {
            p.parent = 30;
        }
    });
    home.front(GAME);
    home.ticks(1);
    assert_eq!(home.pressed(), HOLDING);
}

/// Segurado, um programa pode ficar segundos sem rodar com o processador cheio. O jogo pergunta coisas à
/// loja, e o Windows pergunta à nuvem quando o jogo abre algo em Documentos: as duas ficam em paz.
#[test]
fn what_the_game_may_be_waiting_for_is_left_alone() {
    let home = home();
    home.set(|state| {
        state.programs = vec![
            program(
                70,
                1,
                r"C:\Program Files (x86)\Epic Games\Launcher\EpicGamesLauncher.exe",
            ),
            program(
                71,
                70,
                r"C:\Program Files (x86)\Epic Games\Launcher\EpicWebHelper.exe",
            ),
            program(
                72,
                1,
                r"C:\Program Files\Electronic Arts\EA Desktop\EADesktop.exe",
            ),
            program(
                73,
                1,
                r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\upc.exe",
            ),
            program(74, 1, r"C:\Program Files (x86)\Battle.net\Battle.net.exe"),
            program(75, 1, r"C:\Riot Games\Riot Client\RiotClientServices.exe"),
            program(76, 1, r"C:\Program Files\Microsoft OneDrive\OneDrive.exe"),
            program(
                77,
                1,
                r"C:\Program Files\Google\Drive File Stream\GoogleDriveFS.exe",
            ),
            program(GAME, 70, r"C:\Program Files\Epic Games\Jogo\Jogo.exe"),
        ];
    });
    home.front(GAME);
    home.ticks(1);
    assert_eq!(home.playing().unwrap().name, "Jogo");
    assert!(home.pressed().is_empty(), "{:?}", home.pressed());
}

#[test]
fn any_game_from_a_store_or_in_full_screen_is_recognized() {
    let home = home();
    let playing = |path: &str, full_screen: bool| {
        home.set(|state| {
            state.programs.retain(|p| p.id < GAME);
            state.programs.push(program(200, 1, path));
            state.front = Some(Front {
                id: 200,
                full_screen,
            });
        });
        home.ticks(4);
        let name = home.playing().map(|p| p.name);
        home.set(|state| state.programs.retain(|p| p.id < GAME));
        home.front(1);
        home.ticks(1);
        name
    };
    let is = |name: &str| Some(name.to_owned());
    assert_eq!(
        playing(
            r"D:\SteamLibrary\steamapps\common\Elden Ring\Game\eldenring.exe",
            false
        ),
        is("eldenring")
    );
    assert_eq!(
        playing(
            r"C:\Program Files\Epic Games\Fortnite\Binaries\FortniteClient-Win64-Shipping.exe",
            false
        ),
        is("FortniteClient")
    );
    assert_eq!(playing(r"C:\Jogos\Desconhecido\jogo.exe", true), is("jogo"));
    assert_eq!(playing(r"C:\Jogos\Desconhecido\jogo.exe", false), None);
    // Tela cheia não basta.
    assert_eq!(
        playing(r"C:\Program Files\VideoLAN\VLC\vlc.exe", true),
        None
    );
    assert_eq!(
        playing(
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            true
        ),
        None
    );
    assert_eq!(
        playing(
            r"C:\Program Files\Epic Games\Launcher\EpicGamesLauncher.exe",
            true
        ),
        None
    );
    assert_eq!(
        playing(
            r"D:\SteamLibrary\steamapps\common\wallpaper_engine\wallpaper64.exe",
            true
        ),
        None
    );
    assert_eq!(playing(r"C:\Windows\System32\LogonUI.exe", true), None);

    home.guard.mark_game("jogo.exe", Some(false)).unwrap();
    assert_eq!(playing(r"C:\Jogos\Desconhecido\jogo.exe", true), None);
    home.guard.mark_game("editor.exe", Some(true)).unwrap();
    assert_eq!(
        playing(r"C:\Program Files\Editor\editor.exe", false),
        is("editor")
    );
}

#[test]
fn turned_off_it_touches_nothing_and_lets_go() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    home.guard.set_on(false).unwrap();
    assert!(home.pressed().is_empty());
    home.ticks(3);
    assert!(home.pressed().is_empty());
    assert!(home.playing().is_none());
}

/// Sem conseguir guardar o registro, nada pode mudar.
#[test]
fn nothing_is_held_when_the_record_cannot_be_saved() {
    let home = home();
    std::fs::create_dir(home.dir.path().join("vigia-segurados.json")).unwrap();
    home.front(GAME);
    home.ticks(3);
    assert!(home.pressed().is_empty());
}

/// Olhar todos os programas custa processador, e o vigia existe para sobrar processador.
#[test]
fn it_hardly_works_when_nothing_changes() {
    let home = home();
    let looks = |seconds| {
        let before = home.windows.0.lock().unwrap().looks;
        home.ticks(seconds);
        home.windows.0.lock().unwrap().looks - before
    };
    home.front(30);
    home.ticks(1);
    assert!(looks(50) <= 2, "sem jogo");
    home.front(GAME);
    home.ticks(1);
    assert!(looks(50) <= 11, "com o jogo na frente");
    home.front(30);
    home.ticks(1);
    assert!(looks(50) <= 10, "com o jogo aberto atrás");
}

#[test]
fn the_multiplayer_launcher_is_not_slowed_down() {
    let home = home();
    home.set(|state| {
        state.programs.retain(|p| p.id < 30);
        for (id, name) in [(60, "HogwartsMPLauncher.exe"), (61, "cef_subprocess.exe")] {
            state.programs.push(Program {
                ram_mb: 900,
                ..program(id, 1, &format!(r"D:\ArcaneMP\{name}"))
            });
        }
        state
            .programs
            .push(program(GAME, 20, r"D:\Jogos\HogwartsLegacy.exe"));
    });
    home.front(GAME);
    home.ticks(1);
    assert_eq!(home.playing().unwrap().name, "Hogwarts Legacy");
    assert!(home.pressed().is_empty());
}

/// Alguns programas recusam. Insistir não muda a resposta.
#[test]
fn a_no_is_accepted_the_first_time() {
    let home = home();
    home.set(|state| state.refuse = vec![31]);
    home.front(GAME);
    home.ticks(60);
    assert_eq!(home.windows.0.lock().unwrap().denied, 1);
}

/// Disco cheio ou arquivo trancado: o que está segurado é solto mesmo assim.
#[test]
fn turning_off_releases_even_when_the_choice_cannot_be_saved() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    block(&home.dir.path().join("vigia.json"));
    assert!(home.guard.set_on(false).is_err());
    assert!(home.pressed().is_empty());
}

/// Põe uma pasta no lugar do arquivo, para nada mais conseguir gravar ali.
fn block(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    std::fs::create_dir_all(path.join("ocupada")).unwrap();
}

/// O Smoth RunVoice solta tudo ao sair. Uma volta do vigia no mesmo instante não pode segurar de novo.
#[test]
fn nothing_is_held_again_while_closing() {
    let home = home();
    home.front(GAME);
    home.ticks(1);
    home.guard.close();
    home.ticks(3);
    assert!(home.pressed().is_empty());
    assert!(!home.dir.path().join("vigia-segurados.json").exists());
}

#[test]
fn says_where_the_game_that_just_opened_is() {
    let home = home();
    home.set(|state| {
        state.front = Some(Front {
            id: GAME,
            full_screen: true,
        });
        state.now += 1000;
    });
    assert_eq!(home.guard.tick().opened.as_deref(), Some(FIVEM));
    home.set(|state| state.now += 6000);
    assert_eq!(home.guard.tick().opened, None, "uma vez só");
}

#[test]
fn shows_how_the_processor_is_divided() {
    let cores = home().guard.view().cores;
    assert_eq!((cores.total, cores.shared), (4, 1));
}

/// Quem atualiza com um jogo aberto tem um registro da versão anterior, com programas parados e o jogo
/// na frente dos outros.
#[test]
fn releases_what_an_older_version_was_holding() {
    let home = home();
    home.set(|state| {
        state.pressed.insert(31, How::Freeze);
        state.pressed.insert(GAME, How::Boost);
    });
    std::fs::write(
        home.dir.path().join("vigia-segurados.json"),
        r#"[{"id":31,"started":31,"name":"chrome.exe","how":"Freeze",
             "before":{"priority":32,"memory":5,"disk":2,"gpu":2}},
            {"id":100,"started":100,"name":"FiveM_b3095_GTAProcess.exe","how":"Boost",
             "before":{"priority":32,"eco":[0,0]}}]"#,
    )
    .unwrap();
    Guard::new(Box::new(home.windows.clone()), home.dir.path().to_owned());
    assert!(home.pressed().is_empty());
}

const ARCANEMP: &str = r"C:\Users\eu\AppData\Local\ForgeLauncher\hogwartsmp\1.20.1";

/// O ArcaneMP carrega o Hogwarts Legacy dentro do próprio iniciador, então é ele que é o jogo.
fn with_arcanemp(home: &Home) {
    home.set(|state| {
        state.programs.retain(|p| p.id < 50);
        state.programs.extend([
            program(
                70,
                1,
                r"C:\Users\eu\AppData\Local\ForgeLauncher\ForgeLauncher.exe",
            ),
            program(GAME, 70, &format!(r"{ARCANEMP}\ArcaneMPLauncher.exe")),
            program(101, GAME, &format!(r"{ARCANEMP}\cef_subprocess.exe")),
        ]);
    });
}

#[test]
fn arcanemp_is_a_game_even_being_called_a_launcher() {
    let home = home();
    with_arcanemp(&home);
    home.front(GAME);
    home.ticks(1);
    assert_eq!(home.playing().unwrap().name, "ArcaneMP");
    assert_eq!(home.pressed(), HOLDING);
}

/// O iniciador de um jogo comum continua não sendo jogo.
#[test]
fn other_launchers_are_still_not_games() {
    let home = home();
    with_arcanemp(&home);
    home.front(70);
    home.ticks(10);
    assert!(home.playing().is_none());
}

/// Quase tudo o que gasta por trás já está aberto quando o jogo começa. Depois, basta conferir de vez
/// em quando.
#[test]
fn a_long_game_is_hardly_looked_at() {
    let home = home();
    home.front(GAME);
    home.ticks(60);
    let before = home.windows.0.lock().unwrap().looks;
    home.ticks(600);
    let looks = home.windows.0.lock().unwrap().looks - before;
    assert!((1..=20).contains(&looks), "{looks}");
}

/// É o que diz que a janela do Smoth RunVoice já pode sair da memória.
#[test]
fn knows_how_long_the_game_has_been_in_front() {
    let home = home();
    let seconds = || home.guard.in_game_for();
    home.front(30);
    home.ticks(3);
    assert_eq!(seconds(), None);
    home.front(GAME);
    home.ticks(1);
    assert_eq!(seconds(), Some(0));
    home.ticks(12);
    assert_eq!(seconds(), Some(12));
    home.front(30);
    home.ticks(1);
    assert_eq!(seconds(), None, "a pessoa saiu do jogo por um momento");
    home.front(GAME);
    home.ticks(3);
    assert_eq!(seconds(), Some(2), "conta de novo");
}
