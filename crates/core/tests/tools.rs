use rodaleve_core::{
    fps::{self, FpsError},
    games::{GameId, Level},
    process, upscale,
};
use std::fs;

#[test]
fn reads_every_presentmon_format() {
    for csv in [
        include_str!("dados/presentmon.csv"),
        include_str!("dados/presentmon_v1.csv"),
        include_str!("dados/presentmon_v2.csv"),
    ] {
        let fps = fps::read_csv(csv, 5).unwrap();
        assert!(fps.average > 1.0 && fps.average < 500.0, "{fps:?}");
        assert!(fps.worst <= fps.average, "{fps:?}");
    }
}

#[test]
fn average_and_worst_moments() {
    // 99 quadros de 10 ms e um engasgo de 100 ms, mais a janela do sobreposto do jogo.
    let mut csv = "\u{feff}Application,SwapChainAddress,MsBetweenPresents\n".to_owned();
    csv += &"jogo.exe,0x1,10.0\n".repeat(99);
    csv += "jogo.exe,0x1,100.0\n";
    csv += &"jogo.exe,0x2,1.0\n".repeat(20);
    let fps = fps::read_csv(&csv, 30).unwrap();
    assert!((fps.average - 91.74).abs() < 0.01, "{fps:?}");
    assert!((fps.worst - 10.0).abs() < 0.01, "{fps:?}");
}

#[test]
fn too_few_frames_is_an_error_not_a_number() {
    let header = "Application,SwapChainAddress,MsBetweenPresents\n";
    for csv in [
        "",
        header,
        "a,b\n1,2\n",
        &format!("{header}jogo.exe,0x1,16.6\n"),
    ] {
        assert!(
            matches!(fps::read_csv(csv, 30), Err(FpsError::NoFrames)),
            "{csv:?}"
        );
    }
}

#[test]
fn compares_before_and_after() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("medidas.json");
    let mut log = fps::Log::load(&path).unwrap();
    let sample = |average| fps::Fps {
        average,
        worst: average / 2.0,
    };
    log.add(GameId::FiveM, None, sample(30.0));
    assert_eq!(log.gain(GameId::FiveM), None);
    log.add(GameId::FiveM, Some(Level::Lightest), sample(45.0));
    log.save(&path).unwrap();
    let log = fps::Log::load(&path).unwrap();
    assert_eq!(log.gain(GameId::FiveM), Some(50));
    assert_eq!(log.gain(GameId::GtaV), None);
}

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
    let found = process::find(&["nao-existe.exe", &name]).unwrap();
    assert!(found.iter().any(|p| p.id == std::process::id()));
    assert!(process::find(&["nao-existe.exe"]).unwrap().is_empty());
}

#[test]
fn magpie_starts_configured_and_keeps_the_persons_changes() {
    let dir = tempfile::tempdir().unwrap();
    upscale::prepare(dir.path()).unwrap();
    let path = dir.path().join("config/config.json");
    let config: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        config["scalingModes"][0]["effects"][0]["name"],
        "FSR\\FSR_EASU"
    );
    assert_eq!(config["scalingModes"][0]["effects"][0]["scalingType"], 1);
    assert_eq!(config["profiles"][0]["scalingMode"], 0);
    assert_eq!(
        config["shortcuts"]["scale"],
        0x400 | 0x800 | u32::from(b'A')
    );
    assert_eq!(config["autoCheckForUpdates"], false);
    fs::write(&path, "{\"theme\":1}").unwrap();
    upscale::prepare(dir.path()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{\"theme\":1}");
}

#[test]
fn measuring_command_survives_spaces_in_the_folder() {
    let command = fps::arguments(
        &["Jogo Um.exe".into()],
        std::path::Path::new("C:/Users/Ana Lu/medida.csv"),
    );
    assert!(command.starts_with(
        "--process_name \"Jogo Um.exe\" --output_file \"C:/Users/Ana Lu/medida.csv\" --delay 15 --timed 30"
    ));
}

/// O Hogwarts Legacy tem um iniciador com o mesmo nome do jogo.
#[test]
fn programs_with_the_same_name_are_kept_apart() {
    let mut csv = "Application,ProcessID,SwapChainAddress,MsBetweenPresents\n".to_owned();
    csv += &"HogwartsLegacy.exe,1,0x1,500.0\n".repeat(10);
    csv += &"HogwartsLegacy.exe,2,0x1,20.0\n".repeat(100);
    let fps = fps::read_csv(&csv, 60).unwrap();
    assert!((fps.average - 50.0).abs() < 0.01, "{fps:?}");
}

#[test]
fn leaving_the_game_during_the_measure_is_noticed() {
    let mut csv = "Application,SwapChainAddress,MsBetweenPresents\n".to_owned();
    csv += &"jogo.exe,0x1,16.0\n".repeat(1200);
    csv += "jogo.exe,0x1,10000.0\n";
    assert!(matches!(fps::read_csv(&csv, 60), Err(FpsError::Paused)));
}
