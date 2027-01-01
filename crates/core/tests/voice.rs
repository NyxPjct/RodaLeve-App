//! O modificador de voz em um Windows de mentira: o microfone da pessoa tem que voltar sempre.

use smoothvoicer_core::{
    problem::{Code, Problem},
    program::Language,
    voice::{
        Audio, Device, Kind, Mine, Mix, NEXT, PhraseView, Recording, Role, Route, Stream, TOGGLE,
        Voice, VoiceError, VoiceView, Way, id_of, rescue, sound::Sound,
    },
};
use std::{
    io,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

const CABLE: (&str, &str) = ("cabo-in", "cabo-out");

#[derive(Default)]
struct World {
    devices: Vec<Device>,
    defaults: Vec<(Way, Role, String)>,
    /// Um jogo está gravando do microfone virtual.
    heard: bool,
    /// O que está tocando agora.
    playing: Option<(Route, Mix)>,
    opened: usize,
    refuse: bool,
    broken: bool,
    now: u64,
    /// O programa abre com o Windows por causa da voz.
    starts: bool,
    /// O que o microfone ouviu, quando a pessoa grava uma frase.
    said: Vec<f32>,
    /// A gravação em curso chegou ao tempo máximo.
    full: bool,
    /// A frase que está tocando, e em que voz.
    phrase: Option<(usize, Mix)>,
    language: Language,
    /// Como o Windows recusa abrir o som.
    closed: Option<io::ErrorKind>,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<World>>);

impl Fake {
    fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap()
    }
    fn set(&self, way: Way, role: Role, id: &str) {
        let mut world = self.world();
        world.defaults.retain(|(w, r, _)| (*w, *r) != (way, role));
        world.defaults.push((way, role, id.to_owned()));
    }
    fn get(&self, way: Way, role: Role) -> String {
        let world = self.world();
        let found = world
            .defaults
            .iter()
            .find(|(w, r, _)| (*w, *r) == (way, role));
        found.map(|(_, _, id)| id.clone()).unwrap_or_default()
    }
    /// O microfone que o Windows usa em cada caso.
    fn mics(&self) -> [String; 2] {
        Role::ALL.map(|role| self.get(Way::In, role))
    }
    fn unplug(&self, id: &str) {
        self.world().devices.retain(|device| device.id != id);
    }
    fn route(&self) -> Option<Route> {
        self.world()
            .playing
            .as_ref()
            .map(|(route, _)| route.clone())
    }
    fn wait(&self, voice: &Voice, ms: u64) {
        for _ in 0..ms.div_ceil(500) {
            self.world().now += 500;
            voice.tick();
        }
    }
}

struct Playing(Fake);
impl Stream for Playing {
    fn set(&self, mix: Mix) {
        if let Some((_, now)) = &mut self.0.world().playing {
            *now = mix;
        }
    }
    fn level(&self) -> f32 {
        0.5
    }
    fn is_alive(&self) -> bool {
        !self.0.world().broken
    }
}
impl Drop for Playing {
    fn drop(&mut self) {
        self.0.world().playing = None;
    }
}

/// Uma frase gravada tocando.
struct Again(Fake);
impl Stream for Again {
    fn set(&self, mix: Mix) {
        if let Some((_, now)) = &mut self.0.world().phrase {
            *now = mix;
        }
    }
    fn level(&self) -> f32 {
        0.25
    }
    fn is_alive(&self) -> bool {
        self.0.world().phrase.is_some()
    }
}
impl Drop for Again {
    fn drop(&mut self) {
        self.0.world().phrase = None;
    }
}

struct Taping(Fake);
impl Recording for Taping {
    fn level(&self) -> f32 {
        0.75
    }
    fn is_alive(&self) -> bool {
        !self.0.world().full
    }
    fn finish(self: Box<Self>) -> Vec<f32> {
        self.0.world().said.clone()
    }
}

