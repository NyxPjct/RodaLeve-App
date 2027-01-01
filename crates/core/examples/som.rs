//! Só para os testes: lista os aparelhos de som, toca um tom, grava, e liga o modificador de voz sem tela.
//!
//! `som lista` · `som toca <aparelho> <Hz> <segundos>` · `som grava <aparelho> <segundos> <arquivo.f32>` ·
//! `som principal <aparelho>` · `som velocidade <aparelho> <Hz>` · `som ouve <voz> <segundos>` ·
//! `som liga <voz> <segundos> <pasta>` · `som frase <voz> <segundos>`

#[cfg(not(windows))]
fn main() {
    eprintln!("só no Windows");
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use smoothvoicer_core::voice::{Audio, PhraseView, Role, Voice, Way, Windows};
    use std::{
        path::Path,
        thread::sleep,
        time::{Duration, Instant},
    };

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let audio = Windows::new();
    let find = |name: &str, way: Way| {
        let devices = audio.devices()?;
        let found = devices
            .iter()
            .find(|d| d.way == way && d.name.contains(name));
        found
            .map(|d| d.id.clone())
            .ok_or(format!("não achei {name}").into())
            as Result<String, Box<dyn std::error::Error>>
    };
    let run = |voice: &Voice, seconds: &str| -> Result<(), Box<dyn std::error::Error>> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(seconds.parse()?) {
            voice.tick();
            let view = voice.view();
            println!(
                "ligado {} no ar {} ouvindo {} volume {:.2} usando {:?} problema {:?}",
                view.on,
                view.live,
                view.hearing,
                voice.level(),
                view.using,
                view.problem
            );
            sleep(Duration::from_millis(500));
        }
        voice.close();
        Ok(())
    };
    match arguments[..] {
        ["lista"] => {
            for device in audio.devices()? {
                let role = |role| audio.current(device.way, role).ok().flatten();
                println!(
                    "{:?} | {} | cabo {} | principal {} | conversas {} | {} Hz",
                    device.way,
                    device.name,
                    device.cable,
                    role(Role::Everyday).as_ref() == Some(&device.id),
                    role(Role::Talk).as_ref() == Some(&device.id),
                    raw::rate(&device.id)?,
                );
            }
        }
        ["toca", name, hz, seconds] => {
            raw::play(&find(name, Way::Out)?, hz.parse()?, seconds.parse()?)?
        }
        ["grava", name, seconds, file] => {
            let sound = raw::record(&find(name, Way::In)?, seconds.parse()?)?;
            println!("{}", measure(&sound));
            let bytes: Vec<u8> = sound.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(file, bytes)?;
        }
        ["principal", name] => {
            let id = find(name, Way::In)?;
            for role in Role::ALL {
                audio.set_default(&id, role)?;
            }
        }
        ["velocidade", name, hz] => {
            for way in [Way::In, Way::Out] {
                if let Ok(id) = find(name, way) {
                    raw::set_rate(&id, hz.parse()?)?;
                }
            }
        }
        ["ouve", name, seconds] => {
            let folder = std::env::temp_dir().join(format!("som-{}", std::process::id()));
            let voice = Voice::new(Box::new(audio), &folder);
            voice.choose(name)?;
            voice.hear(true)?;
            run(&voice, seconds)?;
        }
        ["liga", name, seconds, folder] => {
            let voice = Voice::new(Box::new(audio), Path::new(folder));
            voice.choose(name)?;
            voice.set_on(true)?;
            run(&voice, seconds)?;
        }
        ["frase", name, seconds] => {
            let folder = std::env::temp_dir().join(format!("som-{}", std::process::id()));
            let voice = Voice::new(Box::new(audio), &folder);
            voice.choose(name)?;
            voice.record()?;
            sleep(Duration::from_secs(seconds.parse()?));
            voice.stop();
            println!("gravada: {:?}", voice.view().phrase);
            voice.play()?;
            let start = Instant::now();
            while voice.view().phrase == PhraseView::Playing {
                sleep(Duration::from_millis(50));
            }
            println!("tocou por {:.1} s", start.elapsed().as_secs_f32());
        }
        _ => return Err("não entendi".into()),
    }
    Ok(())
}

