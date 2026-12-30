//! Examina o PC peça por peça e diz o que vale arrumar primeiro.

use crate::{
    events::{Event, Kind},
    hardware::Pc,
};
use serde::Serialize;

/// Ano, mês e dia.
pub type Date = (i32, u32, u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Driver {
    pub provider: String,
    pub date: Option<Date>,
}

/// Um pente de memória. Velocidades em MT/s; `0` quando a placa-mãe não informa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stick {
    pub mb: u32,
    pub kind: Option<&'static str>,
    pub speed: u32,
    pub configured: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub letter: char,
    pub ssd: Option<bool>,
    pub free_gb: u64,
    pub total_gb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    /// Maior taxa que a tela aceita nesta resolução.
    pub max_hz: u32,
}

/// O que foi lido do PC. Vazio ou `None`: não deu para ler.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub today: Date,
    pub driver: Option<Driver>,
    /// Encaixes da placa-mãe, com `None` nos vazios.
    pub slots: Vec<Option<Stick>>,
    pub disks: Vec<Disk>,
    pub screen: Option<Screen>,
    /// Porcentagem do processador em uso agora, sem jogo aberto.
    pub cpu_busy: Option<u32>,
    /// Porcentagem da memória em uso.
    pub ram_used: Option<u32>,
    /// Programas que mais ocupam memória, em MB.
    pub heavy: Vec<(String, u64)>,
    /// `None`: não é um notebook.
    pub plugged_in: Option<bool>,
    /// Os erros que o Windows anotou nos últimos sete dias.
    pub events: Option<Vec<Event>>,
}

/// Do que mais precisa de atenção ao que está bom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Bad,
    Improve,
    Unknown,
    Good,
}

/// Página que resolve o problema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Link {
    AmdDriver,
    NvidiaDriver,
    IntelDriver,
    ScreenSettings,
}

