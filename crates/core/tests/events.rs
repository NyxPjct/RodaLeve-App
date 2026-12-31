//! Os erros que o Windows registra, no formato em que ele entrega.

use rodaleve_core::{
    events::{Event, Kind, parse},
    exam::{Facts, State, examine},
    hardware::Pc,
};

/// Um evento como o `wevtutil` escreve, com o que não interessa junto.
fn event(provider: &str, id: u32, when: &str, data: &str) -> String {
    format!(
        "<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'><System>\
         <Provider Name='{provider}' Guid='{{555908d1-a6d7-4695-8e1e-26931d2012f4}}' EventSourceName='x'/>\
         <EventID Qualifiers='49152'>{id}</EventID><Version>0</Version><Level>2</Level>\
         <TimeCreated SystemTime='{when}'/><EventRecordID>7</EventRecordID>\
         <Computer>PC-DA-CASA</Computer><Security/></System>\
         <EventData>{data}</EventData></Event>\r\n"
    )
}

const WHEN: &str = "2026-12-29T22:14:05.5553441Z";

fn one(provider: &str, id: u32, data: &str) -> Vec<(Kind, Option<String>)> {
    parse(&event(provider, id, WHEN, data))
        .into_iter()
        .map(|event| (event.kind, event.what))
        .collect()
}

#[test]
fn knows_what_each_error_means() {
    for (provider, id, kind) in [
        ("Display", 4101, Kind::Card),
        ("Microsoft-Windows-Kernel-Power", 41, Kind::Power),
        ("Microsoft-Windows-WHEA-Logger", 17, Kind::Part),
        ("Microsoft-Windows-WHEA-Logger", 18, Kind::Part),
        (
            "Microsoft-Windows-WER-SystemErrorReporting",
            1001,
            Kind::BlueScreen,
        ),
        (
            "Microsoft-Windows-DriverFrameworks-UserMode",
            10110,
            Kind::Device,
        ),
    ] {
        assert_eq!(one(provider, id, "<Data>x</Data>"), [(kind, None)]);
    }
    assert!(one("Service Control Manager", 7000, "").is_empty());
    assert!(one("Microsoft-Windows-Kernel-Power", 172, "").is_empty());
}

#[test]
fn tells_which_program_crashed_and_where() {
    let old = "<Data>GTA5.exe</Data><Data>1.0.3095.0</Data><Data>65f1</Data>\
               <Data>atidxx64.dll</Data><Data>31.0</Data><Data>C:\\Users\\fulano\\GTA5.exe</Data>";
    let new = "<Data Name='AppName'>GTA5.exe</Data><Data Name='AppVersion'></Data>\
               <Data Name='AppTimeStamp'/><Data Name='ModuleName'>atidxx64.dll</Data>";
    for data in [old, new] {
        assert_eq!(
            one("Application Error", 1000, data),
            [(Kind::Crash, Some("GTA5.exe (atidxx64.dll)".into()))]
        );
    }
}

/// Quando a placa ou o USB trava sem derrubar o Windows, só fica este aviso, com um código.
#[test]
fn reads_the_quiet_reports_about_the_card_and_usb() {
    let report = |name: &str, code: &str| {
        let data = format!(
            "<Data></Data><Data>0</Data><Data>{name}</Data><Data>Not available</Data>\
             <Data>0</Data><Data>{code}</Data><Data>ffff</Data>"
        );
        one("Windows Error Reporting", 1001, &data)
    };
    assert_eq!(report("LiveKernelEvent", "141"), [(Kind::Card, None)]);
    assert_eq!(report("LiveKernelEvent", "117"), [(Kind::Card, None)]);
    assert_eq!(report("LiveKernelEvent", "144"), [(Kind::Device, None)]);
    assert!(report("LiveKernelEvent", "1a8").is_empty());
    assert!(report("APPCRASH", "GTA5.exe").is_empty());
}

#[test]
fn reads_many_and_survives_a_cut_text() {
    let text = [
        event("Display", 4101, WHEN, "<Data>amdwddmg</Data>"),
        event("Outro", 1, WHEN, ""),
        event(
            "Microsoft-Windows-Kernel-Power",
            41,
            "2026-12-28T01:00:00Z",
            "",
        ),
    ]
    .concat();
    let found = parse(&text);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].when, WHEN);
    assert_eq!(found[1].when, "2026-12-28T01:00:00Z");
    for end in (0..text.len()).filter(|at| text.is_char_boundary(*at)) {
        parse(&text[..end]);
    }
}

fn stability(events: Option<Vec<Event>>) -> (State, String, Option<String>) {
    let pc = Pc {
        ram_mb: 16_300,
        cpu: "AMD Ryzen 5 2600".into(),
        threads: 12,
        gpus: Vec::new(),
    };
    let facts = Facts {
        events,
        ..Facts::default()
    };
    let parts = examine(&pc, &facts);
    let part = parts.into_iter().find(|p| p.id == "errors").unwrap();
    (part.state, part.found, part.advice)
}

