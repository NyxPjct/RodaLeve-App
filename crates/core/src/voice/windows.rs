//! O som do Windows, pelo WASAPI. Uma linha só leva a voz do microfone até as saídas.

use super::{
    Audio, Device, Role, Route, Stream, Way,
    pace::{Pace, ROOM, stretch},
    sound::{BLOCK, Changer, RATE, Sound},
};
use crate::{
    monster::{OWN_NAME, start_command, startup},
    system::{self, RUN, Slot, System},
};
use std::{
    ffi::c_void,
    io,
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::{PKEY_Device_FriendlyName, PKEY_DeviceInterface_FriendlyName},
        Foundation::{
            CloseHandle, E_ACCESSDENIED, ERROR_NOT_FOUND, HANDLE, PROPERTYKEY, WAIT_OBJECT_0,
        },
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AudioSessionStateActive, DEVICE_STATE_ACTIVE,
            EDataFlow, ERole, IAudioCaptureClient, IAudioClient, IAudioRenderClient,
            IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
            IMMEndpoint, MMDeviceEnumerator, WAVEFORMATEX, eAll, eCapture, eCommunications,
            eConsole, eMultimedia, eRender,
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance, CoIncrementMTAUsage, CoTaskMemFree, STGM_READ},
            Threading::{
                AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW,
                GetCurrentProcessId, GetCurrentThread, SetThreadInformation,
                THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED,
                THREAD_POWER_THROTTLING_STATE, ThreadPowerThrottling, WaitForSingleObject,
            },
            Variant::VT_LPWSTR,
        },
        UI::Shell::PropertiesSystem::IPropertyStore,
    },
    core::{GUID, HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, PWSTR, w},
};

/// O nome que o Windows mostra nas duas pontas do microfone virtual da VB-Audio.
const CABLE: &str = "VB-Audio Virtual Cable";
/// `WAVE_FORMAT_IEEE_FLOAT`.
const FLOAT: u16 = 3;
/// Sem nada do microfone por este tempo, ele parou (o PC dormiu, o fone desligou).
const DEAD: Duration = Duration::from_secs(4);

pub struct Windows {
    start: Instant,
}

impl Windows {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for Windows {
    fn default() -> Self {
        Self::new()
    }
}

/// Deixa qualquer linha do programa falar com o som do Windows, até o fim.
fn enter() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // SAFETY: só conta mais um uso; nunca é devolvido.
        if let Err(error) = unsafe { CoIncrementMTAUsage() } {
            tracing::warn!("som do Windows: {error}");
        }
    });
}

fn enumerator() -> io::Result<IMMDeviceEnumerator> {
    enter();
    // SAFETY: cria um objeto comum do Windows.
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?)
}

/// Copia um texto que o Windows criou e devolve a memória dele.
fn text(text: PWSTR) -> String {
    // SAFETY: o texto veio do Windows, termina em zero e é devolvido uma vez só.
    unsafe {
        let copy = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0 as *const c_void));
        copy
    }
}

/// Um texto da ficha do aparelho. Vazio: não está lá.
fn property(store: &IPropertyStore, key: &PROPERTYKEY) -> windows::core::Result<String> {
    // SAFETY: o texto só é lido quando o tipo diz que há um, e o valor vive até o fim da função.
    unsafe {
        let value = store.GetValue(key)?;
        let inside = &value.Anonymous.Anonymous;
        if inside.vt != VT_LPWSTR || inside.Anonymous.pwszVal.is_null() {
            return Ok(String::new());
        }
        Ok(String::from_utf16_lossy(inside.Anonymous.pwszVal.as_wide()))
    }
}

fn flow(way: Way) -> EDataFlow {
    match way {
        Way::In => eCapture,
        Way::Out => eRender,
    }
}

fn describe(device: &IMMDevice) -> io::Result<Device> {
    // SAFETY: só pergunta ao aparelho, que está vivo.
    unsafe {
        let id = text(device.GetId()?);
        let is_mic = device.cast::<IMMEndpoint>()?.GetDataFlow()? == eCapture;
        let store: IPropertyStore = device.OpenPropertyStore(STGM_READ)?;
        let name = property(&store, &PKEY_Device_FriendlyName)?;
        // O nome que a pessoa pode trocar não conta.
        let maker = property(&store, &PKEY_DeviceInterface_FriendlyName).unwrap_or_default();
        Ok(Device {
            id,
            cable: maker.contains(CABLE),
            name,
            way: if is_mic { Way::In } else { Way::Out },
        })
    }
}

