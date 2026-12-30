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
        limit: None,
    };
    log.add(GameId::FiveM, None, sample(30.0));
    assert_eq!(log.gain(&GameId::FiveM), None);
    log.add(GameId::FiveM, Some(Level::Lightest), sample(45.0));
    log.save(&path).unwrap();
    let log = fps::Log::load(&path).unwrap();
    assert_eq!(log.gain(&GameId::FiveM), Some(50));
    assert_eq!(log.gain(&GameId::GtaV), None);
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
    let found = process::find(&["nao-existe.exe".into(), name.clone()]).unwrap();
    assert!(found.iter().any(|p| p.id == std::process::id()));
    assert!(
        process::find(&["nao-existe.exe".into()])
            .unwrap()
            .is_empty()
    );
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

#[test]
fn finds_who_is_holding_the_fps_back() {
    use fps::Limit;
    let run = |frame: f64, cpu: f64, gpu: f64| {
        let mut csv = "Application,SwapChainAddress,MsBetweenPresents,MsBetweenAppStart,MsCPUBusy,MsGPUBusy\n".to_owned();
        csv += &format!("jogo.exe,0x1,{frame},{frame},{cpu},{gpu}\n").repeat(300);
        fps::read_csv(&csv, 60).unwrap().limit
    };
    assert_eq!(run(25.0, 8.0, 24.6), Some(Limit::Gpu));
    assert_eq!(run(22.0, 21.8, 12.0), Some(Limit::Cpu));
    // 60 cravados com a placa folgada: é um limite de FPS, e não falta de força.
    assert_eq!(run(16.67, 16.5, 7.0), Some(Limit::Cap));
    assert_eq!(run(13.0, 5.0, 6.0), Some(Limit::Cap));
    // Placa no talo a 60 continua sendo a placa.
    assert_eq!(run(16.67, 9.0, 16.4), Some(Limit::Gpu));
}

#[test]
fn old_measures_without_the_culprit_still_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("medidas.json");
    fs::write(
        &path,
        r#"{"fivem":{"without":{"average":30.0,"worst":12.0},"with":null,"level":null}}"#,
    )
    .unwrap();
    let fps = fps::Log::load(&path)
        .unwrap()
        .get(&GameId::FiveM)
        .without
        .unwrap();
    assert_eq!((fps.average, fps.limit), (30.0, None));
}

/// O medidor escreve NA em quadros que não conseguiu acompanhar.
#[test]
fn a_few_unknown_frames_do_not_hide_the_culprit() {
    let mut csv =
        "Application,SwapChainAddress,FrameTime,CPUBusy,GPUBusy\njogo.exe,0x1,25.0,NA,NA\n"
            .to_owned();
    csv += &"jogo.exe,0x1,25.0,8.0,24.6\n".repeat(200);
    assert_eq!(
        fps::read_csv(&csv, 60).unwrap().limit,
        Some(fps::Limit::Gpu)
    );
    let unknown = "Application,SwapChainAddress,FrameTime,CPUBusy,GPUBusy\n".to_owned()
        + &"jogo.exe,0x1,25.0,NA,NA\n".repeat(200);
    assert_eq!(fps::read_csv(&unknown, 60).unwrap().limit, None);
}
