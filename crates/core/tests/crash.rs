//! As quedas que os jogos da Unreal gravam na própria pasta, no formato em que eles gravam.

use rodaleve_core::{
    crash::{Cause, Crash, recent},
    exam::{Facts, Part, State, examine},
    games::{Folders, GameId},
    hardware::{Gpu, Pc},
};
use std::{fs, path::Path};

/// 31/12/2026, ao meio-dia, em milissegundos.
const NOW: u64 = 1_798_718_400_000;
const HOUR: u64 = 3_600_000;
const GB: u64 = 1024 * 1024 * 1024;

fn folders(root: &Path) -> Folders {
    Folders {
        local: root.join("Local"),
        roaming: root.join("Roaming"),
        documents: root.join("Documents"),
    }
}

/// O texto que o jogo grava, com o que é da pessoa no meio.
fn context(when: u64, kind: &str, message: &str, more: &str) -> String {
    let ticks = (when + 62_135_596_800_000) * 10_000;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<FGenericCrashContext>\r\n<RuntimeProperties>\r\n\
         <CrashVersion>3</CrashVersion>\r\n<UserName>fulano</UserName>\r\n<LoginId>abc123</LoginId>\r\n\
         <CrashType>{kind}</CrashType>\r\n<ErrorMessage>{message}</ErrorMessage>\r\n\
         <SecondsSinceStart>2495</SecondsSinceStart>\r\n<TimeOfCrash>{ticks}</TimeOfCrash>\r\n{more}\
         </RuntimeProperties>\r\n</FGenericCrashContext>"
    )
}

fn write(root: &Path, saved: &str, name: &str, bytes: impl AsRef<[u8]>) {
    let folder = root.join("Local").join(saved).join("Crashes").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("CrashContext.runtime-xml"), bytes).unwrap();
}
const ARCANE: &str = "Hogwarts Legacy/ArcaneMP/Saved";

fn cause(kind: &str, message: &str, more: &str) -> Cause {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        ARCANE,
        "a",
        context(NOW - HOUR, kind, message, more),
    );
    let found = recent(&[GameId::ArcaneMp], &folders(dir.path()), NOW);
    assert_eq!(found.len(), 1);
    found[0].cause
}

#[test]
fn reads_only_what_explains_the_crash() {
    let dir = tempfile::tempdir().unwrap();
    let more = format!(
        "<MemoryStats.TotalPhysical>{}</MemoryStats.TotalPhysical>\r\n\
         <MemoryStats.AvailablePhysical>{}</MemoryStats.AvailablePhysical>\r\n\
         <MemoryStats.bIsOOM>1</MemoryStats.bIsOOM>\r\n\
         <RHI.AdapterName>Radeon RX 580 Series</RHI.AdapterName>\r\n",
        16 * GB,
        GB / 2
    );
    let text = context(NOW - HOUR, "Crash", r"C:\Users\fulano\x", &more);
    write(dir.path(), ARCANE, "UE4CC-1", &text);
    let found = recent(&[GameId::ArcaneMp], &folders(dir.path()), NOW);
    assert_eq!(
        found,
        [Crash {
            game: "ArcaneMP".into(),
            when: NOW - HOUR,
            cause: Cause::Memory,
            minutes: Some(41),
            card: Some("Radeon RX 580 Series".into()),
            free_mb: Some(512),
            total_mb: Some(16 * 1024),
        }]
    );
    let sent = serde_json::to_string(&found).unwrap();
    assert!(
        !sent.contains("fulano") && !sent.contains("abc123"),
        "{sent}"
    );
}

#[test]
fn tells_the_causes_apart() {
    for (kind, message, expected) in [
        (
            "GPUCrash",
            "present failed with error DXGI_ERROR_DEVICE_REMOVED",
            Cause::Card,
        ),
        (
            "Crash",
            "Unreal Engine is exiting due to D3D device being lost.",
            Cause::Card,
        ),
        (
            "GPUCrash",
            "Out of video memory trying to allocate a rendering resource",
            Cause::VideoMemory,
        ),
        (
            "Crash",
            "Ran out of memory allocating 65536 bytes",
            Cause::Memory,
        ),
        (
            "GPUCrash",
            "CreateCommittedResource failed with error E_OUTOFMEMORY",
            Cause::Memory,
        ),
        (
            "Crash",
            "Unhandled Exception: EXCEPTION_ACCESS_VIOLATION",
            Cause::Other,
        ),
    ] {
        assert_eq!(cause(kind, message, ""), expected, "{message}");
    }
    let calm = "<MemoryStats.bIsOOM>0</MemoryStats.bIsOOM>";
    assert_eq!(cause("Crash", "Unhandled exception", calm), Cause::Other);
}

