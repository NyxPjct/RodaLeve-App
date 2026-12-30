//! O que só existe no Windows de verdade.
#![cfg(windows)]

use rodaleve_core::{
    desk::{self, Desk, Held, How, Program},
    exam, facts, guard, hardware,
    system::{Slot, System, Value, Windows},
};
use std::os::windows::io::AsRawHandle;
use windows::Win32::{
    Foundation::HANDLE,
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

fn hold(program: &Program, how: How) -> Held {
    Held {
        id: program.id,
        started: program.started,
        name: program.name.clone(),
        how,
        before: desk::Windows.read(program.id, program.started).unwrap(),
    }
}

const HIGH: u32 = 0x80;
const IDLE: u32 = 0x40;
const BELOW: u32 = 0x4000;
const ABOVE: u32 = 0x8000;

#[test]
fn slows_and_freezes_a_real_program_and_lets_it_go() {
    let mut counter = Counter::new();
    let desk = desk::Windows;
    println!("{:?}", desk.cores());
    let program = counter.program();
    assert_eq!(program.parent, std::process::id());
    assert!(program.path.to_lowercase().ends_with(".exe"));
    let read = || desk.read(program.id, program.started).unwrap();
    let before = read();
    println!("{program:?} {before:?}");

    for (how, class) in [(How::Slow, BELOW), (How::Boost, ABOVE)] {
        let held = hold(&program, how);
        desk.press(&held).unwrap();
        println!("{how:?} {:?}", read());
        assert_eq!(read().priority, Some(class));
        desk.free(&held).unwrap();
        assert_eq!(read(), before);
    }

    let frozen = hold(&program, How::Freeze);
    desk.press(&frozen).unwrap();
    wait();
    let stopped = counter.now();
    wait();
    assert_eq!(counter.now(), stopped, "parado de verdade");
    desk.free(&frozen).unwrap();
    wait();
    assert_ne!(counter.now(), stopped, "voltou a andar");

    // O mesmo número em outro programa não é tocado.
    let other = Held {
        started: 1,
        ..frozen.clone()
    };
    assert!(desk.press(&other).is_err());
    desk.free(&other).unwrap();

    counter.child.kill().unwrap();
    counter.child.wait().unwrap();
    // Fechou, mas ainda guardamos o número dele, como o navegador faz com as partes dele.
    for how in [How::Freeze, How::Slow, How::Boost] {
        let closed = Held {
            how,
            ..frozen.clone()
        };
        desk.free(&closed)
            .unwrap_or_else(|error| panic!("{how:?}: {error}"));
    }
    println!("{:?}", desk.front());
}

/// Um jogo que já se colocou acima não pode cair, e quem já espera mais não pode subir.
#[test]
fn a_program_never_ends_up_with_a_worse_deal() {
    for (priority, how) in [(HIGH, How::Boost), (IDLE, How::Slow)] {
        let counter = Counter::new();
        // SAFETY: o programa é nosso e continua aberto.
        unsafe {
            let handle = HANDLE(counter.child.as_raw_handle());
            SetPriorityClass(handle, PROCESS_CREATION_FLAGS(priority)).unwrap();
        }
        let held = hold(&counter.program(), how);
        assert_eq!(held.before.priority, Some(priority));
        let now = || desk::Windows.read(held.id, held.started).unwrap().priority;
        desk::Windows.press(&held).unwrap();
        assert_eq!(now(), Some(priority));
        desk::Windows.free(&held).unwrap();
        assert_eq!(now(), Some(priority));
    }
}

/// O RodaLeve caiu com um programa parado: quem ficou esperando solta no mesmo instante.
#[test]
fn a_frozen_program_does_not_outlive_us() {
    let counter = Counter::new();
    let mut us = Counter::new();
    let frozen = hold(&counter.program(), How::Freeze);
    let data = tempfile::tempdir().unwrap();
    let record = data.path().join("vigia-segurados.json");
    std::fs::write(&record, serde_json::to_vec(&[&frozen]).unwrap()).unwrap();
    desk::Windows.press(&frozen).unwrap();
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

/// Não é um teste sozinho: um jogo pesado, que usa o processador inteiro.
#[test]
fn burns_every_core() {
    if std::env::var_os("RODALEVE_JOGO").is_none() {
        return;
    }
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let threads = std::thread::available_parallelism().unwrap().get();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| while std::time::Instant::now() < end {});
        }
    });
}

/// Os atrasos de um programa comum que acorda a cada 5 ms.
fn delays() -> Vec<u128> {
    let nap = std::time::Duration::from_millis(5);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let mut all = Vec::new();
    while std::time::Instant::now() < end {
        let start = std::time::Instant::now();
        std::thread::sleep(nap);
        all.push(start.elapsed().saturating_sub(nap).as_millis());
    }
    all
}

fn class(of: HANDLE, class: u32) {
    // SAFETY: o programa e nosso e continua aberto.
    unsafe { SetPriorityClass(of, PROCESS_CREATION_FLAGS(class)) }.unwrap();
}

/// Processador que o programa ja gastou, em ms.
fn spent(of: HANDLE) -> u64 {
    use windows::Win32::{Foundation::FILETIME, System::Threading::GetProcessTimes};
    let [mut a, mut b, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: as estruturas vivem durante a chamada.
    unsafe { GetProcessTimes(of, &mut a, &mut b, &mut kernel, &mut user) }.unwrap();
    let n = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (n(kernel) + n(user)) / 10_000
}

#[test]
fn a_heavy_game_does_not_starve_the_devices() {
    const NORMAL: u32 = 0x20;
    // SAFETY: devolve o proprio programa.
    let me = unsafe { windows::Win32::System::Threading::GetCurrentProcess() };
    class(me, NORMAL);
    let cores = std::thread::available_parallelism().unwrap().get() as u64;
    for round in 0..5 {
        for boost in [false, true] {
            let mut game = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "burns_every_core"])
                .env("RODALEVE_JOGO", "1")
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            let handle = HANDLE(game.as_raw_handle());
            class(handle, NORMAL);
            wait();
            let look = std::time::Instant::now();
            let programs = desk::Windows.programs().unwrap();
            let look = look.elapsed().as_millis();
            let id = game.id();
            let Some(program) = programs.into_iter().find(|p| p.id == id) else {
                println!("MEDIDA rodada={round} sumiu do jogo depois de {look}ms olhando");
                let _ = game.wait();
                continue;
            };
            if boost {
                desk::Windows.press(&hold(&program, How::Boost)).unwrap();
            }
            let (start, before) = (std::time::Instant::now(), spent(handle));
            let mut all = delays();
            let took = start.elapsed().as_millis() as u64;
            let used = (spent(handle) - before) * 100 / (took * cores);
            let _ = game.kill();
            let _ = game.wait();
            wait();
            all.sort_unstable();
            println!(
                "MEDIDA rodada={round} reforco={boost} olhar={look}ms nucleos={cores} uso={used}% durou={took}ms acordou={} pior={}ms acima_de_100ms={}",
                all.len(),
                all.last().unwrap(),
                all.iter().filter(|ms| **ms > 100).count()
            );
        }
    }
}