impl Audio for Fake {
    fn now_ms(&self) -> u64 {
        self.world().now
    }
    fn language(&self) -> Language {
        self.world().language
    }
    fn devices(&self) -> io::Result<Vec<Device>> {
        Ok(self.world().devices.clone())
    }
    fn current(&self, way: Way, role: Role) -> io::Result<Option<String>> {
        Ok(Some(self.get(way, role)).filter(|id| !id.is_empty()))
    }
    fn set_default(&self, id: &str, role: Role) -> io::Result<()> {
        if self.world().refuse {
            return Err(io::Error::other("recusado"));
        }
        let way = self
            .world()
            .devices
            .iter()
            .find(|d| d.id == id)
            .unwrap()
            .way;
        self.set(way, role, id);
        Ok(())
    }
    fn start_with_windows(&self, on: bool) -> io::Result<()> {
        self.world().starts = on;
        Ok(())
    }
    fn is_heard(&self, id: &str) -> io::Result<bool> {
        assert_eq!(id, CABLE.1);
        Ok(self.world().heard)
    }
    fn record(&self, mic: &str, _: usize) -> io::Result<Box<dyn Recording>> {
        assert_eq!(mic, "interno");
        self.world().full = false;
        Ok(Box::new(Taping(self.clone())))
    }
    fn play(&self, speaker: &str, phrase: Arc<[f32]>, mix: Mix) -> io::Result<Box<dyn Stream>> {
        assert_eq!(speaker, "caixa");
        assert!(self.world().phrase.is_none(), "uma por vez");
        self.world().phrase = Some((phrase.len(), mix));
        Ok(Box::new(Again(self.clone())))
    }
    fn open(&self, route: &Route, mix: Mix) -> io::Result<Box<dyn Stream>> {
        let mut world = self.world();
        assert!(world.playing.is_none(), "um por vez");
        if let Some(why) = world.closed {
            return Err(why.into());
        }
        world.playing = Some((route.clone(), mix));
        world.opened += 1;
        world.broken = false;
        Ok(Box::new(Playing(self.clone())))
    }
}

fn device(id: &str, way: Way) -> Device {
    Device {
        id: id.to_owned(),
        name: format!("Aparelho {id}"),
        way,
        cable: id.starts_with("cabo"),
    }
}

/// Um notebook com dois microfones, que o Windows usa em casos diferentes.
fn pc(cable: bool) -> Fake {
    let fake = Fake(Arc::default());
    let mut devices = vec![
        device("interno", Way::In),
        device("mesa", Way::In),
        device("caixa", Way::Out),
    ];
    if cable {
        devices.push(device(CABLE.0, Way::Out));
        devices.push(device(CABLE.1, Way::In));
    }
    fake.world().devices = devices;
    fake.set(Way::In, Role::Everyday, "interno");
    fake.set(Way::In, Role::Talk, "mesa");
    for role in Role::ALL {
        fake.set(Way::Out, role, "caixa");
    }
    fake
}

fn voice(fake: &Fake, dir: &Path) -> Voice {
    Voice::new(Box::new(fake.clone()), dir)
}

const ORIGINAL: [&str; 2] = ["interno", "mesa"];

#[test]
fn without_the_virtual_microphone_nothing_is_touched() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let voice = voice(&fake, dir.path());
    assert!(matches!(voice.set_on(true), Err(VoiceError::NoCable)));
    let view = voice.view();
    assert!(!view.on && !view.cable);
    assert_eq!(fake.mics(), ORIGINAL);
}

#[test]
fn games_get_the_virtual_microphone_and_the_real_one_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    assert_eq!(fake.mics(), [CABLE.1; 2]);
    let view = voice.view();
    assert!(view.on && view.cable);
    assert_eq!(view.using.as_deref(), Some("Aparelho interno"));
    let names: Vec<_> = view.mics.iter().map(|mic| mic.id.as_str()).collect();
    assert_eq!(names, ["interno", "mesa"], "o virtual não é uma escolha");
    voice.set_on(false).unwrap();
    assert_eq!(fake.mics(), ORIGINAL);
    assert_eq!(fake.get(Way::Out, Role::Everyday), "caixa");
}

/// O microfone de verdade fica fechado enquanto nenhum programa escuta.
#[test]
fn the_real_microphone_only_opens_while_someone_listens() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.wait(&voice, 5_000);
    assert_eq!(fake.route(), None);

    fake.world().heard = true;
    fake.wait(&voice, 500);
    let route = Route {
        mic: "interno".into(),
        to: vec![CABLE.0.into()],
    };
    assert_eq!(fake.route(), Some(route.clone()));
    assert!(voice.view().live);

    // Um botão de falar abre e fecha o microfone a cada frase.
    fake.world().heard = false;
    fake.wait(&voice, 30_000);
    assert_eq!(fake.route(), Some(route));
    fake.wait(&voice, 40_000);
    assert_eq!(fake.route(), None);
    assert_eq!(fake.world().opened, 1);
}