fn find(id: &str) -> io::Result<IMMDevice> {
    // SAFETY: o texto vive até o fim da chamada.
    Ok(unsafe { enumerator()?.GetDevice(&HSTRING::from(id)) }?)
}

/// A troca do aparelho principal, que o painel de som do Windows também usa. A Microsoft não a documenta.
#[repr(C)]
struct PolicyTable {
    base: IUnknown_Vtbl,
    others: [usize; 10],
    set_default: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

fn set_default(id: &str, roles: &[ERole]) -> windows::core::Result<()> {
    enter();
    let id = HSTRING::from(id);
    // SAFETY: a tabela é a mesma desde o Windows 7, e o objeto só é usado se responder por ela. O ponteiro
    // que `query` devolve passa a ser de `config`, que o solta.
    unsafe {
        let client: IUnknown = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let mut config = std::ptr::null_mut();
        client.query(&POLICY_CONFIG, &mut config).ok()?;
        let config = IUnknown::from_raw(config);
        let table = *config.as_raw().cast::<*const PolicyTable>();
        roles.iter().try_for_each(|&role| {
            ((*table).set_default)(config.as_raw(), PCWSTR(id.as_ptr()), role).ok()
        })
    }
}

/// O que deu errado, com o que a pessoa pode fazer.
fn explain(error: windows::core::Error) -> io::Error {
    let code = error.code();
    if code == E_ACCESSDENIED {
        io::Error::other(
            "o acesso ao microfone está bloqueado. Abra Configurações, Privacidade, Microfone, e \
             permita para os aplicativos da área de trabalho",
        )
    } else if code == AUDCLNT_E_DEVICE_IN_USE {
        io::Error::other("outro programa está usando o aparelho de som só para ele")
    } else {
        error.into()
    }
}

impl Audio for Windows {
    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn devices(&self) -> io::Result<Vec<Device>> {
        // SAFETY: só lê a lista.
        let mut devices: Vec<Device> = unsafe {
            let all = enumerator()?.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE)?;
            // Um aparelho pode sair da tomada no meio da lista.
            (0..all.GetCount()?)
                .filter_map(|i| describe(&all.Item(i).ok()?).ok())
                .collect()
        };
        // O microfone virtual tem também uma entrada de 16 canais, que não serve.
        devices.sort_by_key(|device| device.cable && device.name.contains("16"));
        Ok(devices)
    }

