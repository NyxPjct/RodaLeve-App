use rodaleve_core::{
    exam::{
        Disk, Driver, Facts, Link, PageFile, Part, Screen, State, Stick, examine, memory_slots,
    },
    hardware::{Gpu, Pc},
};

fn rx580() -> Pc {
    Pc {
        ram_mb: 16_300,
        cpu: "AMD Ryzen 5 2600".into(),
        threads: 12,
        gpus: vec![Gpu {
            name: "Radeon RX 580 Series".into(),
            vram_mb: 8_100,
        }],
    }
}
fn stick(speed: u32, configured: u32) -> Option<Stick> {
    Some(Stick {
        mb: 8192,
        kind: Some("DDR4"),
        speed,
        configured,
    })
}
/// Um PC sem nada a corrigir, em 28/12/2026.
fn healthy() -> Facts {
    Facts {
        today: (2026, 12, 28),
        driver: Some(Driver {
            provider: "Advanced Micro Devices, Inc.".into(),
            date: Some((2026, 12, 2)),
        }),
        slots: vec![stick(3200, 3200), None, stick(3200, 3200), None],
        disks: vec![Disk {
            letter: 'C',
            ssd: Some(true),
            free_gb: 200,
            total_gb: 480,
        }],
        screen: Some(Screen {
            width: 1920,
            height: 1080,
            hz: 144,
            max_hz: 144,
        }),
        cpu_busy: Some(4),
        ram_used: Some(35),
        heavy: vec![("chrome".into(), 900)],
        plugged_in: None,
        events: Some(Vec::new()),
        page_file: Some(PageFile::Auto),
        crashes: Vec::new(),
    }
}
fn part(pc: &Pc, facts: &Facts, id: &str) -> Part {
    examine(pc, facts).into_iter().find(|p| p.id == id).unwrap()
}

#[test]
fn healthy_pc_has_nothing_to_fix() {
    let parts = examine(&rx580(), &healthy());
    assert_eq!(parts.len(), 7);
    for part in parts {
        assert_eq!(part.state, State::Good, "{part:?}");
        assert_eq!(part.advice, None, "{part:?}");
    }
}

#[test]
fn old_and_generic_drivers() {
    let mut facts = healthy();
    facts.driver.as_mut().unwrap().date = Some((2022, 6, 21));
    let gpu = part(&rx580(), &facts, "gpu");
    assert_eq!(
        (gpu.state, gpu.link),
        (State::Improve, Some(Link::AmdDriver))
    );
    assert!(gpu.found.contains("2022"), "{gpu:?}");

    facts.driver.as_mut().unwrap().provider = "Microsoft".into();
    let gpu = part(&rx580(), &facts, "gpu");
    assert_eq!(gpu.state, State::Bad);
    assert!(gpu.found.contains("genérico"), "{gpu:?}");
}

#[test]
fn basic_display_adapter_means_no_driver() {
    let mut pc = rx580();
    pc.gpus = vec![Gpu {
        name: "Microsoft Basic Display Adapter".into(),
        vram_mb: 0,
    }];
    let gpu = part(&pc, &healthy(), "gpu");
    assert_eq!(gpu.state, State::Bad);
    assert!(gpu.found.contains("sem driver"), "{gpu:?}");
}

#[test]
fn single_stick_and_slow_memory() {
    let mut facts = healthy();
    facts.slots = vec![stick(3200, 3200), None];
    let memory = part(&rx580(), &facts, "memory");
    assert_eq!(memory.state, State::Improve);
    assert!(
        memory.advice.unwrap().contains("outro pente"),
        "um pente só"
    );

    facts.slots = vec![stick(3200, 2133), stick(3200, 2133)];
    let memory = part(&rx580(), &facts, "memory");
    assert_eq!(memory.state, State::Improve);
    assert!(memory.advice.unwrap().contains("XMP"));

    // A BIOS de notebook quase nunca tem isso. Não adianta mandar a pessoa procurar.
    facts.plugged_in = Some(true);
    let memory = part(&rx580(), &facts, "memory");
    assert_eq!((memory.state, memory.advice), (State::Good, None));

    let mut pc = rx580();
    pc.ram_mb = 8_100;
    assert_eq!(part(&pc, &healthy(), "memory").state, State::Improve);
}

#[test]
fn hard_disk_is_the_first_thing_to_change() {
    let mut facts = healthy();
    facts.disks = vec![Disk {
        letter: 'C',
        ssd: Some(false),
        free_gb: 300,
        total_gb: 930,
    }];
    let disk = part(&rx580(), &facts, "disk");
    assert_eq!(disk.state, State::Bad);
    assert!(disk.advice.unwrap().contains("SSD"));
    assert_eq!(
        examine(&rx580(), &facts)[0].id,
        "disk",
        "o pior vem primeiro"
    );

    facts.disks = vec![Disk {
        letter: 'C',
        ssd: Some(true),
        free_gb: 6,
        total_gb: 240,
    }];
    let disk = part(&rx580(), &facts, "disk");
    assert_eq!(disk.state, State::Improve);
    assert!(disk.found.contains("6 GB livres"), "{disk:?}");
}