#[test]
fn a_new_voice_gets_in_without_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.world().heard = true;
    fake.wait(&voice, 500);
    voice.choose("robot").unwrap();
    assert_eq!(heard(&fake), Kind::Robot.sound());
    voice.set_tone(3).unwrap();
    let higher = Sound {
        pitch: Kind::Robot.sound().pitch + 3.0,
        ..Kind::Robot.sound()
    };
    assert_eq!(heard(&fake), higher);
    assert!(fake.world().playing.as_ref().unwrap().1.clean);
    voice.set_clean(false).unwrap();
    assert!(!fake.world().playing.as_ref().unwrap().1.clean);
    assert_eq!(fake.world().opened, 1);
    voice.set_tone(99).unwrap();
    assert_eq!(voice.view().tone, 12, "o ajuste fino tem limite");
    voice.choose("uma que não existe").unwrap();
    assert_eq!(voice.view().voice, "robot");
}

/// A voz que está saindo agora.
fn heard(fake: &Fake) -> Sound {
    fake.world().playing.as_ref().unwrap().1.sound
}

/// O ajuste fino é de cada voz: o que fica bom em uma não serve para outra.
#[test]
fn each_voice_remembers_its_own_tone() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let one = voice(&fake, dir.path());
    for (id, tone) in [("sexy-man", -2), ("soft-woman", 1), ("kid", 0)] {
        one.choose(id).unwrap();
        one.set_tone(tone).unwrap();
    }
    let two = voice(&fake, dir.path());
    for (id, tone) in [("sexy-man", -2), ("soft-woman", 1), ("kid", 0)] {
        two.choose(id).unwrap();
        assert_eq!(two.view().tone, tone, "{id}");
    }
}

#[test]
fn the_next_favorite_comes_with_one_key() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let voice = voice(&fake, dir.path());
    let first = voice.view().voice;
    assert_eq!(first, id_of(Kind::default()));
    voice.choose_next().unwrap();
    assert_ne!(voice.view().voice, first, "sem favoritas, anda pelo elenco");
    for id in ["orc", "fan", "ghost"] {
        voice.set_favorite(id, true).unwrap();
    }
    voice.set_favorite("fan", false).unwrap();
    voice.set_favorite("não existe", true).unwrap();
    let mut seen = Vec::new();
    for _ in 0..3 {
        voice.choose_next().unwrap();
        seen.push(voice.view().voice);
    }
    assert_eq!(seen, ["orc", "ghost", "orc"]);
}

#[test]
fn the_person_makes_a_voice_and_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let one = voice(&fake, dir.path());
    one.choose("soft-woman").unwrap();
    one.set_tone(2).unwrap();
    one.hear(true).unwrap();
    let mut recipe = one.recipe("soft-woman").unwrap();
    assert_eq!(recipe.pitch, Kind::SoftWoman.sound().pitch + 2.0);
    // Mexendo nos controles, já se ouve. Um valor absurdo é contido.
    recipe.echo = 0.4;
    recipe.ring = 90.0;
    one.try_out(Some(recipe));
    assert_eq!((heard(&fake).echo, heard(&fake).ring), (0.4, 1.0));
    one.try_out(None);
    assert_eq!(heard(&fake).echo, 0.0);

    let mine = |id: &str, name: &str| Mine {
        id: id.to_owned(),
        name: name.to_owned(),
        look: Kind::SoftWoman,
        sound: recipe,
    };
    assert!(matches!(
        one.keep_mine(mine("", "  ")),
        Err(VoiceError::NoName)
    ));
    one.keep_mine(mine("", " Diva ")).unwrap();
    one.keep_mine(mine("", "Outra")).unwrap();
    one.keep_mine(mine("minha-1", "Diva 2")).unwrap();
    let view = one.view();
    let names: Vec<_> = view.mine.iter().map(|m| (&*m.id, &*m.name)).collect();
    assert_eq!(names, [("minha-1", "Diva 2"), ("minha-2", "Outra")]);
    assert_eq!((&*view.voice, view.tone), ("minha-1", 0));
    assert_eq!(heard(&fake).echo, 0.4);
    one.set_favorite("minha-1", true).unwrap();
    one.set_key("minha-1", Some("Ctrl+1".into())).unwrap();
    one.hear(false).unwrap();
    drop(one);

    let two = voice(&fake, dir.path());
    assert_eq!(two.view().mine, view.mine);
    two.forget_mine("minha-1").unwrap();
    let view = two.view();
    assert_eq!(view.voice, "soft-woman");
    assert!(view.favorites.is_empty() && view.keys.is_empty());
    assert_eq!(view.mine.len(), 1);
    // Um número que já foi de outra não volta enquanto houver uma mais nova.
    two.keep_mine(mine("", "Nova")).unwrap();
    assert_eq!(two.view().voice, "minha-3");
    for _ in 0..38 {
        two.keep_mine(mine("", "Mais uma")).unwrap();
    }
    assert!(matches!(
        two.keep_mine(mine("", "Demais")),
        Err(VoiceError::TooMany)
    ));
}

