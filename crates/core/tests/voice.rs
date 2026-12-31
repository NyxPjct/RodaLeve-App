//! O modificador de voz em um Windows de mentira: o microfone da pessoa tem que voltar sempre.

use rodaleve_core::voice::{
    Audio, Device, Kind, Role, Route, Stream, Voice, VoiceError, VoiceView, Way, rescue,
    sound::Sound,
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
    playing: Option<(Route, Sound)>,
    opened: usize,
    refuse: bool,
    broken: bool,
    now: u64,
    /// O programa abre com o Windows por causa da voz.
    starts: bool,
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
    fn set(&self, sound: Sound) {
        if let Some((_, now)) = &mut self.0.world().playing {
            *now = sound;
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

impl Audio for Fake {
    fn now_ms(&self) -> u64 {
        self.world().now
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
    fn open(&self, route: &Route, sound: Sound) -> io::Result<Box<dyn Stream>> {
        let mut world = self.world();
        assert!(world.playing.is_none(), "um por vez");
        world.playing = Some((route.clone(), sound));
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
    Voice::new(Box::new(fake.clone()), dir.to_owned())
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
    voice.choose(Kind::Robot, 3).unwrap();
    let sound = fake.world().playing.as_ref().unwrap().1;
    assert_eq!(sound, Kind::Robot.sound(3.0));
    assert_eq!(fake.world().opened, 1);
    voice.choose(Kind::Robot, 99).unwrap();
    assert_eq!(voice.view().tone, 12, "o ajuste fino tem limite");
}

/// Sair do programa devolve o microfone; abrir de novo continua de onde parou.
#[test]
fn leaving_gives_it_back_and_coming_back_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let fake = pc(true);
    let one = voice(&fake, dir.path());
    one.choose(Kind::Cave, -2).unwrap();
    one.set_on(true).unwrap();
    one.close();
    assert_eq!(fake.mics(), ORIGINAL);
    fake.wait(&one, 2_000);
    assert_eq!(fake.mics(), ORIGINAL, "fechado, não volta sozinho");

    let two = voice(&fake, dir.path());
    fake.wait(&two, 500);
    assert_eq!(fake.mics(), [CABLE.1; 2]);
    let view = two.view();
    assert_eq!((view.on, view.kind, view.tone), (true, Kind::Cave, -2));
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
    rescue(Box::new(fake.clone()), dir.path().to_owned());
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
        assert_eq!(view.level, 0.5);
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
    let problem = voice.view().problem.unwrap();
    assert!(problem.contains("microfone"), "{problem}");
    fake.world().devices.push(device("interno", Way::In));
    fake.wait(&voice, 6_000);
    let view = voice.view();
    assert!(view.live && view.problem.is_none(), "{:?}", view.problem);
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
    // O Modo Monstro foi desligado, e levou com ele o que abria os dois.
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