/// O volume, o tom e o maior buraco no meio do som.
#[cfg(windows)]
fn measure(sound: &[f32]) -> String {
    const RATE: usize = 48_000;
    let heard = |x: &f32| x.abs() > 1e-4;
    let (Some(first), Some(last)) = (sound.iter().position(heard), sound.iter().rposition(heard))
    else {
        return format!("mudo por {} amostras", sound.len());
    };
    let sound = &sound[first..=last];
    let volume = (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt();
    // Onde cada silêncio começa e quanto dura, em milésimos de segundo.
    let mut gaps = Vec::new();
    let mut at = 0;
    for gap in sound.split(heard) {
        gaps.push((gap.len() as f32 / 48.0, at as f32 / 48.0));
        at += gap.len() + 1;
    }
    gaps.sort_by(|a, b| b.0.total_cmp(&a.0));
    let gap = gaps.first().map_or(0.0, |gap| gap.0);
    let all: Vec<String> = gaps
        .iter()
        .take_while(|gap| gap.0 > 2.0)
        .take(8)
        .map(|(long, at)| format!("{long:.1} em {at:.0}"))
        .collect();
    // O atraso em que cada pedaço mais se parece com ele mesmo.
    let mut tones: Vec<usize> = sound
        .as_chunks::<4_096>()
        .0
        .iter()
        .filter_map(|part| {
            let alike = |lag: usize| -> f32 {
                let (a, b) = (&part[..2_048], &part[lag..lag + 2_048]);
                let power = |x: &[f32]| x.iter().map(|x| x * x).sum::<f32>();
                a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() / (power(a) * power(b)).sqrt()
            };
            let all: Vec<f32> = (80..1_200).map(alike).collect();
            let best = all.iter().copied().fold(0.0, f32::max);
            (best > 0.5).then(|| 80 + all.iter().position(|x| *x > 0.95 * best).unwrap_or(0))
        })
        .collect();
    tones.sort_unstable();
    let tone = tones.get(tones.len() / 2).map_or(0, |lag| RATE / lag);
    format!(
        "segundos {:.1} volume {volume:.3} tom {tone} buraco {gap:.1} ({})",
        sound.len() as f32 / RATE as f32,
        all.join(", ")
    )
}

/// Tocar e gravar do jeito mais simples, separado do que está sendo testado.
#[cfg(windows)]
mod raw {
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };
    use windows::{
        Win32::{
            Media::Audio::*,
            System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree},
        },
        core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Result},
    };

    const RATE: u32 = 48_000;

    fn open(id: &str) -> Result<IAudioClient> {
        let format = WAVEFORMATEX {
            wFormatTag: 3,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: 4 * RATE,
            nBlockAlign: 4,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = all
                .GetDevice(&HSTRING::from(id))?
                .Activate(CLSCTX_ALL, None)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 5_000_000, 0, &format, None)?;
            Ok(client)
        }
    }

    /// Em quantas amostras por segundo o Windows usa o aparelho.
    pub fn rate(id: &str) -> Result<u32> {
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = all
                .GetDevice(&HSTRING::from(id))?
                .Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let rate = (*format).nSamplesPerSec;
            CoTaskMemFree(Some(format.cast()));
            Ok(rate)
        }
    }

    #[repr(C)]
    struct Policy {
        base: IUnknown_Vtbl,
        before: [usize; 3],
        set_format: unsafe extern "system" fn(
            *mut core::ffi::c_void,
            PCWSTR,
            *const WAVEFORMATEX,
            *const WAVEFORMATEX,
        ) -> HRESULT,
    }

    /// O mesmo que a pessoa faz em Propriedades do aparelho, Avançado.
    pub fn set_rate(id: &str, hz: u32) -> Result<()> {
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 2,
            nSamplesPerSec: hz,
            nAvgBytesPerSec: 4 * hz,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let id = HSTRING::from(id);
        unsafe {
            let client: IUnknown = CoCreateInstance(
                &GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9),
                None,
                CLSCTX_ALL,
            )?;
            let mut config = std::ptr::null_mut();
            let kind = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
            client.query(&kind, &mut config).ok()?;
            let config = IUnknown::from_raw(config);
            let table = *config.as_raw().cast::<*const Policy>();
            ((*table).set_format)(config.as_raw(), PCWSTR(id.as_ptr()), &format, &format).ok()
        }
    }

    /// Um dente de serra, que tem todos os harmônicos, como uma garganta.
    pub fn play(id: &str, hz: f32, seconds: f32) -> Result<()> {
        unsafe {
            let client = open(id)?;
            let render: IAudioRenderClient = client.GetService()?;
            let room = client.GetBufferSize()?;
            client.Start()?;
            let (mut phase, start) = (0.0_f32, Instant::now());
            while start.elapsed() < Duration::from_secs_f32(seconds) {
                let frames = room - client.GetCurrentPadding()?;
                if frames > 0 {
                    let data = render.GetBuffer(frames)?.cast::<f32>();
                    for i in 0..frames as usize {
                        phase = (phase + hz / RATE as f32).fract();
                        *data.add(i) = 0.4 * (phase - 0.5);
                    }
                    render.ReleaseBuffer(frames, 0)?;
                }
                sleep(Duration::from_millis(50));
            }
        }
        Ok(())
    }

    pub fn record(id: &str, seconds: f32) -> Result<Vec<f32>> {
        let mut sound = Vec::new();
        unsafe {
            let client = open(id)?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs_f32(seconds) {
                while capture.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                    capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    let part = std::slice::from_raw_parts(data.cast::<f32>(), frames as usize);
                    let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                    sound.extend(part.iter().map(|x| if silent { 0.0 } else { *x }));
                    capture.ReleaseBuffer(frames)?;
                }
                sleep(Duration::from_millis(20));
            }
        }
        Ok(sound)
    }
}