fn events(kinds: &[(Kind, Option<&str>)]) -> Option<Vec<Event>> {
    Some(
        kinds
            .iter()
            .map(|(kind, what)| Event {
                kind: *kind,
                when: WHEN.into(),
                what: what.map(str::to_owned),
            })
            .collect(),
    )
}

#[test]
fn the_exam_says_what_the_errors_point_to() {
    let (state, found, advice) = stability(events(&[]));
    assert_eq!((state, advice), (State::Good, None));
    assert!(found.contains("Nenhum"), "{found}");

    assert_eq!(stability(None).0, State::Unknown);

    let (state, found, advice) = stability(events(&[
        (Kind::Card, None),
        (Kind::Card, None),
        (Kind::Power, None),
    ]));
    assert_eq!(state, State::Bad);
    assert!(
        found.contains("a placa de vídeo parou de responder 2 vezes"),
        "{found}"
    );
    assert!(found.contains("o PC desligou de repente 1 vez"), "{found}");
    let advice = advice.unwrap();
    assert!(advice.contains("fonte"), "{advice}");
    assert!(advice.contains("ajuste de fábrica"), "{advice}");

    let crash = Some("GTA5.exe (atidxx64.dll)");
    let (state, found, _) = stability(events(&[(Kind::Crash, crash), (Kind::Crash, crash)]));
    assert_eq!(state, State::Improve);
    assert!(
        found.contains("GTA5.exe fechou com erro 2 vezes"),
        "{found}"
    );
}

/// Notebook não tem fonte por dentro nem gabinete, e abrir um para mexer em cabo pode estragar.
#[test]
fn a_laptop_that_turned_off_gets_laptop_advice() {
    let advice = |plugged_in| {
        let pc = Pc {
            ram_mb: 16_300,
            cpu: "Intel(R) Core(TM) i7-8750H".into(),
            threads: 12,
            gpus: Vec::new(),
        };
        let facts = Facts {
            events: events(&[(Kind::Power, None)]),
            plugged_in,
            ..Facts::default()
        };
        let parts = examine(&pc, &facts);
        let part = parts.into_iter().find(|p| p.id == "errors").unwrap();
        part.advice.unwrap()
    };
    let laptop = advice(Some(true));
    for word in ["calor", "carregador", "bateria"] {
        assert!(laptop.contains(word), "{laptop}");
    }
    assert!(
        !laptop.contains("gabinete") && !laptop.contains("fonte"),
        "{laptop}"
    );
    assert!(advice(None).contains("gabinete"));
}

#[test]
fn knows_when_memory_ran_out_and_when_a_game_froze() {
    let data = "<UserData><MemoryExhaustionInfo xmlns='http://x'><ProcessInfo>\
                <Process_1><Name>ArcaneMPLauncher.exe</Name><ID>9</ID></Process_1>\
                <Process_2><Name>chrome.exe</Name></Process_2></ProcessInfo></MemoryExhaustionInfo></UserData>";
    assert_eq!(
        one("Microsoft-Windows-Resource-Exhaustion-Detector", 2004, data),
        [(Kind::Memory, Some("ArcaneMPLauncher.exe".into()))]
    );
    assert_eq!(
        one("Microsoft-Windows-Resource-Exhaustion-Detector", 2004, ""),
        [(Kind::Memory, None)]
    );
    let data = "<Data>ArcaneMPLauncher.exe</Data><Data>1.0.0.0</Data><Data>1f4c</Data>";
    assert_eq!(
        one("Application Hang", 1002, data),
        [(Kind::Hang, Some("ArcaneMPLauncher.exe".into()))]
    );
}

#[test]
fn the_exam_tells_a_frozen_game_from_a_closed_one() {
    let game = Some("ArcaneMPLauncher.exe");
    let (state, found, advice) = stability(events(&[
        (Kind::Hang, game),
        (Kind::Hang, game),
        (Kind::Crash, game),
    ]));
    assert_eq!((state, advice), (State::Improve, None));
    assert!(
        found.contains("ArcaneMPLauncher.exe parou de responder 2 vezes"),
        "{found}"
    );
    assert!(
        found.contains("ArcaneMPLauncher.exe fechou com erro 1 vez"),
        "{found}"
    );

    let (state, found, advice) = stability(events(&[(Kind::Memory, game)]));
    assert_eq!(state, State::Bad);
    assert!(found.contains("a memória do PC acabou 1 vez"), "{found}");
    assert!(!found.contains("fechou"), "{found}");
    assert!(advice.unwrap().contains("memória virtual"));
}
