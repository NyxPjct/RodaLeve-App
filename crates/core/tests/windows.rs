//! O que só existe no Windows de verdade.
#![cfg(windows)]

use rodaleve_core::{
    desk::{self, Desk, Held, How, Program},
    exam, facts, guard, hardware,
    system::{Slot, System, Value, Windows},
};
use std::os::windows::io::AsRawHandle;
use windows::Win32::{
    Foundation::{HANDLE, NTSTATUS},
    System::Threading::{PROCESS_CREATION_FLAGS, SetPriorityClass},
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

/// Abre este programa de novo, contando em um arquivo.
struct Counter {
    child: std::process::Child,
    file: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

impl Counter {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("conta");
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "counts_while_it_can"])
            .env("RODALEVE_CONTA", &file)
            .spawn()
            .unwrap();
        wait();
        Self {
            child,
            file,
            _dir: dir,
        }
    }

    fn now(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap_or_default()
    }

    fn program(&self) -> Program {
        let programs = desk::Windows.programs().unwrap();
        let id = self.child.id();
        programs.into_iter().find(|p| p.id == id).unwrap()
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait() {
    std::thread::sleep(std::time::Duration::from_millis(400));
}

fn hold(program: &Program) -> Held {
    Held {
        id: program.id,
        started: program.started,
        name: program.name.clone(),
        how: How::Slow,
        before: desk::Windows.read(program.id, program.started).unwrap(),
    }
}

const NORMAL: u32 = 0x20;
const IDLE: u32 = 0x40;
const BELOW: u32 = 0x4000;

windows::core::link!("ntdll.dll" "system" fn NtSuspendProcess(process: HANDLE) -> NTSTATUS);

impl Counter {
    fn set_priority(&self, priority: u32) {
        let handle = HANDLE(self.child.as_raw_handle());
        // SAFETY: o programa é nosso e continua aberto.
        unsafe { SetPriorityClass(handle, PROCESS_CREATION_FLAGS(priority)) }.unwrap();
    }

    /// Para o programa, como a 0.5.0 fazia, e devolve o registro que ela deixava.
    fn freeze(&self) -> Held {
        let held = Held {
            how: How::Freeze,
            ..hold(&self.program())
        };
        // SAFETY: o programa é nosso e continua aberto.
        unsafe { NtSuspendProcess(HANDLE(self.child.as_raw_handle())) }
            .ok()
            .unwrap();
        held
    }
}

#[test]
fn slows_a_real_program_and_lets_it_go() {
    let mut counter = Counter::new();
    counter.set_priority(NORMAL);
    let desk = desk::Windows;
    println!("{:?}", desk.cores());
    let program = counter.program();
    assert_eq!(program.parent, std::process::id());
    assert!(program.path.to_lowercase().ends_with(".exe"));
    let read = || desk.read(program.id, program.started).unwrap();
    let before = read();
    println!("{program:?} {before:?}");

    let held = hold(&program);
    desk.press(&held).unwrap();
    println!("{:?}", read());
    assert_eq!(read().priority, Some(BELOW));
    let counted = counter.now();
    wait();
    assert_ne!(counter.now(), counted, "segurado, mas continua andando");
    desk.free(&held).unwrap();
    assert_eq!(read(), before);

    // O mesmo número em outro programa não é tocado.
    let other = Held {
        started: 1,
        ..held.clone()
    };
    assert!(desk.press(&other).is_err());
    desk.free(&other).unwrap();

    counter.child.kill().unwrap();
    counter.child.wait().unwrap();
    // Fechou, mas ainda guardamos o número dele, como o navegador faz com as partes dele.
    for how in [How::Freeze, How::Slow, How::Boost] {
        let closed = Held {
            how,
            ..held.clone()
        };
        desk.free(&closed)
            .unwrap_or_else(|error| panic!("{how:?}: {error}"));
    }
    println!("{:?}", desk.front());
}

/// Parar um programa trava quem espera por ele, e o jogo não é tocado: isto só existe em registro antigo.
#[test]
fn never_stops_a_program_nor_touches_the_game() {
    let counter = Counter::new();
    let program = counter.program();
    let before = desk::Windows.read(program.id, program.started).unwrap();
    for how in [How::Freeze, How::Boost] {
        let held = Held {
            how,
            ..hold(&program)
        };
        assert!(desk::Windows.press(&held).is_err());
    }
    assert_eq!(
        desk::Windows.read(program.id, program.started).unwrap(),
        before
    );
    let counted = counter.now();
    wait();
    assert_ne!(counter.now(), counted);
}

/// Quem já espera mais não pode ganhar um lugar melhor.
#[test]
fn a_program_that_waits_more_stays_there() {
    let counter = Counter::new();
    counter.set_priority(IDLE);
    let held = hold(&counter.program());
    assert_eq!(held.before.priority, Some(IDLE));
    let now = || desk::Windows.read(held.id, held.started).unwrap().priority;
    desk::Windows.press(&held).unwrap();
    assert_eq!(now(), Some(IDLE));
    desk::Windows.free(&held).unwrap();
    assert_eq!(now(), Some(IDLE));
}

/// Atualizando da 0.5.0, um programa pode ter ficado parado: quem ficou esperando solta.
#[test]
fn a_frozen_program_does_not_outlive_us() {
    let counter = Counter::new();
    let mut us = Counter::new();
    let frozen = counter.freeze();
    let data = tempfile::tempdir().unwrap();
    let record = data.path().join("vigia-segurados.json");
    std::fs::write(&record, serde_json::to_vec(&[&frozen]).unwrap()).unwrap();
    wait();
    let stopped = counter.now();

    let (parent, folder) = (us.child.id(), data.path().to_owned());
    let rescuer = std::thread::spawn(move || guard::rescue(parent, folder));
    wait();
    assert_eq!(counter.now(), stopped, "enquanto o RodaLeve vive, não mexe");
    us.child.kill().unwrap();
    us.child.wait().unwrap();
    rescuer.join().unwrap();
    wait();
    assert_ne!(counter.now(), stopped);
    assert!(!record.exists());
}
