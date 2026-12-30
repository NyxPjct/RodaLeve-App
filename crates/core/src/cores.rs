//! O Kaibam 777: enquanto o jogo está na frente, os programas segurados ficam juntos em poucos
//! núcleos, e os outros núcleos, com a memória rápida deles, ficam livres para o jogo.

use serde::Serialize;
use std::collections::BTreeMap;

/// Uma tarefa que o processador faz ao mesmo tempo que as outras. Um núcleo pode ter duas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thread {
    pub id: u32,
    pub group: u16,
    pub core: u8,
    /// Núcleos com o mesmo número dividem a mesma memória rápida.
    pub cache: u8,
    /// Quanto maior, mais forte é o núcleo.
    pub strength: u8,
}

/// Como o processador fica dividido durante o jogo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cores {
    pub total: usize,
    /// Os únicos que os programas segurados usam. Zero: são poucos para dividir.
    pub shared: usize,
    #[serde(skip)]
    ids: Vec<u32>,
}

impl Cores {
    /// Os números que o Windows dá às tarefas desses núcleos.
    pub fn ids(&self) -> &[u32] {
        &self.ids
    }
}

/// Com menos núcleos que isto, apertar os outros programas em um só atrapalha mais do que ajuda.
const FEW: usize = 4;

/// Escolhe os núcleos dos programas segurados: os econômicos, se houver, ou os últimos.
pub fn split(threads: &[Thread]) -> Cores {
    let mut cores: BTreeMap<(u16, u8, u8), Vec<Thread>> = BTreeMap::new();
    for thread in threads {
        cores
            .entry((thread.group, thread.cache, thread.core))
            .or_default()
            .push(*thread);
    }
    let total = cores.len();
    if total < FEW {
        return Cores {
            total,
            ..Cores::default()
        };
    }
    let weakest = threads.iter().map(|t| t.strength).min().unwrap_or(0);
    let strongest = threads.iter().map(|t| t.strength).max().unwrap_or(0);
    let shared: Vec<_> = if weakest < strongest {
        cores
            .into_values()
            .filter(|core| core.iter().all(|thread| thread.strength == weakest))
            .collect()
    } else {
        // O Windows e os jogos costumam começar pelos primeiros.
        cores.into_values().rev().take(total / FEW).collect()
    };
    Cores {
        total,
        shared: shared.len(),
        ids: shared.iter().flatten().map(|thread| thread.id).collect(),
    }
}

/// O processador deste PC. Vazio quando o Windows não informa.
#[cfg(windows)]
pub(crate) fn read() -> Vec<Thread> {
    use windows::Win32::System::SystemInformation::{
        CpuSetInformation, GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
    };

    /// Núcleo entregue só a outro programa, ou guardado para o som.
    const TAKEN: u8 = 0b1010;
    let mut size = 0;
    // SAFETY: sem lugar para escrever, só informa o tamanho.
    let _ = unsafe { GetSystemCpuSetInformation(None, 0, &mut size, None, None) };
    // Números de 8 bytes, para o endereço servir à estrutura.
    let mut space = vec![0_u64; (size as usize).div_ceil(8)];
    // SAFETY: `space` tem pelo menos `size` bytes.
    let read = unsafe {
        GetSystemCpuSetInformation(Some(space.as_mut_ptr().cast()), size, &mut size, None, None)
    };
    if !read.as_bool() {
        return Vec::new();
    }
    let mut threads = Vec::new();
    let mut at = 0;
    while at + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= size as usize {
        // SAFETY: a conta acima garante que a estrutura inteira cabe no que foi escrito.
        let item = unsafe {
            space
                .as_ptr()
                .cast::<u8>()
                .add(at)
                .cast::<SYSTEM_CPU_SET_INFORMATION>()
                .read_unaligned()
        };
        if item.Size == 0 {
            break;
        }
        at += item.Size as usize;
        if item.Type != CpuSetInformation {
            continue;
        }
        // SAFETY: o tipo diz que é esta parte da união que vale.
        let (cpu, flags) = unsafe {
            let cpu = item.Anonymous.CpuSet;
            (cpu, cpu.Anonymous1.AllFlags)
        };
        if flags & TAKEN == 0 {
            threads.push(Thread {
                id: cpu.Id,
                group: cpu.Group,
                core: cpu.CoreIndex,
                cache: cpu.LastLevelCacheIndex,
                strength: cpu.EfficiencyClass,
            });
        }
    }
    threads
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn reads_this_processor() {
        let threads = super::read();
        println!("{threads:?} {:?}", super::split(&threads));
        let known = std::thread::available_parallelism().unwrap().get();
        assert_eq!(threads.len(), known);
    }
}
