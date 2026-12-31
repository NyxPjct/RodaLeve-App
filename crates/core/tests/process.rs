use rodaleve_core::process;

#[test]
fn process_patterns() {
    let matches = |name| process::matches("FiveM_*_GTAProcess.exe", name);
    assert!(matches("FiveM_b3258_GTAProcess.exe"));
    assert!(matches("fivem_B3258_gtaprocess.EXE"));
    assert!(!matches("FiveM.exe"));
    assert!(!matches("FiveM_GTAProcess.exe"));
    assert!(process::matches("GTA5.exe", "gta5.exe"));
    assert!(!process::matches("GTA5.exe", "GTA5.exe.bak"));
}

#[test]
fn finds_a_running_program_and_only_it() {
    let me = std::env::current_exe().unwrap();
    // O Linux guarda só as 15 primeiras letras do nome.
    let limit = if cfg!(windows) { usize::MAX } else { 15 };
    let name = me.file_name().unwrap().to_string_lossy();
    let name: String = name.chars().take(limit).collect();
    let found = process::find(&["nao-existe.exe".into(), name.clone()]).unwrap();
    assert!(found.iter().any(|p| p.id == std::process::id()));
    assert!(
        process::find(&["nao-existe.exe".into()])
            .unwrap()
            .is_empty()
    );
}
