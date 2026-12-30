//! Vê os programas abertos e muda o ritmo deles, sem entrar em nenhum.
//!
//! Só usa o que o próprio Gerenciador de Tarefas usa: prioridade, eficiência e pausa. Nada é lido
//! nem escrito na memória dos programas, e do jogo só muda o lugar dele na fila.

use crate::cores::Cores;
use serde::{Deserialize, Serialize};
use std::io;

/// A janela que a pessoa está usando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Front {
    pub id: u32,
    pub full_screen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub id: u32,
    pub parent: u32,
    pub name: String,
    pub path: String,
    /// Quando abriu. Junto com `id`, diz se ainda é o mesmo programa.
    pub started: u64,
    /// Tempo de processador já gasto.
    pub cpu_ms: u64,
    pub ram_mb: u64,
    /// Tem alguma janela, mesmo escondida.
    pub windowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// O jogo: passa na frente dos outros.
    Boost,
    /// Continua funcionando, mas só com o que o jogo não usar.
    Slow,
    /// Para no lugar, sem fechar.
    Freeze,
}

/// O ritmo de um programa antes de mudar. `None`: o Windows não informou, então não muda.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    pub priority: Option<u32>,
    pub memory: Option<u32>,
    pub disk: Option<u32>,
    pub gpu: Option<i32>,
    /// Modo econômico: o que o programa decidiu sozinho e o que escolheu.
    pub eco: Option<(u32, u32)>,
    /// Núcleos que o programa podia usar. Vazio: todos.
    pub cores: Option<Vec<u32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub id: u32,
    pub started: u64,
    pub name: String,
    pub how: How,
    pub before: Before,
}

pub trait Desk: Send + Sync {
    fn now_ms(&self) -> u64;
    fn front(&self) -> Option<Front>;
    /// Só os programas que esta pessoa pode ver por dentro.
    fn programs(&self) -> io::Result<Vec<Program>>;
    fn read(&self, id: u32, started: u64) -> io::Result<Before>;
    fn press(&self, held: &Held) -> io::Result<()>;
    /// Volta ao ritmo de antes. Se o programa já fechou, não há o que fazer.
    fn free(&self, held: &Held) -> io::Result<()>;
    /// Como o processador se divide entre o jogo e os programas segurados.
    fn cores(&self) -> Cores;
}

/// Os programas deste PC.
#[derive(Default)]
pub struct Windows;

/// Espera um programa fechar. Volta na hora se ele já fechou.
#[cfg(not(windows))]
pub(crate) fn wait_for(_: u32) {}

#[cfg(windows)]
pub(crate) use real::wait_for;

#[cfg(not(windows))]
impl Desk for Windows {
    fn now_ms(&self) -> u64 {
        0
    }
    fn front(&self) -> Option<Front> {
        None
    }
    fn programs(&self) -> io::Result<Vec<Program>> {
        Ok(Vec::new())
    }
    fn read(&self, _: u32, _: u64) -> io::Result<Before> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn press(&self, _: &Held) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn free(&self, _: &Held) -> io::Result<()> {
        Ok(())
    }
    fn cores(&self) -> Cores {
        Cores::default()
    }
}

