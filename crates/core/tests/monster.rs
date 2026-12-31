use rodaleve_core::{
    monster::Monster,
    system::{Slot, System, Value},
};
use std::{
    collections::BTreeMap,
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
};

const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const WINDOWED: &str = "DirectXUserGlobalSettings";

/// Um Windows de mentira: guarda os ajustes e pode recusar alguns.
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    values: BTreeMap<String, Value>,
    refuse: Vec<String>,
}

impl Fake {
    fn pc() -> Self {
        let fake = Self::default();
        fake.set("plano", Value::Text(BALANCED.into()));
        fake
    }
    fn set(&self, slot: &str, value: Value) {
        self.0.lock().unwrap().values.insert(slot.into(), value);
    }
    fn get(&self, slot: &str) -> Option<Value> {
        self.0.lock().unwrap().values.get(slot).cloned()
    }
    fn all(&self) -> BTreeMap<String, Value> {
        self.0.lock().unwrap().values.clone()
    }
    fn refuse(&self, slots: &[&str]) {
        self.0.lock().unwrap().refuse = slots.iter().map(|s| s.to_string()).collect();
    }
}

fn name(slot: &Slot) -> String {
    match slot {
        Slot::PowerPlan => "plano".into(),
        Slot::User { name, .. } => name.clone(),
    }
}

impl System for Fake {
    fn read(&self, slot: &Slot) -> io::Result<Option<Value>> {
        Ok(self.get(&name(slot)))
    }
    fn write(&self, slot: &Slot, value: Option<&Value>) -> io::Result<()> {
        let mut state = self.0.lock().unwrap();
        let name = name(slot);
        if state.refuse.contains(&name) {
            return Err(io::Error::other("recusado"));
        }
        match value {
            Some(value) => state.values.insert(name, value.clone()),
            None => state.values.remove(&name),
        };
        Ok(())
    }
    fn startup(&self) -> io::Result<Vec<String>> {
        Ok(vec![
            "Discord".into(),
            "Teclado Gamer".into(),
            "Navegador_5EFC0ECB77A7585FE9DC".into(),
            "Cooperativa Opera".into(),
            "RodaLeve".into(),
        ])
    }
}

struct Pc {
    windows: Fake,
    monster: Monster,
    dir: tempfile::TempDir,
}

fn pc() -> Pc {
    let dir = tempfile::tempdir().unwrap();
    let windows = Fake::pc();
    let monster = Monster::new(Box::new(windows.clone()), dir.path().to_owned())
        .with_program(r"C:\Programas\RodaLeve.exe".into());
    Pc {
        windows,
        monster,
        dir,
    }
}

impl Pc {
    fn ids(&self) -> Vec<String> {
        self.monster
            .view()
            .unwrap()
            .tunings
            .into_iter()
            .map(|t| t.id)
            .collect()
    }
    fn record(&self) -> PathBuf {
        self.dir.path().join("modo-monstro.json")
    }
}

#[test]
fn turns_everything_on_and_back_off() {
    let pc = pc();
    pc.windows.set("EnableTransparency", Value::Number(1));
    let before = pc.windows.all();
    assert!(!pc.monster.view().unwrap().on);

    assert_eq!(pc.monster.turn_on(&pc.ids()).unwrap(), Vec::<String>::new());
    let view = pc.monster.view().unwrap();
    assert!(view.on);
    assert!(view.tunings.iter().all(|t| t.done), "{:?}", view.tunings);
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(0)));
    assert_eq!(pc.windows.get("AppCaptureEnabled"), Some(Value::Number(0)));

    assert_eq!(pc.monster.turn_off().unwrap(), Vec::<String>::new());
    assert_eq!(pc.windows.all(), before);
    assert!(!pc.monster.view().unwrap().on);
    assert!(!pc.record().exists());
}

#[test]
fn only_changes_what_was_chosen() {
    let pc = pc();
    pc.monster.turn_on(&["transparencia".into()]).unwrap();
    assert_eq!(pc.windows.get("AppCaptureEnabled"), None);
    assert_eq!(pc.windows.get("Discord"), None);
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(0)));
}

