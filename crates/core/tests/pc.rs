use rodaleve_core::{
    games::{GameId, Level},
    hardware::{Gpu, Pc},
    verdict::{Rating, judge},
};

fn pc(ram_mb: u64, gpu: &str, vram_mb: u64) -> Pc {
    Pc {
        ram_mb,
        cpu: "Intel(R) Core(TM) i3-4170".into(),
        threads: 4,
        gpus: vec![Gpu {
            name: gpu.into(),
            vram_mb,
        }],
    }
}

#[test]
fn strong_pc_runs_everything_with_the_lightest_touch() {
    let pc = pc(16_300, "NVIDIA GeForce RTX 3060", 12_100);
    for game in GameId::KNOWN {
        let verdict = judge(&game, &pc);
        assert_eq!(
            (verdict.rating, verdict.level),
            (Rating::Good, Level::Light)
        );
    }
}

#[test]
fn weak_pc_gets_fivem_but_not_hogwarts() {
    let pc = pc(8_080, "NVIDIA GeForce GTX 750 Ti", 2_000);
    let fivem = judge(&GameId::FiveM, &pc);
    assert_eq!((fivem.rating, fivem.level), (Rating::Fair, Level::Lighter));
    assert!(
        fivem.reasons.iter().any(|r| r.contains("8 GB de memória")),
        "{:?}",
        fivem.reasons
    );
    let hogwarts = judge(&GameId::Hogwarts, &pc);
    assert_eq!(
        (hogwarts.rating, hogwarts.level),
        (Rating::Poor, Level::Lightest)
    );
}

#[test]
fn far_below_the_minimum_probably_wont_open() {
    let pc = pc(3_900, "NVIDIA GeForce GT 710", 1_000);
    assert_eq!(judge(&GameId::Hogwarts, &pc).rating, Rating::Unlikely);
    assert_eq!(judge(&GameId::FiveM, &pc).rating, Rating::Poor);
}

#[test]
fn integrated_video_is_not_judged_by_reserved_memory() {
    let pc = pc(16_000, "Intel(R) UHD Graphics 620", 128);
    let fivem = judge(&GameId::FiveM, &pc);
    assert_eq!((fivem.rating, fivem.level), (Rating::Poor, Level::Lightest));
    assert!(fivem.reasons.iter().any(|r| r.contains("vídeo integrado")));
    assert_eq!(judge(&GameId::Hogwarts, &pc).rating, Rating::Unlikely);
}

#[test]
fn old_cards_with_lots_of_memory_are_still_weak() {
    let pc = pc(16_000, "NVIDIA GeForce GT 730", 4_000);
    assert_eq!(judge(&GameId::FiveM, &pc).rating, Rating::Poor);
}

#[test]
fn unknown_card_is_admitted() {
    let mut pc = pc(16_000, "", 0);
    pc.gpus.clear();
    let verdict = judge(&GameId::FiveM, &pc);
    assert_eq!(verdict.rating, Rating::Unknown);
    assert_eq!(verdict.level, Level::Lighter);
}

#[test]
fn notebook_with_two_cards_uses_the_stronger() {
    let mut pc = pc(16_000, "Intel(R) UHD Graphics 630", 128);
    pc.gpus.push(Gpu {
        name: "NVIDIA GeForce GTX 1650".into(),
        vram_mb: 3_960,
    });
    pc.gpus.push(Gpu {
        name: "Microsoft Basic Render Driver".into(),
        vram_mb: 0,
    });
    assert_eq!(pc.best_gpu().unwrap().name, "NVIDIA GeForce GTX 1650");
    assert_eq!(pc.vram_gb(), Some(4));
    assert_eq!(judge(&GameId::FiveM, &pc).rating, Rating::Good);
}

#[test]
fn very_old_processor_holds_back_a_good_card() {
    let mut pc = pc(16_000, "NVIDIA GeForce GTX 1060 6GB", 6_100);
    pc.threads = 2;
    assert_eq!(judge(&GameId::FiveM, &pc).rating, Rating::Poor);
}

#[test]
fn memory_alone_does_not_make_a_card_fast() {
    for card in ["Radeon RX 580 Series", "AMD Radeon R9 390 Series"] {
        let verdict = judge(&GameId::Hogwarts, &pc(16_300, card, 8_100));
        assert_eq!(verdict.rating, Rating::Fair, "{card}");
        assert!(
            verdict
                .reasons
                .iter()
                .any(|r| r.contains("abaixo da recomendada"))
        );
        assert_eq!(
            judge(&GameId::FiveM, &pc(16_300, card, 8_100)).rating,
            Rating::Good
        );
    }
}

#[test]
fn good_cards_from_old_families_are_not_called_basic() {
    for card in ["AMD Radeon HD 7800 Series", "AMD Radeon R7 370 Series"] {
        assert_eq!(
            judge(&GameId::GtaV, &pc(8_100, card, 2_000)).rating,
            Rating::Good,
            "{card}"
        );
    }
    for card in ["AMD Radeon HD 5450", "AMD Radeon R7 240"] {
        assert_eq!(
            judge(&GameId::GtaV, &pc(8_100, card, 2_000)).rating,
            Rating::Poor,
            "{card}"
        );
    }
}

/// Só com uma placa fraca e outra forte existe o que escolher.
#[test]
fn knows_when_there_are_two_gpus() {
    let two = |gpus: &[(&str, u64)]| {
        Pc {
            ram_mb: 16_000,
            cpu: String::new(),
            threads: 12,
            gpus: gpus
                .iter()
                .map(|(name, vram_mb)| Gpu {
                    name: (*name).into(),
                    vram_mb: *vram_mb,
                })
                .collect(),
        }
        .has_two_gpus()
    };
    let weak = ("AMD Radeon(TM) Graphics", 512);
    let strong = ("NVIDIA GeForce GTX 1650", 3_900);
    assert!(two(&[weak, strong]));
    assert!(!two(&[weak]));
    assert!(!two(&[strong]));
    assert!(!two(&[strong, ("Microsoft Basic Render Driver", 0)]));
}