    fn current(&self, way: Way, role: Role) -> io::Result<Option<String>> {
        let role = match role {
            Role::Everyday => eConsole,
            Role::Talk => eCommunications,
        };
        // SAFETY: só pergunta.
        match unsafe { enumerator()?.GetDefaultAudioEndpoint(flow(way), role) } {
            // SAFETY: idem.
            Ok(device) => Ok(Some(text(unsafe { device.GetId() }?))),
            Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn set_default(&self, id: &str, role: Role) -> io::Result<()> {
        let roles: &[ERole] = match role {
            Role::Everyday => &[eConsole, eMultimedia],
            Role::Talk => &[eCommunications],
        };
        Ok(set_default(id, roles)?)
    }

    fn is_heard(&self, id: &str) -> io::Result<bool> {
        // SAFETY: só pergunta quem está usando o aparelho.
        unsafe {
            let manager: IAudioSessionManager2 = find(id)?.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for i in 0..sessions.GetCount()? {
                let Ok(session) = sessions.GetSession(i) else {
                    continue;
                };
                let theirs = || {
                    let id = session.cast::<IAudioSessionControl2>()?.GetProcessId()?;
                    windows::core::Result::Ok(id != GetCurrentProcessId())
                };
                if session.GetState()? == AudioSessionStateActive && theirs().unwrap_or(true) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn start_with_windows(&self, on: bool) -> io::Result<()> {
        let program = start_command(&std::env::current_exe()?);
        let system = system::Windows;
        // Com o Modo Monstro ligado, o programa já abre.
        let opens = system.read(&startup())?.as_ref() == Some(&program);
        let slot = Slot::User {
            key: RUN.to_owned(),
            name: OWN_NAME.to_owned(),
        };
        system.write(&slot, (on && !opens).then_some(&program))
    }

    fn open(&self, route: &Route, sound: Sound) -> io::Result<Box<dyn Stream>> {
        let shared = Arc::new(Shared::default());
        let (ready, answer) = mpsc::channel();
        let (route, theirs) = (route.clone(), Arc::clone(&shared));
        let thread = thread::Builder::new()
            .name("voz".into())
            .spawn(move || carry(&route, sound, &theirs, &ready))?;
        let live = Live {
            shared,
            thread: Some(thread),
        };
        // Um fone sem fio leva alguns segundos para abrir o microfone.
        match answer.recv_timeout(Duration::from_secs(8)) {
            Ok(Ok(())) => Ok(Box::new(live)),
            Ok(Err(error)) => Err(explain(error)),
            Err(_) => Err(io::Error::other("o aparelho de som não respondeu")),
        }
    }
}

/// O que a linha da voz e o resto do programa dividem.
#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    dead: AtomicBool,
    level: AtomicU32,
    sound: Mutex<Option<Sound>>,
}

struct Live {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Stream for Live {
    fn set(&self, sound: Sound) {
        let next = &self.shared.sound;
        *next.lock().unwrap_or_else(PoisonError::into_inner) = Some(sound);
    }
    fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Relaxed))
    }
    fn is_alive(&self) -> bool {
        !self.shared.dead.load(Relaxed) && self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            // Espera devolver os aparelhos, mas nunca prende o programa em um driver travado.
            let start = Instant::now();
            while !thread.is_finished() && start.elapsed() < Duration::from_secs(2) {
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// Um aviso do Windows, fechado no fim.
struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: criado por esta linha e fechado uma vez.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Pede ao Windows para esta linha não esperar a vez atrás do jogo.
struct Priority(Option<HANDLE>);
impl Priority {
    fn new() -> Self {
        let mut task = 0;
        // SAFETY: os valores vivem até o fim das chamadas.
        unsafe {
            // Sem isto, o Windows 11 pode pôr a linha em economia de energia com o jogo na frente.
            let full = THREAD_POWER_THROTTLING_STATE {
                Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
                ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
                StateMask: 0,
            };
            let _ = SetThreadInformation(
                GetCurrentThread(),
                ThreadPowerThrottling,
                (&raw const full).cast(),
                size_of_val(&full) as u32,
            );
            Self(AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task).ok())
        }
    }
}
impl Drop for Priority {
    fn drop(&mut self) {
        if let Some(handle) = self.0 {
            // SAFETY: veio da chamada acima, nesta mesma linha.
            let _ = unsafe { AvRevertMmThreadCharacteristics(handle) };
        }
    }
}

fn format(channels: u16) -> WAVEFORMATEX {
    let frame = 4 * channels;
    WAVEFORMATEX {
        wFormatTag: FLOAT,
        nChannels: channels,
        nSamplesPerSec: RATE as u32,
        nAvgBytesPerSec: RATE as u32 * u32::from(frame),
        nBlockAlign: frame,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

/// O Windows converte do formato do aparelho para o nosso, e de volta.
const CONVERT: u32 = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;

/// Amostras em unidades de 100 ns.
const fn length(samples: usize) -> i64 {
    samples as i64 * 10_000_000 / RATE as i64
}

struct Ear {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    event: Event,
}

impl Ear {
    fn open(id: &str) -> windows::core::Result<Self> {
        // SAFETY: os valores vivem até o fim das chamadas, e o aviso, tanto quanto o cliente.
        unsafe {
            let client: IAudioClient = device(id)?.Activate(CLSCTX_ALL, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                CONVERT | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                length(20 * BLOCK),
                0,
                &format(1),
                None,
            )?;
            let event = Event(CreateEventW(None, false, false, None)?);
            client.SetEventHandle(event.0)?;
            let capture = client.GetService()?;
            Ok(Self {
                client,
                capture,
                event,
            })
        }
    }

    /// Junta em `heard` tudo o que o microfone já ouviu.
    fn read(&self, heard: &mut Vec<f32>) -> windows::core::Result<()> {
        // SAFETY: o pedaço emprestado é lido inteiro antes de ser devolvido.
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let frames_len = frames as usize;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    heard.resize(heard.len() + frames_len, 0.0);
                } else {
                    heard.extend_from_slice(std::slice::from_raw_parts(
                        data.cast::<f32>(),
                        frames_len,
                    ));
                }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(())
    }
}

struct Mouth {
    client: IAudioClient,
    render: IAudioRenderClient,
    room: usize,
    pace: Pace,
}

impl Mouth {
    fn open(id: &str) -> windows::core::Result<Self> {
        // SAFETY: os valores vivem até o fim das chamadas.
        unsafe {
            let client: IAudioClient = device(id)?.Activate(CLSCTX_ALL, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                CONVERT,
                length(ROOM),
                0,
                &format(2),
                None,
            )?;
            let render = client.GetService()?;
            let room = client.GetBufferSize()? as usize;
            client.Start()?;
            Ok(Self {
                client,
                render,
                room,
                pace: Pace::new(),
            })
        }
    }

    fn say(&mut self, block: &[f32; BLOCK]) -> windows::core::Result<()> {
        // SAFETY: escreve só no pedaço pedido, que tem duas amostras por quadro.
        unsafe {
            let waiting = self.client.GetCurrentPadding()? as usize;
            let step = self.pace.next(waiting);
            let frames = step.silence + step.samples;
            if frames == 0 || waiting + frames > self.room {
                return Ok(());
            }
            let data = self.render.GetBuffer(frames as u32)?.cast::<[f32; 2]>();
            let out = std::slice::from_raw_parts_mut(data, frames);
            let (silence, voice) = out.split_at_mut(step.silence);
            silence.fill([0.0; 2]);
            for (out, x) in voice.iter_mut().zip(stretch(block, step.samples)) {
                *out = [x; 2];
            }
            self.render.ReleaseBuffer(frames as u32, 0)
        }
    }
}

fn device(id: &str) -> windows::core::Result<IMMDevice> {
    // SAFETY: cria um objeto comum do Windows, e o texto vive até o fim da chamada.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDevice(&HSTRING::from(id))
    }
}

/// Leva a voz até pedirem para parar ou um aparelho sumir.
fn carry(
    route: &Route,
    sound: Sound,
    shared: &Shared,
    ready: &mpsc::Sender<windows::core::Result<()>>,
) {
    enter();
    let open = || {
        let ear = Ear::open(&route.mic)?;
        let mouths = route.to.iter().map(|id| Mouth::open(id)).collect();
        let mouths: Vec<Mouth> = windows::core::Result::from(mouths)?;
        // SAFETY: o cliente acabou de ser preparado.
        unsafe { ear.client.Start() }?;
        windows::core::Result::Ok((ear, mouths))
    };
    let (ear, mut mouths) = match open() {
        Ok(opened) => opened,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    let _priority = Priority::new();
    if let Err(error) = pass(&ear, &mut mouths, sound, shared) {
        tracing::warn!("a voz parou: {error}");
    }
    shared.dead.store(true, Relaxed);
}

fn pass(
    ear: &Ear,
    mouths: &mut [Mouth],
    sound: Sound,
    shared: &Shared,
) -> windows::core::Result<()> {
    let mut changer = Changer::new(sound);
    let mut heard: Vec<f32> = Vec::with_capacity(RATE);
    let mut last = Instant::now();
    let mut level = 0.0_f32;
    while !shared.stop.load(Relaxed) {
        // SAFETY: o aviso vive tanto quanto `ear`.
        let woke = unsafe { WaitForSingleObject(ear.event.0, 200) };
        ear.read(&mut heard)?;
        if woke == WAIT_OBJECT_0 && !heard.is_empty() {
            last = Instant::now();
        } else if last.elapsed() > DEAD {
            return Ok(());
        }
        if let Ok(mut next) = shared.sound.try_lock()
            && let Some(sound) = next.take()
        {
            changer.set(sound);
        }
        let (blocks, _) = heard.as_chunks_mut::<BLOCK>();
        let done = blocks.as_flattened().len();
        for block in blocks {
            let loudest = block.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
            // Desce devagar, para a barrinha não piscar.
            level = loudest.min(1.0).max(level * 0.93);
            changer.process(block);
            for mouth in &mut *mouths {
                mouth.say(block)?;
            }
        }
        heard.drain(..done);
        shared.level.store(level.to_bits(), Relaxed);
    }
    Ok(())
}