#[test]
fn startup_programs_are_paused_like_the_task_manager_does() {
    let pc = pc();
    let view = pc.monster.view().unwrap();
    let find = |id: &str| view.tunings.iter().find(|t| t.id == id).unwrap();
    assert!(find("inicio:Discord").suggested);
    assert!(
        !find("inicio:Teclado Gamer").suggested,
        "programa desconhecido só sai se a pessoa quiser"
    );
    assert!(
        !find("inicio:Cooperativa Opera").suggested,
        "não é o navegador Opera"
    );
    pc.monster.turn_on(&["inicio:Discord".into()]).unwrap();
    let Some(Value::Bytes(bytes)) = pc.windows.get("Discord") else {
        panic!()
    };
    assert_eq!((bytes.len(), &bytes[..4]), (12, &[3, 0, 0, 0][..]));
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.get("Discord"), None);
}

/// Já desligado no Gerenciador de Tarefas: não há o que mudar nem o que desfazer.
#[test]
fn already_paused_program_is_left_alone() {
    let pc = pc();
    let paused = Value::Bytes(vec![3, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9]);
    pc.windows.set("Discord", paused.clone());
    pc.monster.turn_on(&["inicio:Discord".into()]).unwrap();
    assert_eq!(pc.windows.get("Discord"), Some(paused));
    assert!(!pc.monster.view().unwrap().on);
}

#[test]
fn what_the_person_changed_later_stays() {
    let pc = pc();
    pc.monster
        .turn_on(&["transparencia".into(), "gravacao".into()])
        .unwrap();
    pc.windows.set("EnableTransparency", Value::Number(7));
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(7)));
    assert_eq!(pc.windows.get("AppCaptureEnabled"), None);
}

#[test]
fn turning_on_twice_still_goes_back_to_the_original() {
    let pc = pc();
    let before = pc.windows.all();
    pc.monster.turn_on(&["transparencia".into()]).unwrap();
    pc.monster.turn_on(&pc.ids()).unwrap();
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.all(), before);
}

/// Entre ligar duas vezes, a pessoa escolheu outro valor: é para ele que volta.
#[test]
fn the_latest_choice_is_the_one_restored() {
    let pc = pc();
    pc.monster.turn_on(&["transparencia".into()]).unwrap();
    pc.windows.set("EnableTransparency", Value::Number(1));
    pc.monster.turn_on(&["transparencia".into()]).unwrap();
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(1)));
}

#[test]
fn one_refused_change_does_not_stop_the_others() {
    let pc = pc();
    let before = pc.windows.all();
    pc.windows.refuse(&["AutoGameModeEnabled"]);
    pc.windows.set("AutoGameModeEnabled", Value::Number(0));
    let before = BTreeMap::from_iter(before.into_iter().chain(pc.windows.all()));
    let problems = pc
        .monster
        .turn_on(&["modo-jogo".into(), "transparencia".into()])
        .unwrap();
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].starts_with("Prioridade para o jogo: "),
        "{problems:?}"
    );
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(0)));
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.all(), before);
}

#[test]
fn failed_undo_can_be_tried_again() {
    let pc = pc();
    let before = pc.windows.all();
    pc.monster.turn_on(&pc.ids()).unwrap();
    pc.windows.refuse(&["EnableTransparency"]);
    assert_eq!(pc.monster.turn_off().unwrap().len(), 1);
    assert!(pc.monster.view().unwrap().on);
    pc.windows.refuse(&[]);
    assert_eq!(pc.monster.turn_off().unwrap().len(), 0);
    assert_eq!(pc.windows.all(), before);
}

/// Sem conseguir guardar o valor antigo, nada pode mudar.
#[test]
fn nothing_changes_when_the_record_cannot_be_saved() {
    let pc = pc();
    let before = pc.windows.all();
    std::fs::create_dir(pc.record()).unwrap();
    assert!(pc.monster.turn_on(&pc.ids()).is_err());
    assert_eq!(pc.windows.all(), before);
}

