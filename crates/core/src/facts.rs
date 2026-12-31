//! Lê do Windows o que o exame precisa. O que falhar fica vazio, e o exame diz que não sabe.

use crate::{exam::Facts, hardware::Pc};

#[cfg(not(windows))]
pub fn collect(_: Option<&Pc>) -> Facts {
    Facts::default()
}

/// Demora cerca de três segundos, porque observa o processador trabalhando.
#[cfg(windows)]
pub fn collect(pc: Option<&Pc>) -> Facts {
    use windows::Win32::System::SystemInformation::GetLocalTime;

    // SAFETY: não recebe nada e só devolve a data.
    let now = unsafe { GetLocalTime() };
    let gpu = pc.and_then(Pc::best_gpu).map(|gpu| gpu.name.as_str());
    Facts {
        today: (now.wYear.into(), now.wMonth.into(), now.wDay.into()),
        driver: gpu.and_then(windows_only::driver),
        slots: crate::exam::memory_slots(&windows_only::board_table()),
        disks: windows_only::disks(),
        screen: windows_only::screen(),
        cpu_busy: windows_only::cpu_busy(),
        ram_used: windows_only::ram_used(),
        heavy: windows_only::heavy_programs(),
        plugged_in: crate::system::plugged_in(),
        events: crate::events::recent(),
        page_file: windows_only::page_file(),
        // Quem sabe quais são os jogos completa.
        crashes: Vec::new(),
    }
}