/// Fechou a janela no meio da criação: os jogos voltam a ouvir a voz escolhida.
#[test]
fn an_unfinished_voice_is_dropped_with_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.world().heard = true;
    fake.wait(&voice, 500);
    voice.try_out(Some(Kind::Fan.sound()));
    assert_eq!(heard(&fake), Kind::Fan.sound());
    fake.wait(&voice, 4_000);
    assert_eq!(heard(&fake), Kind::default().sound());
}

#[test]
fn a_key_does_one_thing() {
    let dir = tempfile::tempdir().unwrap();
    let voice = voice(&pc(false), dir.path());
    voice.set_key(TOGGLE, Some("Ctrl+F9".into())).unwrap();
    voice.set_key("robot", Some("Ctrl+F10".into())).unwrap();
    voice.set_key(NEXT, Some("Ctrl+F9".into())).unwrap();
    voice.set_key("não existe", Some("Ctrl+F8".into())).unwrap();
    let keys: Vec<_> = voice.keys().into_iter().collect();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(keys, [pair(NEXT, "Ctrl+F9"), pair("robot", "Ctrl+F10")]);
    voice.set_key("robot", None).unwrap();
    assert_eq!(voice.keys().len(), 1);
}

/// Grava uma frase uma vez e ouve em cada voz, antes de instalar qualquer coisa.
#[test]
fn a_phrase_is_heard_in_each_voice() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let voice = voice(&fake, dir.path());
    assert!(matches!(voice.play(), Err(VoiceError::NoPhrase)));
    assert_eq!(voice.view().phrase, PhraseView::None);

    // Só silêncio: avisa, em vez de tocar nada.
    fake.world().said = vec![0.001; 48_000];
    voice.record().unwrap();
    assert_eq!(voice.view().phrase, PhraseView::Recording);
    assert_eq!(voice.level(), 0.75);
    voice.stop();
    let view = voice.view();
    assert_eq!(view.phrase, PhraseView::None);
    assert_eq!(view.problem, Some(Code::Unheard.into()));

    // Um segundo de fala no meio de três de silêncio.
    let mut said = vec![0.0; 3 * 48_000];
    said[48_000..96_000].fill(0.3);
    fake.world().said = said;
    voice.record().unwrap();
    assert_eq!(voice.view().problem, None);
    // Chegou ao tempo máximo: para sozinha.
    fake.world().full = true;
    assert_eq!(voice.view().phrase, PhraseView::Ready);

    voice.choose("robot").unwrap();
    voice.play().unwrap();
    assert_eq!(voice.view().phrase, PhraseView::Playing);
    assert_eq!(voice.level(), 0.25);
    let (length, mix) = fake.world().phrase.unwrap();
    assert_eq!(length, 57_600 + 1 - 1, "a fala e um décimo de cada lado");
    assert_eq!(mix.sound, Kind::Robot.sound());
    // Trocar de voz no meio da frase muda o que se ouve.
    voice.choose("orc").unwrap();
    assert_eq!(fake.world().phrase.unwrap().1.sound, Kind::Orc.sound());
    voice.play().unwrap();
    fake.world().phrase = None;
    assert_eq!(voice.view().phrase, PhraseView::Ready);

    // Sem a janela, nada fica gravando.
    voice.record().unwrap();
    fake.wait(&voice, 4_000);
    assert_eq!(voice.level(), 0.0);
    assert_eq!(fake.mics(), ORIGINAL);
}

