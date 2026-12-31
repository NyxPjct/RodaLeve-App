//! Só para os testes: lista os aparelhos de som, toca um tom, grava, e liga o modificador de voz sem tela.
//!
//! `som lista` · `som toca <aparelho> <Hz> <segundos>` · `som grava <aparelho> <segundos> <arquivo.f32>` ·
//! `som ouve <voz> <segundos>` · `som liga <voz> <segundos> <pasta>`

#[cfg(not(windows))]
fn main() {
    eprintln!("só no Windows");
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use rodaleve_core::voice::{Audio, Kind, Role, Voice, Way, Windows};
    use std::{
        path::PathBuf,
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
    let kind = |name: &str| serde_json::from_value::<Kind>(name.into());
    let run = |voice: &Voice, seconds: &str| -> Result<(), Box<dyn std::error::Error>> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(seconds.parse()?) {
            voice.tick();
            let view = voice.view();
            println!(
                "ligado {} no ar {} ouvindo {} volume {:.2} usando {:?} problema {:?}",
                view.on, view.live, view.hearing, view.level, view.using, view.problem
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
                    "{:?} | {} | cabo {} | principal {} | conversas {}",
                    device.way,
                    device.name,
                    device.cable,
                    role(Role::Everyday).as_ref() == Some(&device.id),
                    role(Role::Talk).as_ref() == Some(&device.id),
                );
            }
        }
        ["toca", name, hz, seconds] => {
            raw::play(&find(name, Way::Out)?, hz.parse()?, seconds.parse()?)?
        }
        ["grava", name, seconds, file] => {
            let sound = raw::record(&find(name, Way::In)?, seconds.parse()?)?;
            let bytes: Vec<u8> = sound.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(file, bytes)?;
        }
        ["ouve", name, seconds] => {
            let folder = std::env::temp_dir().join(format!("som-{}", std::process::id()));
            let voice = Voice::new(Box::new(audio), folder);
            voice.choose(kind(name)?, 0)?;
            voice.hear(true)?;
            run(&voice, seconds)?;
        }
        ["liga", name, seconds, folder] => {
            let voice = Voice::new(Box::new(audio), PathBuf::from(folder));
            voice.choose(kind(name)?, 0)?;
            voice.set_on(true)?;
            run(&voice, seconds)?;
        }
        _ => return Err("não entendi".into()),
    }
    Ok(())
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
            System::Com::{CLSCTX_ALL, CoCreateInstance},
        },
        core::{HSTRING, Result},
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
