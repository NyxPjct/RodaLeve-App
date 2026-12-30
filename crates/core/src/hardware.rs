//! O que este PC tem.

use serde::Serialize;
use std::io;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gpu {
    pub name: String,
    pub vram_mb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pc {
    pub ram_mb: u64,
    pub cpu: String,
    pub threads: u32,
    pub gpus: Vec<Gpu>,
}

/// O Windows informa um pouco menos do que está escrito na caixa.
pub(crate) fn to_gb(mb: u64) -> u32 {
    u32::try_from((mb + 512) / 1024).unwrap_or(u32::MAX)
}

impl Gpu {
    /// Vídeo dentro do processador, que divide a memória do PC.
    pub fn is_integrated(&self) -> bool {
        let name = self.name.to_lowercase();
        let intel = name.contains("intel") && !name.contains("arc");
        let amd = name.contains("vega") && name.contains("graphics")
            || name.ends_with("radeon(tm) graphics")
            || name.ends_with("radeon graphics")
            || name.contains("m graphics");
        intel || amd || self.vram_mb < 600
    }

    /// Linhas básicas ou muito antigas, lentas mesmo com bastante memória.
    pub fn is_weak(&self) -> bool {
        let name = self.name.to_lowercase().replace("(tm)", "");
        let has = |lines: &[&str]| lines.iter().any(|line| name.contains(line));
        // Dentro das famílias antigas da AMD, estas eram as boas.
        let strong = has(&["hd 78", "hd 79", "r7 260", "r7 265", "r7 360", "r7 370"]);
        // As boas têm GTX ou RTX antes do número.
        let plain = name
            .split_once("geforce ")
            .is_some_and(|(_, rest)| rest.starts_with(|c: char| c.is_ascii_digit()));
        plain
            || !strong
                && has(&[
                    "geforce gt ",
                    "geforce mx",
                    "radeon hd",
                    "radeon r5",
                    "radeon r7",
                    "radeon 5",
                    "quadro k",
                ])
    }

    /// Perto ou acima da GTX 1080 Ti e da RX 5700 XT, recomendadas para o Hogwarts Legacy.
    pub fn is_fast(&self) -> bool {
        let name = self.name.to_lowercase().replace("(tm)", "");
        let has = |lines: &[&str]| lines.iter().any(|line| name.contains(line));
        // Nomes novos, força de placa básica.
        !has(&["rtx 2050", "rtx 3050"])
            && has(&[
                "rtx ", "gtx 1080", "rx 5700", "rx 66", "rx 67", "rx 68", "rx 69", "rx 7", "rx 9",
                "arc a5", "arc a7", "arc b",
            ])
    }
}

impl Pc {
    /// A placa que os jogos vão usar.
    pub fn best_gpu(&self) -> Option<&Gpu> {
        self.gpus
            .iter()
            .filter(|gpu| !gpu.name.contains("Basic Render"))
            .max_by_key(|gpu| (!gpu.is_integrated(), gpu.vram_mb))
    }

    /// Tem a placa econômica do processador e outra forte. O Windows pode abrir o jogo na fraca.
    pub fn has_two_gpus(&self) -> bool {
        let real = || self.gpus.iter().filter(|gpu| !gpu.name.contains("Basic"));
        real().any(Gpu::is_integrated) && real().any(|gpu| !gpu.is_integrated())
    }

    pub fn ram_gb(&self) -> u32 {
        to_gb(self.ram_mb)
    }

    /// Memória da placa de vídeo, só quando ela tem memória própria.
    pub fn vram_gb(&self) -> Option<u32> {
        self.best_gpu()
            .filter(|gpu| !gpu.is_integrated())
            .map(|gpu| to_gb(gpu.vram_mb))
    }
}

#[cfg(not(windows))]
pub fn detect() -> io::Result<Pc> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "a análise do PC só funciona no Windows",
    ))
}

#[cfg(windows)]
pub fn detect() -> io::Result<Pc> {
    use windows::Win32::{
        Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1},
        System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
    };

    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: a estrutura informa o próprio tamanho, como a função exige.
    unsafe { GlobalMemoryStatusEx(&mut memory) }?;

    let mut gpus = Vec::new();
    // SAFETY: chamadas COM comuns; os objetos são liberados ao sair do escopo.
    // Sem DXGI, a lista fica vazia e a tela diz que não reconheceu a placa.
    if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
        for index in 0.. {
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
                break;
            };
            let Ok(about) = (unsafe { adapter.GetDesc1() }) else {
                continue;
            };
            if about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = about
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(128);
            gpus.push(Gpu {
                name: String::from_utf16_lossy(&about.Description[..end])
                    .trim()
                    .to_owned(),
                vram_mb: about.DedicatedVideoMemory as u64 / (1024 * 1024),
            });
        }
    }
    let cpu = windows_registry::LOCAL_MACHINE
        .open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .and_then(|key| key.get_string("ProcessorNameString"))
        .map(|name| name.trim().to_owned())
        .unwrap_or_else(|_| "Processador não reconhecido".to_owned());
    Ok(Pc {
        ram_mb: memory.ullTotalPhys / (1024 * 1024),
        cpu,
        threads: std::thread::available_parallelism().map_or(1, |n| n.get() as u32),
        gpus,
    })
}