#[test]
fn keeps_the_last_seven_days_of_every_game_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let save = |saved: &str, name: &str, hours: u64| {
        let text = context(NOW - hours * HOUR, "Crash", "x", "");
        write(dir.path(), saved, name, text);
    };
    save(ARCANE, "velha", 8 * 24);
    save(ARCANE, "ontem", 24);
    save(ARCANE, "agora", 1);
    save("Pal/Saved", "a", 5);
    save("Hogwarts Legacy/Saved", "a", 30);
    let games = [
        GameId::FiveM,
        GameId::Hogwarts,
        GameId::ArcaneMp,
        GameId::Unreal("Pal".into()),
    ];
    let found: Vec<_> = recent(&games, &folders(dir.path()), NOW)
        .into_iter()
        .map(|crash| (crash.game, (NOW - crash.when) / HOUR))
        .collect();
    assert_eq!(
        found,
        [
            ("ArcaneMP".to_owned(), 1),
            ("Palworld".into(), 5),
            ("ArcaneMP".into(), 24),
            ("Hogwarts Legacy".into(), 30)
        ]
    );
}

/// O jogo pode cair no meio da gravação, e com nome acentuado ele grava em outro formato.
#[test]
fn survives_cut_and_wide_files() {
    let text = context(NOW - HOUR, "GPUCrash", "DXGI_ERROR_DEVICE_HUNG José", "");
    let wide: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), ARCANE, "a", wide);
    let found = recent(&[GameId::ArcaneMp], &folders(dir.path()), NOW);
    assert_eq!((found[0].cause, found[0].minutes), (Cause::Card, Some(41)));

    let bytes = text.as_bytes();
    for end in 0..bytes.len() {
        write(dir.path(), ARCANE, "a", &bytes[..end]);
        recent(&[GameId::ArcaneMp], &folders(dir.path()), NOW);
    }
    assert!(recent(&[GameId::ArcaneMp], &folders(&dir.path().join("nada")), NOW).is_empty());
}

fn crash(cause: Cause, card: &str) -> Crash {
    Crash {
        game: "ArcaneMP".into(),
        when: NOW - HOUR,
        cause,
        minutes: Some(41),
        card: Some(card.into()),
        free_mb: Some(300),
        total_mb: Some(16_300),
    }
}
fn exam(crashes: Vec<Crash>) -> Option<Part> {
    let gpu = |name: &str, vram_mb| Gpu {
        name: name.into(),
        vram_mb,
    };
    let pc = Pc {
        ram_mb: 16_300,
        cpu: "Intel(R) Core(TM) i7-8750H".into(),
        threads: 12,
        gpus: vec![
            gpu("Intel(R) UHD Graphics 630", 128),
            gpu("Radeon RX 580 Series", 8_100),
        ],
    };
    let facts = Facts {
        crashes,
        ..Facts::default()
    };
    examine(&pc, &facts)
        .into_iter()
        .find(|part| part.id == "crashes")
}

#[test]
fn the_exam_explains_the_last_crash() {
    assert!(exam(Vec::new()).is_none());

    let strong = "Radeon RX 580 Series";
    let part = exam(vec![
        crash(Cause::Memory, strong),
        crash(Cause::Memory, strong),
    ])
    .unwrap();
    assert_eq!(part.state, State::Bad);
    for text in [
        "ArcaneMP caiu 2 vezes",
        "41 min",
        "faltou memória",
        "0,3 GB",
    ] {
        assert!(part.found.contains(text), "{}", part.found);
    }
    let advice = part.advice.unwrap();
    assert!(
        advice.contains("Feche") && advice.contains("multidão"),
        "{advice}"
    );
    assert!(!advice.contains("mais fraca"), "{advice}");

    let part = exam(vec![crash(Cause::Card, "Intel(R) UHD Graphics 630")]).unwrap();
    let advice = part.advice.unwrap();
    for text in ["ajuste de fábrica", "geração de quadros", "mais fraca"] {
        assert!(advice.contains(text), "{advice}");
    }

    let part = exam(vec![crash(Cause::Other, strong)]).unwrap();
    assert!(part.found.contains("não disse o motivo"), "{}", part.found);
}