#[cfg(windows)]
mod windows_only {
    use crate::{
        exam::{Date, Disk, Driver, PageFile, Screen},
        process,
    };
    use std::{collections::HashMap, time::Duration};
    use windows::{
        Win32::{
            Foundation::{CloseHandle, FILETIME},
            Graphics::Gdi::{
                DEVMODEW, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE, EnumDisplaySettingsW,
            },
            Storage::FileSystem::{
                CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
                GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, OPEN_EXISTING,
            },
            System::{
                IO::DeviceIoControl,
                Ioctl::{
                    DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY,
                    PropertyStandardQuery, STORAGE_PROPERTY_QUERY,
                    StorageDeviceSeekPenaltyProperty,
                },
                ProcessStatus::{
                    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
                },
                SystemInformation::{
                    GetSystemFirmwareTable, GlobalMemoryStatusEx, MEMORYSTATUSEX, RSMB,
                },
                Threading::{GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
            },
        },
        core::HSTRING,
    };

    const GB: u64 = 1024 * 1024 * 1024;
    const MB: u64 = 1024 * 1024;

    /// Data no formato do Windows: mês-dia-ano.
    fn date(text: &str) -> Option<Date> {
        let mut parts = text.split('-');
        let (month, day, year) = (parts.next()?, parts.next()?, parts.next()?);
        Some((year.parse().ok()?, month.parse().ok()?, day.parse().ok()?))
    }

    pub fn driver(gpu: &str) -> Option<Driver> {
        const DISPLAYS: &str =
            r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let displays = windows_registry::LOCAL_MACHINE.open(DISPLAYS).ok()?;
        displays
            .keys()
            .ok()?
            .filter_map(|name| {
                // Uma das subpastas é fechada para quem não é administrador.
                let key = displays.open(name).ok()?;
                if key.get_string("DriverDesc").ok()?.trim() != gpu {
                    return None;
                }
                Some(Driver {
                    provider: key.get_string("ProviderName").unwrap_or_default(),
                    date: key.get_string("DriverDate").ok().as_deref().and_then(date),
                })
            })
            // Sobras de drivers antigos continuam na lista.
            .max_by_key(|driver| driver.date)
    }

    pub fn board_table() -> Vec<u8> {
        // SAFETY: a primeira chamada só pergunta o tamanho.
        let size = unsafe { GetSystemFirmwareTable(RSMB, 0, None) } as usize;
        let mut table = vec![0; size];
        // SAFETY: o Windows escreve no máximo o tamanho do vetor.
        let written = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut table)) } as usize;
        table.truncate(written);
        table
    }

    pub fn disks() -> Vec<Disk> {
        const FIXED: u32 = 3;
        // SAFETY: não recebe nada.
        let present = unsafe { GetLogicalDrives() };
        ('A'..='Z')
            .enumerate()
            .filter(|(index, _)| present & (1 << index) != 0)
            .filter_map(|(_, letter)| {
                let root = HSTRING::from(format!(r"{letter}:\"));
                let (mut free, mut total) = (0, 0);
                // SAFETY: o texto e os números vivem durante as chamadas.
                unsafe {
                    if GetDriveTypeW(&root) != FIXED {
                        return None;
                    }
                    GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
                }
                Some(Disk {
                    letter,
                    ssd: is_ssd(letter),
                    free_gb: free / GB,
                    total_gb: total / GB,
                })
            })
            .collect()
    }

    /// HD demora para buscar dados em outro lugar do disco; SSD não.
    fn is_ssd(letter: char) -> Option<bool> {
        let volume = HSTRING::from(format!(r"\\.\{letter}:"));
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        let mut answer = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
        let mut written = 0;
        // SAFETY: abre sem pedir leitura nem escrita, os tamanhos são os das próprias estruturas e
        // o volume é fechado no fim.
        unsafe {
            let volume = CreateFileW(
                &volume,
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .ok()?;
            let result = DeviceIoControl(
                volume,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some((&raw const query).cast()),
                size_of_val(&query) as u32,
                Some((&raw mut answer).cast()),
                size_of_val(&answer) as u32,
                Some(&mut written),
                None,
            );
            let _ = CloseHandle(volume);
            result.ok()?;
        }
        (written as usize >= size_of_val(&answer)).then_some(!answer.IncursSeekPenalty)
    }

    /// A tela principal.
    pub fn screen() -> Option<Screen> {
        let mode = |which: ENUM_DISPLAY_SETTINGS_MODE| {
            let mut mode = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            // SAFETY: a estrutura informa o próprio tamanho.
            unsafe { EnumDisplaySettingsW(None, which, &mut mode) }
                .as_bool()
                .then_some(mode)
        };
        let now = mode(ENUM_CURRENT_SETTINGS)?;
        // 0 e 1 significam "a taxa padrão", sem dizer qual.
        if now.dmDisplayFrequency < 2 {
            return None;
        }
        let max_hz = (0..)
            .map_while(|index| mode(ENUM_DISPLAY_SETTINGS_MODE(index)))
            .filter(|m| (m.dmPelsWidth, m.dmPelsHeight) == (now.dmPelsWidth, now.dmPelsHeight))
            .map(|m| m.dmDisplayFrequency)
            .max()
            .unwrap_or(now.dmDisplayFrequency);
        Some(Screen {
            width: now.dmPelsWidth,
            height: now.dmPelsHeight,
            hz: now.dmDisplayFrequency,
            max_hz,
        })
    }

    pub fn cpu_busy() -> Option<u32> {
        let sample = || {
            let (mut idle, mut kernel, mut user) = Default::default();
            // SAFETY: as três datas vivem durante a chamada.
            unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
            let number =
                |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
            // O tempo do sistema já inclui o tempo parado.
            Some((number(idle), number(kernel) + number(user)))
        };
        // O momento mais calmo de três: o próprio Smoth RunVoice acabou de abrir e também gasta.
        (0..3)
            .filter_map(|_| {
                let (idle, total) = sample()?;
                std::thread::sleep(Duration::from_secs(1));
                let (idle_after, total_after) = sample()?;
                let total = total_after.checked_sub(total).filter(|total| *total > 0)?;
                let busy = total.saturating_sub(idle_after.saturating_sub(idle));
                u32::try_from(busy * 100 / total).ok()
            })
            .min()
    }

    pub fn ram_used() -> Option<u32> {
        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: a estrutura informa o próprio tamanho.
        unsafe { GlobalMemoryStatusEx(&mut memory) }.ok()?;
        Some(memory.dwMemoryLoad)
    }

    pub fn page_file() -> Option<PageFile> {
        const MEMORY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
        let lines = windows_registry::LOCAL_MACHINE
            .open(MEMORY)
            .and_then(|key| key.get_multi_string("PagingFiles"));
        lines.ok().map(|lines| PageFile::read(&lines))
    }

    /// Os três que mais ocupam memória, somando os processos de mesmo nome.
    pub fn heavy_programs() -> Vec<(String, u64)> {
        let mut programs: HashMap<String, u64> = HashMap::new();
        for process in process::running().unwrap_or_default() {
            let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = size_of_val(&memory) as u32;
            // SAFETY: a estrutura estendida começa igual à simples, e o tamanho diz qual é.
            // Processos do sistema recusam e ficam de fora.
            unsafe {
                let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process.id)
                else {
                    continue;
                };
                let read = GetProcessMemoryInfo(
                    handle,
                    (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>(),
                    size,
                );
                let _ = CloseHandle(handle);
                if read.is_err() {
                    continue;
                }
            }
            let name = process.name.trim_end_matches(".exe").to_owned();
            *programs.entry(name).or_default() += memory.PrivateUsage as u64 / MB;
        }
        let mut programs: Vec<_> = programs.into_iter().filter(|(_, mb)| *mb >= 300).collect();
        programs.sort_by_key(|(name, mb)| (std::cmp::Reverse(*mb), name.clone()));
        programs.truncate(3);
        programs
    }
}
