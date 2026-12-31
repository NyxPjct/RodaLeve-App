//! Os erros que o próprio Windows anotou: placa que parou de responder, PC que desligou de repente, peça
//! com defeito. É o que diz se um travamento veio do jogo ou da máquina.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A placa de vídeo parou de responder, e o Windows reiniciou o driver dela.
    Card,
    /// O PC desligou sem se despedir.
    Power,
    /// O processador, a memória ou uma placa avisou que errou.
    Part,
    BlueScreen,
    /// O programa de um aparelho caiu.
    Device,
    /// Um programa fechou com erro.
    Crash,
    /// Um programa parou de responder.
    Hang,
    /// A memória do PC acabou.
    Memory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Event {
    pub kind: Kind,
    /// Quando, no horário universal, como o Windows escreve.
    pub when: String,
    /// O programa e, entre parênteses, a parte dele que falhou. Se a memória acabou, quem mais ocupava.
    pub what: Option<String>,
}

/// O texto entre `start` e `end`, sem eles.
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &text[text.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

/// O que um evento tem a dizer, na ordem em que ele diz.
fn values(event: &str) -> Vec<&str> {
    let mut values = Vec::new();
    let mut rest = event;
    while let Some(at) = rest.find("<Data") {
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { break };
        let empty = rest[..end].ends_with('/');
        rest = &rest[end + 1..];
        if empty {
            values.push("");
            continue;
        }
        let Some(end) = rest.find('<') else { break };
        values.push(&rest[..end]);
        rest = &rest[end..];
    }
    values
}

fn event(text: &str) -> Option<Event> {
    let provider = between(text, "<Provider Name='", "'")?;
    let id = between(text, "<EventID", "</EventID>")?;
    let id: u32 = id.rsplit('>').next()?.parse().ok()?;
    let mut what = None;
    let kind = match (provider, id) {
        ("Display", 4101) => Kind::Card,
        ("Microsoft-Windows-Kernel-Power", 41) => Kind::Power,
        ("Microsoft-Windows-WHEA-Logger", _) => Kind::Part,
        ("Microsoft-Windows-WER-SystemErrorReporting", 1001) => Kind::BlueScreen,
        ("Microsoft-Windows-DriverFrameworks-UserMode", 10110 | 10111) => Kind::Device,
        ("Application Error", 1000) => {
            let values = values(text);
            let program = values.first()?;
            what = Some(match values.get(3) {
                Some(part) if !part.is_empty() => format!("{program} ({part})"),
                _ => (*program).to_owned(),
            });
            Kind::Crash
        }
        ("Application Hang", 1002) => {
            what = Some((*values(text).first()?).to_owned());
            Kind::Hang
        }
        ("Microsoft-Windows-Resource-Exhaustion-Detector", 2004) => {
            // Lista os programas que mais ocupavam memória, do maior ao menor.
            what = between(text, "<Name>", "</Name>").map(str::to_owned);
            Kind::Memory
        }
        ("Windows Error Reporting", 1001) => {
            let values = values(text);
            let at = values.iter().position(|v| *v == "LiveKernelEvent")?;
            // Depois do nome vêm a resposta, o número do pacote e o código.
            match *values.get(at + 3)? {
                "117" | "141" => Kind::Card,
                "144" => Kind::Device,
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(Event {
        kind,
        when: between(text, "SystemTime='", "'")?.to_owned(),
        what,
    })
}

/// Lê os eventos como o `wevtutil` os escreve, um depois do outro.
pub fn parse(text: &str) -> Vec<Event> {
    text.split("</Event>").filter_map(event).collect()
}

/// Os erros dos últimos sete dias, do mais novo ao mais antigo. `None`: o Windows não deixou ler.
#[cfg(windows)]
pub fn recent() -> Option<Vec<Event>> {
    const WEEK: &str = "TimeCreated[timediff(@SystemTime) <= 604800000]";
    let system = "Provider[@Name='Display' or @Name='Microsoft-Windows-Kernel-Power' \
        or @Name='Microsoft-Windows-WHEA-Logger' \
        or @Name='Microsoft-Windows-WER-SystemErrorReporting' \
        or @Name='Microsoft-Windows-DriverFrameworks-UserMode' \
        or @Name='Microsoft-Windows-Resource-Exhaustion-Detector'] and (Level=1 or Level=2 or Level=3)";
    let programs = "((Provider[@Name='Application Error'] and EventID=1000) \
        or (Provider[@Name='Application Hang'] and EventID=1002) \
        or (Provider[@Name='Windows Error Reporting'] and EventID=1001))";
    let mut found = read("System", &format!("*[System[{system} and {WEEK}]]"))?;
    found.extend(read(
        "Application",
        &format!("*[System[{programs} and {WEEK}]]"),
    )?);
    // O formato da data também a põe em ordem.
    found.sort_by(|a, b| b.when.cmp(&a.when));
    Some(found)
}

#[cfg(windows)]
fn read(log: &str, query: &str) -> Option<Vec<Event>> {
    use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};

    const NO_WINDOW: u32 = 0x0800_0000;
    let windows = PathBuf::from(std::env::var_os("SystemRoot")?);
    let output = Command::new(windows.join(r"System32\wevtutil.exe"))
        .args(["qe", log, "/f:xml", "/rd:true", "/c:300"])
        .arg(format!("/q:{query}"))
        .creation_flags(NO_WINDOW)
        .output()
        .inspect_err(|error| tracing::warn!("registro {log}: {error}"))
        .ok()?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        tracing::warn!("registro {log}: {}", error.trim());
        return None;
    }
    Some(parse(&String::from_utf8_lossy(&output.stdout)))
}
