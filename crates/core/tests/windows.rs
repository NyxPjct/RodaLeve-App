//! O que só existe no Windows de verdade.
#![cfg(windows)]

use rodaleve_core::{
    desk::{self, Desk, Held, How},
    exam, facts, hardware,
    system::{Slot, System, Value, Windows},
};

/// Um teste só: no Wine, perguntar a memória em duas linhas ao mesmo tempo às vezes devolve zero.
#[test]
fn examines_this_pc() {
    let pc = hardware::detect().unwrap();
    println!("{pc:?}");
    assert!(pc.ram_mb > 256);
    assert!(pc.threads > 0);
    assert!(!pc.cpu.is_empty());

    let facts = facts::collect(Some(&pc));
    println!("{facts:?}");
    assert!(facts.today.0 >= 2026);
    assert!(facts.disks.iter().any(|disk| disk.letter == 'C'));
    assert!(facts.ram_used.unwrap() <= 100);
    for part in exam::examine(&pc, &facts) {
        println!("{part:?}");
    }
}

/// Escreve só em uma chave própria, apagada no fim.
#[test]
fn registry_values_come_and_go() {
    let key = format!(r"Software\RodaLeveTeste{}", std::process::id());
    let slot = |name: &str| Slot::User {
        key: key.clone(),
        name: name.into(),
    };
    assert_eq!(Windows.read(&slot("a")).unwrap(), None);
    Windows.write(&slot("a"), None).unwrap();
    for value in [
        Value::Number(7),
        Value::Bytes(vec![3, 0, 0, 0, 1]),
        Value::Text("a=1;".into()),
    ] {
        Windows.write(&slot("a"), Some(&value)).unwrap();
        assert_eq!(Windows.read(&slot("a")).unwrap(), Some(value));
    }
    Windows.write(&slot("a"), None).unwrap();
    assert_eq!(Windows.read(&slot("a")).unwrap(), None);
    windows_registry::CURRENT_USER.remove_tree(&key).unwrap();
    Windows.startup().unwrap();
}

/// Não é um teste sozinho: outro teste abre este programa de novo, só com ele, para ter o que segurar.
#[test]
fn counts_while_it_can() {
    let Ok(path) = std::env::var("RODALEVE_CONTA") else {
        return;
    };
    for number in 0..600 {
        std::fs::write(&path, number.to_string()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn slows_and_freezes_a_real_program_and_lets_it_go() {
    use std::{fs, process::Command, thread::sleep, time::Duration};

    let dir = tempfile::tempdir().unwrap();
    let count = dir.path().join("conta");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "counts_while_it_can"])
        .env("RODALEVE_CONTA", &count)
        .spawn()
        .unwrap();
    let wait = || sleep(Duration::from_millis(400));
    let now = || fs::read_to_string(&count).unwrap_or_default();
    wait();

    let desk = desk::Windows;
    let programs = desk.programs().unwrap();
    let program = programs.iter().find(|p| p.id == child.id()).unwrap();
    assert_eq!(program.parent, std::process::id());
    assert!(program.path.to_lowercase().ends_with(".exe"));
    let before = desk.read(program.id, program.started).unwrap();
    println!("{program:?} {before:?}");
    let held = |how| Held {
        id: program.id,
        started: program.started,
        name: program.name.clone(),
        how,
        before,
    };
    let priority = || desk.read(program.id, program.started).unwrap().priority;

    const NORMAL: u32 = 0x20;
    for (how, class) in [(How::Slow, 0x4000), (How::Boost, 0x8000)] {
        desk.press(&held(how)).unwrap();
        println!("{how:?} {:?}", desk.read(program.id, program.started));
        assert_eq!(priority(), Some(class));
        desk.free(&held(how)).unwrap();
        assert_eq!(desk.read(program.id, program.started).unwrap(), before);
        assert_eq!(priority(), Some(NORMAL));
    }

    desk.press(&held(How::Freeze)).unwrap();
    wait();
    let stopped = now();
    wait();
    assert_eq!(now(), stopped, "parado de verdade");
    desk.free(&held(How::Freeze)).unwrap();
    wait();
    assert_ne!(now(), stopped, "voltou a andar");

    // O mesmo número em outro programa não é tocado.
    let other = Held {
        started: 1,
        ..held(How::Freeze)
    };
    assert!(desk.press(&other).is_err());
    desk.free(&other).unwrap();

    child.kill().unwrap();
    child.wait().unwrap();
    desk.free(&held(How::Freeze)).unwrap();
    println!("{:?}", desk.front());
}