#[cfg(windows)]
mod real {
    use super::{Before, Desk, Front, Held, How, Program, Windows};
    use crate::{
        cores::{self, Cores},
        process,
    };
    use std::{collections::HashSet, ffi::c_void, io, sync::OnceLock};
    use windows::{
        Wdk::System::Threading::{NtQueryInformationProcess, ProcessIoPriority},
        Win32::{
            Foundation::{
                CloseHandle, FILETIME, HANDLE, HWND, LPARAM, NTSTATUS, RECT, WAIT_OBJECT_0,
            },
            Graphics::Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            },
            System::{
                LibraryLoader::{GetProcAddress, LoadLibraryW},
                ProcessStatus::{
                    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
                },
                SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
                Threading::{
                    ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetPriorityClass,
                    GetProcessInformation, GetProcessTimes, HIGH_PRIORITY_CLASS,
                    IDLE_PRIORITY_CLASS, INFINITE, MEMORY_PRIORITY_INFORMATION,
                    MEMORY_PRIORITY_VERY_LOW, NORMAL_PRIORITY_CLASS, OpenProcess,
                    PROCESS_ACCESS_RIGHTS, PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32,
                    PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
                    PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
                    PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA, PROCESS_SUSPEND_RESUME,
                    PROCESS_SYNCHRONIZE, ProcessMemoryPriority, ProcessPowerThrottling,
                    QueryFullProcessImageNameW, REALTIME_PRIORITY_CLASS, SetPriorityClass,
                    SetProcessDefaultCpuSets, SetProcessInformation, WaitForSingleObject,
                },
            },
            UI::WindowsAndMessaging::{
                EnumWindows, GWL_STYLE, GetForegroundWindow, GetWindowLongW, GetWindowRect,
                GetWindowThreadProcessId, WS_CAPTION,
            },
        },
        core::{BOOL, PWSTR, s, w},
    };

    windows::core::link!("ntdll.dll" "system" fn NtSuspendProcess(process: HANDLE) -> NTSTATUS);
    windows::core::link!("ntdll.dll" "system" fn NtResumeProcess(process: HANDLE) -> NTSTATUS);
    windows::core::link!("ntdll.dll" "system" fn NtSetInformationProcess(process: HANDLE, class: i32, value: *const c_void, size: u32) -> NTSTATUS);

    /// Prioridades de disco e de placa que o Windows usa para trabalho de fundo.
    const DISK_VERY_LOW: u32 = 0;
    const GPU_BELOW_NORMAL: i32 = 1;

    /// Com a memória ocupada até aqui, o jogo já vai fazer o Windows procurar espaço.
    const CROWDED_PERCENT: u32 = 75;

    /// Quanto da memória está em uso, de 0 a 100. Zero quando o Windows não informa.
    fn memory_used() -> u32 {
        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `dwLength` é o tamanho da estrutura.
        match unsafe { GlobalMemoryStatusEx(&mut memory) } {
            Ok(()) => memory.dwMemoryLoad,
            Err(_) => 0,
        }
    }

    /// Tira da memória o que o programa não está usando. O Windows devolve quando ele precisar.
    /// Agora, com o jogo começando, a procura por espaço não vira uma travada no meio dele.
    fn squeeze(id: u32, started: u64) -> io::Result<()> {
        let handle = same(id, started, PROCESS_SET_QUOTA)?;
        // SAFETY: o programa foi aberto com permissão para isto.
        Ok(unsafe { K32EmptyWorkingSet(handle.0) }.ok()?)
    }

    struct Handle(HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: foi aberto por `open` e só é fechado aqui.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    fn open(id: u32, rights: PROCESS_ACCESS_RIGHTS) -> io::Result<Handle> {
        // SAFETY: só recebe números; o resultado é fechado por `Handle`.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | rights, false, id) }?;
        Ok(Handle(handle))
    }

    const fn number(time: FILETIME) -> u64 {
        ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
    }

    impl Handle {
        /// Quando abriu e quanto processador já gastou, em milissegundos.
        fn times(&self) -> io::Result<(u64, u64)> {
            let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
            // SAFETY: as quatro estruturas vivem durante a chamada.
            unsafe { GetProcessTimes(self.0, &mut start, &mut end, &mut kernel, &mut user) }?;
            Ok((number(start), (number(kernel) + number(user)) / 10_000))
        }

        fn path(&self) -> io::Result<String> {
            let mut text = [0_u16; 1024];
            let mut size = text.len() as u32;
            // SAFETY: `size` diz quanto cabe em `text`.
            unsafe {
                QueryFullProcessImageNameW(
                    self.0,
                    PROCESS_NAME_WIN32,
                    PWSTR(text.as_mut_ptr()),
                    &mut size,
                )
            }?;
            Ok(String::from_utf16_lossy(&text[..size as usize]))
        }

        fn ram_mb(&self) -> u64 {
            let mut memory = PROCESS_MEMORY_COUNTERS::default();
            let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            // SAFETY: `size` é o tamanho da estrutura.
            let read = unsafe { K32GetProcessMemoryInfo(self.0, &mut memory, size) };
            if read.as_bool() {
                memory.WorkingSetSize as u64 / (1024 * 1024)
            } else {
                0
            }
        }

        fn disk(&self) -> Option<u32> {
            let mut value = 0_u32;
            let mut size = 0;
            // SAFETY: a informação pedida é um número de 4 bytes.
            let status = unsafe {
                NtQueryInformationProcess(
                    self.0,
                    ProcessIoPriority,
                    (&raw mut value).cast(),
                    size_of::<u32>() as u32,
                    &mut size,
                )
            };
            status.is_ok().then_some(value)
        }

        fn set_disk(&self, value: u32) {
            // SAFETY: a informação é um número de 4 bytes, lido durante a chamada.
            let _ = unsafe {
                NtSetInformationProcess(
                    self.0,
                    ProcessIoPriority.0,
                    (&raw const value).cast(),
                    size_of::<u32>() as u32,
                )
            };
        }

        fn memory(&self) -> Option<u32> {
            let mut value = MEMORY_PRIORITY_INFORMATION::default();
            // SAFETY: a estrutura é a que esta informação pede.
            unsafe {
                GetProcessInformation(
                    self.0,
                    ProcessMemoryPriority,
                    (&raw mut value).cast(),
                    size_of_val(&value) as u32,
                )
            }
            .ok()?;
            Some(value.MemoryPriority.0)
        }

        fn set_memory(&self, priority: u32) {
            let value = MEMORY_PRIORITY_INFORMATION {
                MemoryPriority: windows::Win32::System::Threading::MEMORY_PRIORITY(priority),
            };
            // SAFETY: a estrutura é a que esta informação pede.
            let _ = unsafe {
                SetProcessInformation(
                    self.0,
                    ProcessMemoryPriority,
                    (&raw const value).cast(),
                    size_of_val(&value) as u32,
                )
            };
        }

        fn eco(&self) -> Option<(u32, u32)> {
            let mut value = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ..Default::default()
            };
            // SAFETY: a estrutura é a que esta informação pede.
            unsafe {
                GetProcessInformation(
                    self.0,
                    ProcessPowerThrottling,
                    (&raw mut value).cast(),
                    size_of_val(&value) as u32,
                )
            }
            .ok()?;
            Some((value.ControlMask, value.StateMask))
        }

        /// Modo econômico: quais escolhas valem e quais estão ligadas.
        fn set_eco(&self, (chosen, on): (u32, u32)) {
            let value = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: chosen,
                StateMask: on,
            };
            // SAFETY: a estrutura é a que esta informação pede.
            let _ = unsafe {
                SetProcessInformation(
                    self.0,
                    ProcessPowerThrottling,
                    (&raw const value).cast(),
                    size_of_val(&value) as u32,
                )
            };
        }

        fn gpu(&self) -> Option<i32> {
            let mut value = 0;
            // SAFETY: a função recebe o programa e o endereço de um número.
            let status = unsafe { gpu_functions()?.0(self.0, &mut value) };
            status.is_ok().then_some(value)
        }

        fn set_gpu(&self, value: i32) {
            if let Some((_, set)) = gpu_functions() {
                // SAFETY: a função recebe o programa e um número.
                let _ = unsafe { set(self.0, value) };
            }
        }
    }

    impl Handle {
        /// Núcleos preferidos do programa. Vazio: todos.
        fn cores(&self) -> Option<Vec<u32>> {
            let mut ids = vec![0_u32; 1024];
            let mut count = 0;
            // SAFETY: a função recebe o programa, o lugar para os números e quantos cabem nele.
            let read = unsafe {
                cores_function()?(self.0, ids.as_mut_ptr(), ids.len() as u32, &mut count)
            };
            read.as_bool().then(|| {
                ids.truncate(count as usize);
                ids
            })
        }

        /// Vazio devolve todos.
        fn set_cores(&self, ids: &[u32]) {
            // SAFETY: os números são lidos durante a chamada.
            let _ = unsafe { SetProcessDefaultCpuSets(self.0, (!ids.is_empty()).then_some(ids)) };
        }
    }

    type GetCores = unsafe extern "system" fn(HANDLE, *mut u32, u32, *mut u32) -> BOOL;

    /// Procurada na hora: sem ela, os núcleos ficam como estão.
    fn cores_function() -> Option<GetCores> {
        static FOUND: OnceLock<Option<GetCores>> = OnceLock::new();
        *FOUND.get_or_init(|| {
            // SAFETY: a kernel32 está sempre carregada, e este é o formato da documentação.
            unsafe {
                let kernel = LoadLibraryW(w!("kernel32.dll")).ok()?;
                let get = GetProcAddress(kernel, s!("GetProcessDefaultCpuSets"))?;
                Some(std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    GetCores,
                >(get))
            }
        })
    }

    /// A divisão não muda enquanto o PC está ligado.
    fn split() -> &'static Cores {
        static SPLIT: OnceLock<Cores> = OnceLock::new();
        SPLIT.get_or_init(|| match cores_function() {
            Some(_) => cores::split(&cores::read()),
            None => Cores::default(),
        })
    }

    /// Do que mais espera ao que mais passa na frente.
    fn rank(priority: u32) -> u32 {
        [
            IDLE_PRIORITY_CLASS,
            BELOW_NORMAL_PRIORITY_CLASS,
            NORMAL_PRIORITY_CLASS,
            ABOVE_NORMAL_PRIORITY_CLASS,
            HIGH_PRIORITY_CLASS,
            REALTIME_PRIORITY_CLASS,
        ]
        .iter()
        .position(|class| class.0 == priority)
        // O Windows só tem estas. Na dúvida, normal.
        .map_or(2, |at| at as u32)
    }

    type GetGpu = unsafe extern "system" fn(HANDLE, *mut i32) -> NTSTATUS;
    type SetGpu = unsafe extern "system" fn(HANDLE, i32) -> NTSTATUS;

    /// Prioridade na placa de vídeo. Procurada na hora, para não depender da versão do Windows.
    fn gpu_functions() -> Option<(GetGpu, SetGpu)> {
        static FOUND: OnceLock<Option<(GetGpu, SetGpu)>> = OnceLock::new();
        *FOUND.get_or_init(|| {
            // SAFETY: a gdi32 fica carregada, e estes são os formatos descritos em d3dkmthk.h.
            unsafe {
                let gdi = LoadLibraryW(w!("gdi32.dll")).ok()?;
                let get = GetProcAddress(gdi, s!("D3DKMTGetProcessSchedulingPriorityClass"))?;
                let set = GetProcAddress(gdi, s!("D3DKMTSetProcessSchedulingPriorityClass"))?;
                Some((
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, GetGpu>(get),
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, SetGpu>(set),
                ))
            }
        })
    }

    /// Abre o programa para mudar, só se ainda for o mesmo.
    fn same(id: u32, started: u64, rights: PROCESS_ACCESS_RIGHTS) -> io::Result<Handle> {
        let handle = open(id, rights)?;
        if handle.times()?.0 == started {
            Ok(handle)
        } else {
            Err(io::Error::from(io::ErrorKind::NotFound))
        }
    }

    unsafe extern "system" fn collect(window: HWND, owners: LPARAM) -> BOOL {
        let mut id = 0;
        // SAFETY: `owners` é o conjunto que `owners()` mantém vivo durante a busca.
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut id));
            (*(owners.0 as *mut HashSet<u32>)).insert(id);
        }
        true.into()
    }

    /// Programas com alguma janela.
    fn owners() -> io::Result<HashSet<u32>> {
        let mut owners = HashSet::new();
        // SAFETY: o conjunto vive até a busca terminar, e só `collect` mexe nele.
        unsafe { EnumWindows(Some(collect), LPARAM((&raw mut owners) as isize)) }?;
        Ok(owners)
    }

    /// Já fechou, mesmo que outro programa ainda guarde o número dele.
    fn has_closed(id: u32) -> bool {
        open(id, PROCESS_SYNCHRONIZE).is_ok_and(|program| {
            // SAFETY: o programa foi aberto com permissão para isto; zero só pergunta.
            unsafe { WaitForSingleObject(program.0, 0) == WAIT_OBJECT_0 }
        })
    }

    pub(crate) fn wait_for(id: u32) {
        if let Ok(program) = open(id, PROCESS_SYNCHRONIZE) {
            // SAFETY: o programa foi aberto com permissão para esperar por ele.
            unsafe { WaitForSingleObject(program.0, INFINITE) };
        }
    }

    fn let_go(held: &Held) -> io::Result<()> {
        let rights = if held.how == How::Freeze {
            PROCESS_SUSPEND_RESUME
        } else {
            PROCESS_SET_INFORMATION
        };
        // Não abre nem para olhar: já fechou.
        let Ok(now) = open(held.id, PROCESS_ACCESS_RIGHTS(0)).and_then(|now| now.times()) else {
            return Ok(());
        };
        if now.0 != held.started {
            return Ok(());
        }
        let handle = same(held.id, held.started, rights)?;
        if held.how == How::Freeze {
            // SAFETY: o programa foi aberto com permissão para isto.
            return Ok(unsafe { NtResumeProcess(handle.0) }.ok()?);
        }
        // Sem saber como era, devolve a decisão ao Windows.
        handle.set_eco(held.before.eco.unwrap_or_default());
        if held.how == How::Slow {
            if let Some(cores) = &held.before.cores {
                handle.set_cores(cores);
            }
            if let Some(memory) = held.before.memory {
                handle.set_memory(memory);
            }
            if let Some(disk) = held.before.disk {
                handle.set_disk(disk);
            }
            if let Some(gpu) = held.before.gpu {
                handle.set_gpu(gpu);
            }
        }
        if let Some(priority) = held.before.priority {
            // SAFETY: o programa foi aberto com permissão para isto.
            unsafe { SetPriorityClass(handle.0, PROCESS_CREATION_FLAGS(priority)) }?;
        }
        Ok(())
    }

    impl Desk for Windows {
        fn now_ms(&self) -> u64 {
            // SAFETY: só lê o relógio.
            unsafe { GetTickCount64() }
        }

        fn front(&self) -> Option<Front> {
            // SAFETY: as estruturas vivem durante as chamadas, e uma janela que fechou só dá erro.
            unsafe {
                let window = GetForegroundWindow();
                let mut id = 0;
                GetWindowThreadProcessId(window, Some(&mut id));
                if window.is_invalid() || id == 0 {
                    return None;
                }
                let mut shape = RECT::default();
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
                // Uma janela maximizada também cobre a tela quando a barra do Windows se esconde.
                let has_title =
                    GetWindowLongW(window, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
                let full_screen = !has_title
                    && GetWindowRect(window, &mut shape).is_ok()
                    && GetMonitorInfoW(monitor, &mut info).as_bool()
                    && shape.left <= info.rcMonitor.left
                    && shape.top <= info.rcMonitor.top
                    && shape.right >= info.rcMonitor.right
                    && shape.bottom >= info.rcMonitor.bottom;
                Some(Front { id, full_screen })
            }
        }

        fn programs(&self) -> io::Result<Vec<Program>> {
            let owners = owners()?;
            Ok(process::running()?
                .into_iter()
                .filter_map(|process| {
                    let handle = open(process.id, PROCESS_ACCESS_RIGHTS(0)).ok()?;
                    let (started, cpu_ms) = handle.times().ok()?;
                    Some(Program {
                        id: process.id,
                        parent: process.parent,
                        path: handle.path().ok()?,
                        name: process.name,
                        started,
                        cpu_ms,
                        ram_mb: handle.ram_mb(),
                        windowed: owners.contains(&process.id),
                    })
                })
                .collect())
        }

        fn read(&self, id: u32, started: u64) -> io::Result<Before> {
            // A prioridade na placa pede uma permissão a mais, que alguns programas recusam.
            let handle = same(id, started, PROCESS_QUERY_INFORMATION)
                .or_else(|_| same(id, started, PROCESS_ACCESS_RIGHTS(0)))?;
            // SAFETY: só lê; zero quer dizer que não deu.
            let priority = unsafe { GetPriorityClass(handle.0) };
            Ok(Before {
                priority: (priority != 0).then_some(priority),
                memory: handle.memory(),
                disk: handle.disk(),
                gpu: handle.gpu(),
                eco: handle.eco(),
                cores: handle.cores(),
            })
        }

        fn press(&self, held: &Held) -> io::Result<()> {
            if held.how == How::Freeze {
                let handle = same(
                    held.id,
                    held.started,
                    PROCESS_SUSPEND_RESUME | PROCESS_SET_QUOTA,
                )?;
                // SAFETY: o programa foi aberto com permissão para isto.
                unsafe {
                    NtSuspendProcess(handle.0).ok()?;
                    // Parado, ele não precisa da memória agora: o Windows a devolve quando voltar.
                    let _ = K32EmptyWorkingSet(handle.0);
                }
                return Ok(());
            }
            let handle = same(held.id, held.started, PROCESS_SET_INFORMATION)?;
            let class = if held.how == How::Boost {
                // Acima dos outros, mas sem passar na frente do som, do mouse e do próprio Windows.
                ABOVE_NORMAL_PRIORITY_CLASS
            } else {
                BELOW_NORMAL_PRIORITY_CLASS
            };
            // Um jogo que já passa mais na frente não perde o lugar, e um programa que já esperava
            // mais não ganha um melhor.
            let better = |now: u32| {
                if held.how == How::Boost {
                    rank(now) < rank(class.0)
                } else {
                    rank(now) > rank(class.0)
                }
            };
            if held.before.priority.is_some_and(better) {
                // SAFETY: o programa foi aberto com permissão para isto.
                unsafe { SetPriorityClass(handle.0, class) }?;
            }
            let speed = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
            if held.how == How::Boost {
                // O Windows não pode decidir economizar no jogo.
                handle.set_eco((speed, 0));
                return Ok(());
            }
            handle.set_eco((speed, speed));
            if held
                .before
                .memory
                .is_some_and(|now| now > MEMORY_PRIORITY_VERY_LOW.0)
            {
                handle.set_memory(MEMORY_PRIORITY_VERY_LOW.0);
            }
            if held.before.disk.is_some() {
                handle.set_disk(DISK_VERY_LOW);
            }
            if held.before.gpu.is_some_and(|now| now > GPU_BELOW_NORMAL) {
                handle.set_gpu(GPU_BELOW_NORMAL);
            }
            if held.before.cores.is_some() && split().shared > 0 {
                handle.set_cores(split().ids());
            }
            if memory_used() >= CROWDED_PERCENT {
                // Alguns programas recusam, e aí só esperam a vez deles.
                let _ = squeeze(held.id, held.started);
            }
            Ok(())
        }

        fn free(&self, held: &Held) -> io::Result<()> {
            // O Windows recusa mudar um programa que fechou no meio do jogo.
            let_go(held).or_else(|error| has_closed(held.id).then_some(()).ok_or(error))
        }

        fn cores(&self) -> Cores {
            split().clone()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{Desk, Windows, memory_used, squeeze};
        use std::{hint::black_box, time::Instant};

        #[test]
        fn takes_back_the_memory_nobody_is_using() {
            assert!((1..=100).contains(&memory_used()));
            let me = || {
                let programs = Windows.programs().unwrap();
                let mine = std::process::id();
                programs.into_iter().find(|p| p.id == mine).unwrap()
            };
            let mut space = vec![1_u8; 200 * 1024 * 1024];
            black_box(&mut space);
            let before = me();
            squeeze(before.id, before.started).unwrap();
            let after = me();
            println!("{} MB antes, {} MB depois", before.ram_mb, after.ram_mb);
            assert!(after.ram_mb <= before.ram_mb);
            // O que estava guardado continua lá.
            assert!(space.iter().step_by(4096).all(|byte| *byte == 1));
            assert!(squeeze(before.id, before.started + 1).is_err());
        }

        /// O vigia olha todos os programas a cada 5 segundos durante o jogo, então tem que ser leve.
        #[test]
        fn looking_at_every_program_is_cheap() {
            Windows.programs().unwrap();
            let start = Instant::now();
            let count = Windows.programs().unwrap().len();
            let took = start.elapsed();
            println!("{count} programas em {took:?}");
            assert!(took.as_millis() < 500, "{count} programas em {took:?}");
        }
    }
}