/// Não manda pôr o jogo em um SSD que talvez não exista.
#[test]
fn only_points_to_an_ssd_that_is_there() {
    let mut facts = healthy();
    let disk = |letter, ssd| Disk {
        letter,
        ssd,
        free_gb: 300,
        total_gb: 930,
    };
    facts.disks = vec![disk('C', Some(true)), disk('D', Some(false))];
    assert!(
        part(&rx580(), &facts, "disk")
            .advice
            .unwrap()
            .contains("Deixe os jogos no SSD")
    );
    facts.disks = vec![disk('C', None), disk('D', Some(false))];
    let unsure = part(&rx580(), &facts, "disk");
    assert_eq!((unsure.state, unsure.advice), (State::Unknown, None));
}

#[test]
fn screen_below_what_it_can_do() {
    let mut facts = healthy();
    facts.screen.as_mut().unwrap().hz = 60;
    let screen = part(&rx580(), &facts, "screen");
    assert_eq!(
        (screen.state, screen.link),
        (State::Improve, Some(Link::ScreenSettings))
    );
    assert!(screen.advice.unwrap().contains("144"));
    // 59 e 60 Hz são o mesmo ajuste com nomes diferentes.
    facts.screen = Some(Screen {
        width: 1920,
        height: 1080,
        hz: 59,
        max_hz: 60,
    });
    assert_eq!(part(&rx580(), &facts, "screen").state, State::Good);
}

#[test]
fn programs_eating_the_pc() {
    let mut facts = healthy();
    facts.ram_used = Some(82);
    let programs = part(&rx580(), &facts, "programs");
    assert_eq!(programs.state, State::Improve);
    assert!(programs.found.contains("chrome (900 MB)"), "{programs:?}");
    let mut facts = healthy();
    facts.cpu_busy = Some(45);
    assert_eq!(part(&rx580(), &facts, "programs").state, State::Improve);
}

#[test]
fn what_could_not_be_read_is_unknown_not_good() {
    let facts = Facts {
        today: (2026, 12, 28),
        ..Facts::default()
    };
    for id in ["disk", "screen", "programs"] {
        assert_eq!(part(&rx580(), &facts, id).state, State::Unknown, "{id}");
    }
    let gpu = part(&rx580(), &facts, "gpu");
    assert_eq!(gpu.state, State::Unknown);
}

/// Tabela que a placa-mãe entrega: dois pentes, um encaixe vazio e um chip que não é memória.
#[test]
fn reads_memory_slots_from_the_board() {
    let mut table = vec![0u8, 3, 2, 0, 0, 0, 0, 0];
    let mut device = |size: u16, kind: u8, speed: u16, configured: u16| {
        let mut entry = vec![0u8; 0x22];
        (entry[0], entry[1]) = (17, 0x22);
        entry[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
        entry[0x12] = kind;
        entry[0x15..0x17].copy_from_slice(&speed.to_le_bytes());
        entry[0x20..0x22].copy_from_slice(&configured.to_le_bytes());
        table.extend(entry);
        table.extend(b"DIMM_A1\0Fabricante\0\0");
    };
    device(8192, 0x1A, 3200, 2133);
    device(0, 0x02, 0, 0);
    device(8192, 0x1A, 3200, 2133);
    device(16, 0x09, 0, 0);
    table.extend([127, 4, 0, 0, 0, 0]);
    let slots = memory_slots(&table);
    assert_eq!(slots, vec![stick(3200, 2133), None, stick(3200, 2133)]);
    // Tabela cortada não pode derrubar o programa.
    for end in 0..table.len() {
        memory_slots(&table[..end]);
    }
}

/// Na bateria, o notebook segura a placa e o processador, e nenhum ajuste compensa isso.
#[test]
fn a_laptop_should_play_plugged_in() {
    let on = |plugged_in| Facts {
        plugged_in: Some(plugged_in),
        ..healthy()
    };
    let battery = part(&rx580(), &on(false), "power");
    assert_eq!(battery.state, State::Bad);
    assert!(battery.advice.unwrap().contains("carregador"));
    assert_eq!(part(&rx580(), &on(true), "power").state, State::Good);
}

/// Muito guia de "PC gamer" manda desligar, e aí o jogo fecha quando a memória acaba.
#[test]
fn virtual_memory_turned_off_or_too_small_is_a_problem() {
    let read = |lines: &[&str]| {
        PageFile::read(
            &lines
                .iter()
                .map(|&line| line.to_owned())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(read(&[r"?:\pagefile.sys"]), PageFile::Auto);
    assert_eq!(read(&[r"C:\pagefile.sys 0 0"]), PageFile::Auto);
    assert_eq!(read(&[r"C:\pagefile.sys"]), PageFile::Auto);
    assert_eq!(read(&[]), PageFile::Off);
    assert_eq!(read(&[""]), PageFile::Off);
    assert_eq!(
        read(&[r"C:\pagefile.sys 1024 4096", r"D:\pagefile.sys 512 2048"]),
        PageFile::UpTo(6144)
    );

    let memory = |page_file| {
        let mut facts = healthy();
        facts.page_file = page_file;
        part(&rx580(), &facts, "memory")
    };
    assert_eq!(memory(None).state, State::Good);
    let off = memory(Some(PageFile::Off));
    assert_eq!(off.state, State::Bad);
    assert!(off.found.contains("virtual desligada"), "{off:?}");
    assert!(off.advice.unwrap().contains("Gerenciar automaticamente"));
    let small = memory(Some(PageFile::UpTo(4096)));
    assert_eq!(small.state, State::Improve);
    assert!(small.found.contains("virtual limitada a 4 GB"), "{small:?}");
    assert_eq!(memory(Some(PageFile::UpTo(32_768))).state, State::Good);
}