#[test]
fn broken_record_is_explained_and_nothing_is_touched() {
    let pc = pc();
    std::fs::write(pc.record(), "{").unwrap();
    let before = pc.windows.all();
    assert!(pc.monster.turn_on(&pc.ids_unchecked()).is_err());
    assert!(pc.monster.turn_off().is_err());
    assert_eq!(pc.windows.all(), before);
    let view = pc.monster.view().unwrap();
    assert!(view.problem.unwrap().contains("registro"));
}

impl Pc {
    fn ids_unchecked(&self) -> Vec<String> {
        vec!["transparencia".into()]
    }
}

/// Como a 0.5.0 registrava: o processador nunca descansava, mesmo com o RodaLeve fechado, e os jogos em
/// janela desenhavam por outro caminho.
fn turned_on_by_an_older_version() -> Pc {
    let pc = pc();
    pc.windows.set("plano", Value::Text(HIGH.into()));
    pc.windows
        .set(WINDOWED, Value::Text("SwapEffectUpgradeEnable=1;".into()));
    pc.windows.set("EnableTransparency", Value::Number(0));
    let record = format!(
        r#"[{{"slot":"PowerPlan","old":{{"Text":"{BALANCED}"}},"new":{{"Text":"{HIGH}"}}}},
            {{"slot":{{"User":{{"key":"Software\\Microsoft\\DirectX\\UserGpuPreferences","name":"{WINDOWED}"}}}},
              "old":null,"new":{{"Text":"SwapEffectUpgradeEnable=1;"}}}},
            {{"slot":{{"User":{{"key":"Tema","name":"EnableTransparency"}}}},
              "old":{{"Number":1}},"new":{{"Number":0}}}}]"#
    );
    std::fs::write(pc.record(), record).unwrap();
    pc
}

#[test]
fn what_strained_the_pc_is_no_longer_offered() {
    for tuning in pc().monster.view().unwrap().tunings {
        assert!(
            !["energia", "janela"].contains(&tuning.id.as_str()),
            "{tuning:?}"
        );
    }
}

#[test]
fn an_update_undoes_what_strained_the_pc_and_keeps_the_rest() {
    let pc = turned_on_by_an_older_version();
    assert!(pc.monster.retire().unwrap().is_empty());
    assert_eq!(pc.windows.get("plano"), Some(Value::Text(BALANCED.into())));
    assert_eq!(pc.windows.get(WINDOWED), None);
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(0)));
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.get("EnableTransparency"), Some(Value::Number(1)));
    assert!(!pc.record().exists());
}

#[test]
fn an_update_keeps_the_plan_the_person_chose_later_and_tries_again_when_refused() {
    let pc = turned_on_by_an_older_version();
    pc.windows.set("plano", Value::Text("economia".into()));
    pc.windows.refuse(&[WINDOWED]);
    assert_eq!(pc.monster.retire().unwrap().len(), 1);
    assert_eq!(
        pc.windows.get("plano"),
        Some(Value::Text("economia".into()))
    );
    pc.windows.refuse(&[]);
    assert!(pc.monster.retire().unwrap().is_empty());
    assert_eq!(pc.windows.get(WINDOWED), None);
}