/// Quem vem da 0.7.0 continua com a voz e o microfone que escolheu.
#[test]
fn the_choice_from_the_old_version_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("jogos")).unwrap();
    let old =
        r#"{"on":false,"kind":"squirrel","tone":-3,"mic":"mesa","before":null,"installing":null}"#;
    std::fs::write(dir.path().join("jogos/voz.json"), old).unwrap();
    let fake = pc(true);
    let one = voice(&fake, dir.path());
    let view = one.view();
    assert_eq!(
        (&*view.voice, view.mic.as_deref()),
        ("squirrel", Some("mesa"))
    );
    // As vozes de antes dependiam de quem falava; o ajuste delas não serve nas novas.
    assert_eq!(view.tone, 0);
    assert!(view.clean && !view.on);
    // A pasta velha é apagada depois.
    std::fs::remove_dir_all(dir.path().join("jogos")).unwrap();
    assert_eq!(voice(&fake, dir.path()).view().voice, "squirrel");
}

#[test]
fn a_broken_file_starts_over() {
    for broken in ["", "{", "[]", r#"{"voice":"sumiu","mine":[]}"#] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("voz.json"), broken).unwrap();
        let voice = voice(&pc(true), dir.path());
        assert_eq!(voice.view().voice, id_of(Kind::default()), "{broken}");
        voice.set_on(true).unwrap();
        voice.choose("orc").unwrap();
    }
}

/// Sair do programa devolve o microfone; abrir de novo continua de onde parou.
#[test]
fn leaving_gives_it_back_and_coming_back_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let one = voice(&fake, dir.path());
    one.choose("cave").unwrap();
    one.set_tone(-2).unwrap();
    one.set_on(true).unwrap();
    one.close();
    assert_eq!(fake.mics(), ORIGINAL);
    fake.wait(&one, 2_000);
    assert_eq!(fake.mics(), ORIGINAL, "fechado, não volta sozinho");

    let two = voice(&fake, dir.path());
    fake.wait(&two, 500);
    assert_eq!(fake.mics(), [CABLE.1; 2]);
    let view = two.view();
    assert_eq!((view.on, &*view.voice, view.tone), (true, "cave", -2));
    two.set_on(false).unwrap();
    assert_eq!(fake.mics(), ORIGINAL);
}

/// Se o programa cair, o segundo programa devolve. Se nem ele rodar, a próxima abertura lembra.
#[test]
fn a_crash_does_not_leave_the_person_without_a_microphone() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let fallen = voice(&fake, dir.path());
    fallen.set_on(true).unwrap();
    std::mem::forget(fallen);
    rescue(Box::new(fake.clone()), dir.path());
    assert_eq!(fake.mics(), ORIGINAL);

    let fallen = voice(&fake, dir.path());
    fake.wait(&fallen, 500);
    assert_eq!(fake.mics(), [CABLE.1; 2]);
    std::mem::forget(fallen);
    let next = voice(&fake, dir.path());
    fake.wait(&next, 500);
    assert_eq!(next.view().using.as_deref(), Some("Aparelho interno"));
    next.set_on(false).unwrap();
    assert_eq!(fake.mics(), ORIGINAL);
}

/// Ligou um fone: o Windows troca o microfone sozinho, e é nele que a pessoa vai falar.
#[test]
fn a_new_headset_becomes_the_real_microphone() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.world().heard = true;
    fake.wait(&voice, 60_000);
    fake.world().devices.push(device("fone", Way::In));
    for role in Role::ALL {
        fake.set(Way::In, role, "fone");
    }
    fake.wait(&voice, 6_000);
    assert_eq!(fake.mics(), [CABLE.1; 2]);
    assert_eq!(fake.route().unwrap().mic, "fone");

    // Tirou o fone: volta para o que sobrou, sem ficar mudo.
    fake.unplug("fone");
    fake.world().broken = true;
    fake.wait(&voice, 6_000);
    assert_eq!(fake.route().unwrap().mic, "interno");
    voice.set_on(false).unwrap();
    assert!(!fake.mics().contains(&CABLE.1.to_owned()));
    assert!(!fake.mics().contains(&"fone".to_owned()));
}

/// Dois programas trocando o microfone um do outro sem parar só atrapalhariam.
#[test]
fn it_does_not_fight_another_program() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    let mut taken = 0;
    for _ in 0..40 {
        fake.set(Way::In, Role::Everyday, "mesa");
        fake.wait(&voice, 500);
        taken += usize::from(fake.get(Way::In, Role::Everyday) == CABLE.1);
    }
    assert!((1..=2).contains(&taken), "{taken} trocas em 20 segundos");
}

