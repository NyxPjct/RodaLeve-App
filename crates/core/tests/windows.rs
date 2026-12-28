//! O que só existe no Windows de verdade.
#![cfg(windows)]

use rodaleve_core::{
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
    for value in [Value::Number(7), Value::Bytes(vec![3, 0, 0, 0, 1])] {
        Windows.write(&slot("a"), Some(&value)).unwrap();
        assert_eq!(Windows.read(&slot("a")).unwrap(), Some(value));
    }
    Windows.write(&slot("a"), None).unwrap();
    assert_eq!(Windows.read(&slot("a")).unwrap(), None);
    windows_registry::CURRENT_USER.remove_tree(&key).unwrap();
    Windows.startup().unwrap();
}