impl Link {
    pub fn address(self) -> &'static str {
        match self {
            Self::AmdDriver => "https://www.amd.com/en/support",
            Self::NvidiaDriver => "https://www.nvidia.com/drivers",
            Self::IntelDriver => {
                "https://www.intel.com/content/www/us/en/download-center/home.html"
            }
            Self::ScreenSettings => "ms-settings:display-advanced",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub id: &'static str,
    pub name: &'static str,
    pub state: State,
    pub found: String,
    pub advice: Option<String>,
    pub link: Option<Link>,
}

/// O pior vem primeiro.
pub fn examine(pc: &Pc, facts: &Facts) -> Vec<Part> {
    let mut parts = vec![
        errors(facts),
        disk(facts),
        gpu(pc, facts),
        memory(pc, facts),
        cpu(pc),
        screen(facts),
        programs(facts),
    ];
    parts.extend(facts.plugged_in.map(power));
    parts.sort_by_key(|part| part.state);
    parts
}

fn part(id: &'static str, name: &'static str, state: State, found: String) -> Part {
    Part {
        id,
        name,
        state,
        found,
        advice: None,
        link: None,
    }
}

fn power(plugged_in: bool) -> Part {
    let name = "Energia";
    if plugged_in {
        return part("power", name, State::Good, "Notebook na tomada.".into());
    }
    Part {
        advice: Some(
            "Jogue com o carregador ligado. Na bateria, o notebook corta a força da placa e do processador."
                .into(),
        ),
        ..part("power", name, State::Bad, "Notebook usando a bateria.".into())
    }
}

/// O que o Windows anotou quando algo deu errado. Aponta para a peça, sem adivinhar.
fn errors(facts: &Facts) -> Part {
    let name = "Erros anotados pelo Windows";
    let Some(events) = &facts.events else {
        let found = "Não consegui ler os registros do Windows.".into();
        return part("errors", name, State::Unknown, found);
    };
    let count = |kind: Kind| events.iter().filter(|event| event.kind == kind).count();
    let times = |count: usize| match count {
        1 => "1 vez".to_owned(),
        count => format!("{count} vezes"),
    };
    let mut found: Vec<String> = [
        (Kind::Card, "a placa de vídeo parou de responder"),
        (Kind::Power, "o PC desligou de repente"),
        (Kind::Part, "uma peça avisou que errou"),
        (Kind::BlueScreen, "o Windows caiu em tela azul"),
        (Kind::Device, "o programa de um aparelho caiu"),
    ]
    .into_iter()
    .filter(|(kind, _)| count(*kind) > 0)
    .map(|(kind, text)| format!("{text} {}", times(count(kind))))
    .collect();
    let serious = events
        .iter()
        .any(|event| !matches!(event.kind, Kind::Device | Kind::Crash));

    let mut crashed: Vec<(&str, usize)> = Vec::new();
    for what in events.iter().filter_map(|event| event.what.as_deref()) {
        let program = what.split(" (").next().unwrap_or(what);
        match crashed.iter_mut().find(|(known, _)| *known == program) {
            Some((_, count)) => *count += 1,
            None => crashed.push((program, 1)),
        }
    }
    crashed.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    found.extend(
        crashed
            .iter()
            .take(3)
            .map(|(program, count)| format!("{program} fechou com erro {}", times(*count))),
    );
    if found.is_empty() {
        let found = "Nenhum nos últimos 7 dias.".into();
        return part("errors", name, State::Good, found);
    }

    let mut advice = Vec::new();
    if count(Kind::Card) + count(Kind::Part) + count(Kind::BlueScreen) > 0 {
        advice.push(
            "Volte a placa de vídeo ao ajuste de fábrica, sem overclock, e confira a temperatura dela durante o jogo.",
        );
    }
    if count(Kind::Power) > 0 {
        advice.push(if facts.plugged_in.is_some() {
            "Notebook que desliga de repente pode ser calor, carregador fraco, bateria gasta ou o botão de ligar apertado. Confira nessa ordem."
        } else {
            "Desligar de repente pode ser a fonte, um cabo mal encaixado, calor ou o botão do gabinete. Confira nessa ordem."
        });
    }
    if count(Kind::Device) > 0 {
        advice.push("Ligue o aparelho direto no PC, sem extensão, e troque de entrada USB.");
    }
    Part {
        advice: (!advice.is_empty()).then(|| advice.join(" ")),
        ..part(
            "errors",
            name,
            if serious { State::Bad } else { State::Improve },
            format!("Nos últimos 7 dias: {}.", found.join("; ")),
        )
    }
}

/// Dias desde uma data fixa, pelo calendário comum.
fn days((year, month, day): Date) -> i64 {
    let shifted = i64::from(month) + 9;
    let year = i64::from(year) + shifted / 12 - 1;
    let month = shifted % 12;
    365 * year + year / 4 - year / 100 + year / 400 + (month * 306 + 5) / 10 + i64::from(day)
}

fn gpu(pc: &Pc, facts: &Facts) -> Part {
    let name = "Placa de vídeo";
    let Some(gpu) = pc.best_gpu() else {
        return part("gpu", name, State::Unknown, "Não reconheci a placa.".into());
    };
    let lower = gpu.name.to_lowercase();
    let link = if ["nvidia", "geforce", "gtx", "rtx", "quadro"]
        .iter()
        .any(|n| lower.contains(n))
    {
        Some(Link::NvidiaDriver)
    } else if ["amd", "radeon"].iter().any(|n| lower.contains(n)) {
        Some(Link::AmdDriver)
    } else if lower.contains("intel") {
        Some(Link::IntelDriver)
    } else {
        None
    };
    if lower.contains("basic display") {
        return Part {
            advice: Some(
                "Instale o driver do fabricante da placa. Sem ele, nenhum jogo roda direito."
                    .into(),
            ),
            ..part("gpu", name, State::Bad, "A placa está sem driver.".into())
        };
    }
    let memory = pc
        .vram_gb()
        .map_or(String::new(), |gb| format!(", {gb} GB"));
    let card = format!("{}{memory}", gpu.name);
    let Some(driver) = &facts.driver else {
        return Part {
            link,
            ..part(
                "gpu",
                name,
                State::Unknown,
                format!("{card}. Não consegui ler o driver."),
            )
        };
    };
    if driver.provider.to_lowercase().contains("microsoft") {
        return Part {
            advice: Some(
                "Baixe o driver do fabricante. É de graça e costuma ser o maior ganho.".into(),
            ),
            link,
            ..part(
                "gpu",
                name,
                State::Bad,
                format!("{card}, com driver genérico do Windows."),
            )
        };
    }
    let Some(date) = driver.date else {
        return Part {
            link,
            ..part(
                "gpu",
                name,
                State::Unknown,
                format!("{card}. Não sei a data do driver."),
            )
        };
    };
    let found = format!("{card}. Driver de {:02}/{}.", date.1, date.0);
    if days(facts.today) - days(date) > 365 {
        return Part {
            advice: Some(
                "O driver tem mais de um ano. Veja se há um mais novo para esta placa.".into(),
            ),
            link,
            ..part("gpu", name, State::Improve, found)
        };
    }
    if gpu.is_integrated() {
        return Part {
            advice: Some(
                "É o vídeo do processador. Uma placa de vídeo usada seria o maior salto.".into(),
            ),
            ..part("gpu", name, State::Bad, found)
        };
    }
    part("gpu", name, State::Good, found)
}

fn memory(pc: &Pc, facts: &Facts) -> Part {
    let sticks: Vec<&Stick> = facts.slots.iter().flatten().collect();
    let ram = pc.ram_gb();
    let kind = sticks
        .first()
        .and_then(|stick| stick.kind)
        .unwrap_or_default();
    let configured = sticks
        .iter()
        .map(|stick| stick.configured)
        .min()
        .unwrap_or(0);
    let mut found = format!("{ram} GB {kind}").trim_end().to_owned();
    match sticks.len() {
        0 => {}
        1 => found += " em 1 pente",
        count => found += &format!(" em {count} pentes"),
    }
    if configured > 0 {
        found += &format!(", a {configured} MHz");
    }
    found.push('.');

    let mut advice = Vec::new();
    if ram < 16 {
        advice.push("Chegar a 16 GB é o upgrade que mais tira travada de FiveM.".to_owned());
    }
    if sticks.len() == 1 {
        advice.push(
            "Com outro pente igual, a memória trabalha em dupla e o jogo trava menos.".to_owned(),
        );
    }
    // A BIOS de notebook quase nunca deixa mudar isto. Folga para arredondamentos, como 2133 e 2134.
    if facts.plugged_in.is_none()
        && let Some(stick) = sticks
            .iter()
            .find(|s| s.configured > 0 && s.speed > s.configured + 50)
    {
        advice.push(format!(
            "Ela aguenta {} MHz. Ligue o XMP (ou DOCP) na BIOS da placa-mãe.",
            stick.speed
        ));
    }
    let state = match (ram, advice.is_empty()) {
        (0..8, _) => State::Bad,
        (_, false) => State::Improve,
        _ => State::Good,
    };
    Part {
        advice: (!advice.is_empty()).then(|| advice.join(" ")),
        ..part("memory", "Memória", state, found)
    }
}

fn disk(facts: &Facts) -> Part {
    let name = "Disco";
    if facts.disks.is_empty() {
        return part(
            "disk",
            name,
            State::Unknown,
            "Não consegui ler os discos.".into(),
        );
    }
    let found: Vec<String> = facts
        .disks
        .iter()
        .map(|disk| {
            let kind = match disk.ssd {
                Some(true) => "SSD",
                Some(false) => "HD",
                None => "disco",
            };
            format!(
                "{}: {kind}, {} GB livres de {}",
                disk.letter, disk.free_gb, disk.total_gb
            )
        })
        .collect();
    let found = format!("{}.", found.join("; "));
    let system = facts.disks.iter().find(|disk| disk.letter == 'C');
    let full = facts.disks.iter().find(|disk| {
        disk.total_gb >= 32 && (disk.free_gb < 15 || disk.free_gb * 10 < disk.total_gb)
    });
    let (state, advice) = if system.is_some_and(|disk| disk.ssd == Some(false)) {
        (
            State::Bad,
            Some(
                "Um SSD é a troca mais barata que mais muda o PC. Ponha nele o Windows e os jogos."
                    .into(),
            ),
        )
    } else if let Some(disk) = full {
        (
            State::Improve,
            Some(format!(
                "Libere espaço no {}:. Disco cheio deixa tudo lento.",
                disk.letter
            )),
        )
    } else if [true, false]
        .iter()
        .all(|kind| facts.disks.iter().any(|disk| disk.ssd == Some(*kind)))
    {
        (
            State::Improve,
            Some("Deixe os jogos no SSD. No HD, o mapa demora a carregar e trava.".into()),
        )
    } else if facts.disks.iter().any(|disk| disk.ssd.is_none()) {
        (State::Unknown, None)
    } else {
        (State::Good, None)
    };
    Part {
        advice,
        ..part("disk", name, state, found)
    }
}

fn cpu(pc: &Pc) -> Part {
    let found = format!("{}, {} tarefas por vez.", pc.cpu, pc.threads);
    if pc.threads <= 4 {
        return Part {
            advice: Some(
                "Servidor cheio de FiveM pesa muito nele. Feche o navegador antes de jogar.".into(),
            ),
            ..part("cpu", "Processador", State::Improve, found)
        };
    }
    part("cpu", "Processador", State::Good, found)
}

fn screen(facts: &Facts) -> Part {
    let name = "Tela";
    let Some(screen) = &facts.screen else {
        return part(
            "screen",
            name,
            State::Unknown,
            "Não consegui ler a tela.".into(),
        );
    };
    let found = format!("{} x {}, a {} Hz.", screen.width, screen.height, screen.hz);
    if screen.max_hz > screen.hz + 2 {
        return Part {
            advice: Some(format!(
                "Ela aceita {} Hz e está em {}. Troque a taxa de atualização: o movimento fica mais liso.",
                screen.max_hz, screen.hz
            )),
            link: Some(Link::ScreenSettings),
            ..part("screen", name, State::Improve, found)
        };
    }
    part("screen", name, State::Good, found)
}

fn programs(facts: &Facts) -> Part {
    let name = "Programas abertos";
    if facts.ram_used.is_none() && facts.cpu_busy.is_none() {
        return part(
            "programs",
            name,
            State::Unknown,
            "Não consegui ler os programas.".into(),
        );
    }
    let mut found = Vec::new();
    if let Some(ram) = facts.ram_used {
        found.push(format!("{ram}% da memória em uso"));
    }
    if let Some(cpu) = facts.cpu_busy {
        found.push(format!("{cpu}% do processador"));
    }
    let mut found = format!("{}.", found.join(" e "));
    if !facts.heavy.is_empty() {
        let heavy: Vec<String> = facts
            .heavy
            .iter()
            .map(|(name, mb)| format!("{name} ({mb} MB)"))
            .collect();
        found += &format!(" Os maiores: {}.", heavy.join(", "));
    }
    if facts.ram_used.is_some_and(|used| used > 70) || facts.cpu_busy.is_some_and(|busy| busy > 25)
    {
        return Part {
            advice: Some("Feche o que não for usar antes de abrir o jogo.".into()),
            ..part("programs", name, State::Improve, found)
        };
    }
    part("programs", name, State::Good, found)
}

/// Lê os encaixes de memória da tabela SMBIOS, como o Windows a entrega.
pub fn memory_slots(raw: &[u8]) -> Vec<Option<Stick>> {
    const HEADER: usize = 8;
    const MEMORY_DEVICE: u8 = 17;
    const END: u8 = 127;
    const FLASH: u8 = 9;

    let mut slots = Vec::new();
    let mut table = raw.get(HEADER..).unwrap_or_default();
    while let [kind, length, ..] = *table {
        let Some(entry) = table
            .get(..usize::from(length))
            .filter(|entry| entry.len() >= 4)
        else {
            break;
        };
        let word = |at: usize| {
            entry
                .get(at..at + 2)
                .map_or(0, |b| u32::from(u16::from_le_bytes([b[0], b[1]])))
        };
        if kind == MEMORY_DEVICE && entry.get(0x12) != Some(&FLASH) {
            let mb = match word(0x0C) {
                0xFFFF => 0,
                // Maior que 32 GB: o tamanho fica em outro campo.
                0x7FFF => word(0x1C) | (word(0x1E) << 16),
                size if size & 0x8000 != 0 => (size & 0x7FFF) / 1024,
                size => size,
            };
            slots.push((mb > 0).then(|| Stick {
                mb,
                kind: match entry.get(0x12) {
                    Some(0x18) => Some("DDR3"),
                    Some(0x1A) => Some("DDR4"),
                    Some(0x22) => Some("DDR5"),
                    _ => None,
                },
                speed: word(0x15),
                configured: word(0x20),
            }));
        }
        if kind == END {
            break;
        }
        // Depois da parte fixa vêm textos, terminados por dois zeros.
        let texts = &table[usize::from(length)..];
        let Some(end) = texts.windows(2).position(|pair| pair == [0, 0]) else {
            break;
        };
        table = &texts[end + 2..];
    }
    slots
}