#[test]
fn the_person_picks_the_microphone() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.world().heard = true;
    fake.wait(&voice, 500);
    voice.set_mic(Some("mesa".into())).unwrap();
    assert_eq!(fake.route().unwrap().mic, "mesa");
    let view = voice.view();
    assert_eq!(view.mic.as_deref(), Some("mesa"));
    // Saiu da tomada: usa o outro, mas lembra da escolha.
    fake.unplug("mesa");
    fake.world().broken = true;
    fake.wait(&voice, 6_000);
    assert_eq!(fake.route().unwrap().mic, "interno");
    fake.world().devices.push(device("mesa", Way::In));
    fake.wait(&voice, 6_000);
    assert_eq!(fake.route().unwrap().mic, "mesa");
}

/// Dá para se ouvir antes de instalar qualquer coisa. Sem a tela aberta, isso para sozinho.
#[test]
fn hearing_oneself_works_alone_and_stops_alone() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let voice = voice(&fake, dir.path());
    voice.hear(true).unwrap();
    let route = fake.route().unwrap();
    assert_eq!(
        (route.mic.as_str(), route.to),
        ("interno", vec!["caixa".to_owned()])
    );
    let see = |voice: &Voice| -> VoiceView {
        fake.wait(voice, 1_000);
        voice.view()
    };
    for _ in 0..10 {
        let view = see(&voice);
        assert!(view.hearing && !view.live);
        assert_eq!(voice.level(), 0.5);
    }
    fake.wait(&voice, 5_000);
    assert_eq!(fake.route(), None);
    assert!(!voice.view().hearing);
    assert_eq!(fake.mics(), ORIGINAL);
}

#[test]
fn hearing_oneself_while_a_game_listens_goes_to_both() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.world().heard = true;
    fake.wait(&voice, 500);
    voice.hear(true).unwrap();
    assert_eq!(fake.route().unwrap().to, [CABLE.0, "caixa"]);
    voice.hear(false).unwrap();
    assert_eq!(fake.route().unwrap().to, [CABLE.0]);
}

/// Instalar o microfone virtual pode fazer o Windows mandar o som do PC para ele, e a pessoa fica sem som.
#[test]
fn installing_does_not_steal_the_sound_of_the_pc() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(false);
    let one = voice(&fake, dir.path());
    one.before_install().unwrap();
    assert!(one.view().restart && !one.find_cable());
    // O aparelho só aparece depois de reiniciar o PC, já como o principal.
    drop(one);
    fake.world()
        .devices
        .extend([device(CABLE.0, Way::Out), device(CABLE.1, Way::In)]);
    for role in Role::ALL {
        fake.set(Way::Out, role, CABLE.0);
        fake.set(Way::In, role, CABLE.1);
    }
    let two = voice(&fake, dir.path());
    fake.wait(&two, 1_000);
    assert!(!two.view().restart && two.find_cable());
    assert_eq!(fake.get(Way::Out, Role::Everyday), "caixa");
    assert_eq!(fake.get(Way::Out, Role::Talk), "caixa");
    assert_eq!(fake.mics(), ORIGINAL);
    two.set_on(true).unwrap();
    assert_eq!(two.view().using.as_deref(), Some("Aparelho interno"));

    // O Windows às vezes troca alguns segundos depois de o aparelho aparecer.
    fake.set(Way::Out, Role::Everyday, CABLE.0);
    fake.wait(&two, 6_000);
    assert_eq!(fake.get(Way::Out, Role::Everyday), "caixa");

    // Depois disso, quem manda é a pessoa.
    fake.wait(&two, 30_000);
    fake.set(Way::Out, Role::Everyday, CABLE.0);
    fake.wait(&two, 20_000);
    assert_eq!(fake.get(Way::Out, Role::Everyday), CABLE.0);
}

/// O Windows já usava o microfone virtual. Desligado, ninguém fala nele, então volta para um de verdade.
#[test]
fn a_virtual_microphone_already_in_use_does_not_stay_mute() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    for role in Role::ALL {
        fake.set(Way::In, role, CABLE.1);
    }
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    assert_eq!(voice.view().using.as_deref(), Some("Aparelho interno"));
    voice.set_on(false).unwrap();
    assert_eq!(fake.mics(), ["interno"; 2]);
}