#[test]
fn startup_names_are_shown_without_codes() {
    let view = pc().monster.view().unwrap();
    let shown = |id: &str| {
        view.tunings
            .iter()
            .find(|t| t.id == id)
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(shown("inicio:Navegador_5EFC0ECB77A7585FE9DC"), "Navegador");
    assert_eq!(shown("inicio:Teclado Gamer"), "Teclado Gamer");
}

#[test]
fn opens_with_windows_without_showing_a_window() {
    let pc = pc();
    let view = pc.monster.view().unwrap();
    assert!(
        view.tunings
            .iter()
            .any(|t| t.id == "abrir-sozinho" && t.suggested)
    );
    assert!(
        view.tunings.iter().all(|t| t.id != "inicio:RodaLeve"),
        "não oferece pausar a si mesmo"
    );
    pc.monster.turn_on(&["abrir-sozinho".into()]).unwrap();
    assert_eq!(
        pc.windows.get("RodaLeve"),
        Some(Value::Text(r#""C:\Programas\RodaLeve.exe" --vigia"#.into()))
    );
    pc.monster.turn_off().unwrap();
    assert_eq!(pc.windows.get("RodaLeve"), None);
}

/// Notebook com duas placas: o jogo passa a abrir na forte, e a escolha da pessoa vale mais.
#[test]
fn a_game_opens_on_the_strong_gpu() {
    const GAME: &str = r"D:\Jogos\jogo.exe";
    let pc = pc();
    let before = pc.windows.all();
    assert!(pc.monster.use_strong_gpu(GAME).unwrap());
    assert!(!pc.monster.use_strong_gpu(GAME).unwrap(), "uma vez basta");
    let changed: Vec<_> = pc
        .windows
        .all()
        .into_iter()
        .filter(|(slot, _)| !before.contains_key(slot))
        .collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].0, GAME);
    assert_eq!(changed[0].1, Value::Text("GpuPreference=2;".into()));
    assert!(pc.monster.view().unwrap().on, "existe algo a desfazer");

    assert!(pc.monster.turn_off().unwrap().is_empty());
    assert_eq!(pc.windows.all(), before);

    pc.windows
        .set(&changed[0].0, Value::Text("GpuPreference=1;".into()));
    assert!(!pc.monster.use_strong_gpu(GAME).unwrap());
    // Os programas da loja da Microsoft não são achados pela pasta.
    let store = r"C:\Program Files\WindowsApps\Jogo_1.0\jogo.exe";
    assert!(!pc.monster.use_strong_gpu(store).unwrap());
    assert!(pc.monster.turn_off().unwrap().is_empty());
    assert_eq!(
        pc.windows.get(&changed[0].0),
        Some(Value::Text("GpuPreference=1;".into()))
    );
}

/// O desinstalador da versão antiga, quando roda antes de atualizar, tira o vigia da inicialização.
#[test]
fn an_update_does_not_stop_the_guard_from_starting_with_windows() {
    let pc = pc();
    pc.monster.keep_startup().unwrap();
    assert_eq!(pc.windows.get("RodaLeve"), None, "ninguém pediu");

    pc.monster.turn_on(&["abrir-sozinho".into()]).unwrap();
    let started = pc.windows.get("RodaLeve");
    assert!(started.is_some());
    pc.windows.0.lock().unwrap().values.remove("RodaLeve");
    pc.monster.keep_startup().unwrap();
    assert_eq!(pc.windows.get("RodaLeve"), started);

    assert!(pc.monster.turn_off().unwrap().is_empty());
    pc.monster.keep_startup().unwrap();
    assert_eq!(pc.windows.get("RodaLeve"), None);
}

/// O programa mudou de nome e de pasta: a inicialização tem que apontar para o novo, e desligar ainda a tira.
#[test]
fn a_new_name_still_starts_with_windows() {
    let pc = pc();
    pc.monster.turn_on(&["abrir-sozinho".into()]).unwrap();
    let old = pc.windows.get("RodaLeve").unwrap();
    let monster = Monster::new(Box::new(pc.windows.clone()), pc.dir.path().to_owned())
        .with_program(r"C:\Novo nome\Novo nome.exe".into());
    monster.keep_startup().unwrap();
    let new = Value::Text("\"C:\\Novo nome\\Novo nome.exe\" --vigia".into());
    assert_ne!(old, new);
    assert_eq!(pc.windows.get("RodaLeve"), Some(new.clone()));
    assert!(monster.turn_off().unwrap().is_empty());
    assert_eq!(pc.windows.get("RodaLeve"), None);

    // O instalador já tinha apontado para o novo.
    pc.monster.turn_on(&["abrir-sozinho".into()]).unwrap();
    pc.windows.set("RodaLeve", new);
    monster.keep_startup().unwrap();
    monster.turn_off().unwrap();
    assert_eq!(pc.windows.get("RodaLeve"), None);

    // A pessoa trocou por conta própria: a escolha dela fica.
    monster.turn_on(&["abrir-sozinho".into()]).unwrap();
    pc.windows.set("RodaLeve", Value::Text("outro.exe".into()));
    monster.keep_startup().unwrap();
    assert_eq!(
        pc.windows.get("RodaLeve"),
        Some(Value::Text("outro.exe".into()))
    );
}
