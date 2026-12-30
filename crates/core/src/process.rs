//! Descobre se um jogo está aberto.

use std::io;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    /// Quem abriu este programa.
    pub parent: u32,
    pub name: String,
}

/// Compara nomes sem ligar para maiúsculas. `*` vale por qualquer trecho.
pub fn matches(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    match pattern.split_once('*') {
        None => pattern == name,
        Some((start, end)) => {
            name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end)
        }
    }
}

/// Programas abertos que combinam com um dos nomes.
pub fn find(patterns: &[String]) -> io::Result<Vec<Process>> {
    let mut all = running()?;
    all.retain(|process| {
        patterns
            .iter()
            .any(|pattern| matches(pattern, &process.name))
    });
    Ok(all)
}

#[cfg(windows)]
pub(crate) fn running() -> io::Result<Vec<Process>> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };

    let mut found = Vec::new();
    // SAFETY: a estrutura informa o próprio tamanho, e o snapshot é fechado no fim.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(260);
            found.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..end]),
            });
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
    }
    Ok(found)
}

#[cfg(not(windows))]
pub(crate) fn running() -> io::Result<Vec<Process>> {
    Ok(std::fs::read_dir("/proc")?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let id = entry.file_name().to_str()?.parse().ok()?;
            let name = std::fs::read_to_string(entry.path().join("comm")).ok()?;
            Some(Process {
                id,
                parent: 0,
                name: name.trim_end().to_owned(),
            })
        })
        .collect())
}