#[test]
fn problems_are_told_and_nothing_stays_half_done() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    fake.world().refuse = true;
    assert!(voice.set_on(true).is_err());
    assert!(!voice.view().on);
    fake.world().refuse = false;
    voice.set_on(true).unwrap();
    for mic in ORIGINAL {
        fake.unplug(mic);
    }
    fake.world().heard = true;
    fake.wait(&voice, 6_000);
    assert_eq!(voice.view().problem, Some(Code::NoMic.into()));
    fake.world().devices.push(device("interno", Way::In));
    fake.wait(&voice, 6_000);
    let view = voice.view();
    assert!(view.live && view.problem.is_none(), "{:?}", view.problem);
}

/// A tela diz o que fazer em cada caso, então ela precisa saber qual é.
#[test]
fn a_sound_that_does_not_open_says_why() {
    let other = Problem {
        code: Code::Sound,
        detail: Some(io::Error::from(io::ErrorKind::NotFound).to_string()),
    };
    for (why, problem) in [
        (io::ErrorKind::PermissionDenied, Code::MicBlocked.into()),
        (io::ErrorKind::ResourceBusy, Code::SoundBusy.into()),
        (io::ErrorKind::TimedOut, Code::SoundSilent.into()),
        (io::ErrorKind::NotFound, other),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let fake = pc(true);
        let voice = voice(&fake, dir.path());
        voice.set_on(true).unwrap();
        fake.world().heard = true;
        fake.world().closed = Some(why);
        fake.wait(&voice, 1_000);
        assert_eq!(voice.view().problem, Some(problem));
    }
}

/// Na primeira vez, a tela fala a língua do Windows. Depois, a que a pessoa escolheu.
#[test]
fn the_language_starts_as_the_one_of_windows_and_stays_as_chosen() {
    for (windows, other) in [
        (Language::English, Language::Portuguese),
        (Language::Portuguese, Language::English),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let fake = pc(true);
        fake.world().language = windows;
        let one = voice(&fake, dir.path());
        assert_eq!(one.view().language, windows);
        // Mexer em outra coisa não muda a língua na próxima vez.
        one.choose("orc").unwrap();
        assert_eq!(voice(&fake, dir.path()).view().language, windows);
        one.set_language(other).unwrap();
        assert_eq!(one.language(), other);
        assert_eq!(voice(&fake, dir.path()).view().language, other);
    }
}

/// Até a 1.0.0 só havia português. Quem já usava não pode abrir o programa e achar outra língua.
#[test]
fn whoever_already_had_the_app_stays_in_portuguese() {
    for (file, saved) in [
        ("voz.json", r#"{"voice":"orc","on":false}"#),
        ("jogos/voz.json", r#"{"kind":"monster","tone":2}"#),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, saved).unwrap();
        let fake = pc(true);
        fake.world().language = Language::English;
        let view = voice(&fake, dir.path()).view();
        assert_eq!(view.language, Language::Portuguese, "{file}");
    }
}

/// Desinstalaram o microfone virtual com a voz ligada: o Windows já escolheu outro, e fica.
#[test]
fn removing_the_virtual_microphone_is_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.set_on(true).unwrap();
    fake.unplug(CABLE.0);
    fake.unplug(CABLE.1);
    for role in Role::ALL {
        fake.set(Way::In, role, "mesa");
    }
    fake.wait(&voice, 6_000);
    let view = voice.view();
    assert!(!view.cable && view.problem.is_some());
    voice.set_on(false).unwrap();
    assert_eq!(fake.mics(), ["mesa"; 2]);
}

/// Sem abrir com o Windows, ligar o PC deixaria os jogos ouvindo um microfone vazio.
#[test]
fn while_on_it_opens_with_windows() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let voice = voice(&fake, dir.path());
    voice.keep_startup();
    assert!(!fake.world().starts);
    voice.set_on(true).unwrap();
    assert!(fake.world().starts);
    // Um programa de limpeza tirou: volta na próxima vez que abrir.
    fake.world().starts = false;
    voice.keep_startup();
    assert!(fake.world().starts);
    voice.set_on(false).unwrap();
    assert!(!fake.world().starts);
}

/// A pessoa não deu a permissão: a tela não pode pedir para reiniciar o PC.
#[test]
fn a_refused_install_is_forgotten() {
    let dir = tempfile::tempdir().unwrap();
    let voice = voice(&pc(false), dir.path());
    voice.before_install().unwrap();
    voice.cancel_install().unwrap();
    assert!(!voice.view().restart);
}
