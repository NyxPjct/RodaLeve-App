//! O som do Windows, pelo WASAPI. Uma linha só leva a voz do microfone até as saídas.

use super::{
    Audio, Device, Mix, Recording, Role, Route, Stream, Way,
    clean::Cleaner,
    pace::{Pace, ROOM, stretch},
    sound::{BLOCK, Changer, RATE},
};
use crate::program;
use std::{
    ffi::c_void,
    io,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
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
    /// O tom de costume de quem fala, em Hz, para cada abertura do microfone já começar certa.
    usual: Arc<AtomicU32>,
}

impl Windows {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            usual: Arc::default(),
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
        program::start_with_windows(on)
    }

    fn open(&self, route: &Route, mix: Mix) -> io::Result<Box<dyn Stream>> {
        let (route, usual) = (route.clone(), Arc::clone(&self.usual));
        let live = Live::start(mix, move |shared, ready| {
            carry(&route, &usual, shared, ready)
        })?;
        Ok(Box::new(live))
    }

    fn record(&self, mic: &str, seconds: usize) -> io::Result<Box<dyn Recording>> {
        let mic = mic.to_owned();
        let none = Mix {
            sound: Default::default(),
            clean: false,
        };
        let live = Live::start(none, move |shared, ready| {
            write_down(&mic, seconds * RATE, shared, ready);
        })?;
        Ok(Box::new(live))
    }

    fn play(&self, speaker: &str, phrase: Arc<[f32]>, mix: Mix) -> io::Result<Box<dyn Stream>> {
        let (speaker, usual) = (speaker.to_owned(), Arc::clone(&self.usual));
        let live = Live::start(mix, move |shared, ready| {
            say_again(&speaker, &phrase, &usual, shared, ready);
        })?;
        Ok(Box::new(live))
    }
}

/// O que a linha da voz e o resto do programa dividem.
struct Shared {
    stop: AtomicBool,
    dead: AtomicBool,
    level: AtomicU32,
    mix: Mutex<Mix>,
    /// A frase que está sendo gravada.
    said: Mutex<Vec<f32>>,
}

/// Avisa quem pediu que os aparelhos abriram, ou por que não.
type Ready = mpsc::Sender<windows::core::Result<()>>;

impl Shared {
    /// O volume de um bloco. Desce devagar, para a boca na tela não piscar.
    fn show(&self, block: &[f32]) {
        let loudest = block.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
        let before = f32::from_bits(self.level.load(Relaxed));
        let level = loudest.min(1.0).max(before * 0.93);
        self.level.store(level.to_bits(), Relaxed);
    }
}

struct Live {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Live {
    /// Abre uma linha só para `work` e espera os aparelhos responderem.
    fn start(mix: Mix, work: impl FnOnce(&Shared, &Ready) + Send + 'static) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            level: AtomicU32::new(0),
            mix: Mutex::new(mix),
            said: Mutex::default(),
        });
        let (ready, answer) = mpsc::channel();
        let theirs = Arc::clone(&shared);
        let thread = thread::Builder::new().name("voz".into()).spawn(move || {
            enter();
            work(&theirs, &ready);
            theirs.dead.store(true, Relaxed);
        })?;
        let live = Self {
            shared,
            thread: Some(thread),
        };
        // Um fone sem fio leva alguns segundos para abrir o microfone.
        match answer.recv_timeout(Duration::from_secs(8)) {
            Ok(Ok(())) => Ok(live),
            Ok(Err(error)) => Err(explain(error)),
            Err(_) => Err(io::Error::other("o aparelho de som não respondeu")),
        }
    }

    fn end(&mut self) {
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

impl Recording for Live {
    fn level(&self) -> f32 {
        Stream::level(self)
    }
    fn is_alive(&self) -> bool {
        Stream::is_alive(self)
    }
    fn finish(mut self: Box<Self>) -> Vec<f32> {
        self.end();
        std::mem::take(&mut *lock(&self.shared.said))
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Stream for Live {
    fn set(&self, mix: Mix) {
        *lock(&self.shared.mix) = mix;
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
        self.end();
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

    /// Quantas amostras ainda não tocaram.
    fn waiting(&self) -> windows::core::Result<usize> {
        // SAFETY: só pergunta ao cliente, que está vivo.
        Ok(unsafe { self.client.GetCurrentPadding() }? as usize)
    }

    fn say(&mut self, block: &[f32; BLOCK]) -> windows::core::Result<()> {
        let waiting = self.waiting()?;
        let step = self.pace.next(waiting);
        let frames = step.silence + step.samples;
        if frames == 0 || waiting + frames > self.room {
            return Ok(());
        }
        let silence = std::iter::repeat_n(0.0, step.silence);
        self.put(frames, silence.chain(stretch(block, step.samples)))
    }

    /// Põe `frames` amostras na fila, que precisa ter lugar para elas.
    fn put(&self, frames: usize, sound: impl Iterator<Item = f32>) -> windows::core::Result<()> {
        // SAFETY: escreve só no pedaço pedido, que tem duas amostras por quadro.
        unsafe {
            let data = self.render.GetBuffer(frames as u32)?.cast::<[f32; 2]>();
            let out = std::slice::from_raw_parts_mut(data, frames);
            out.fill([0.0; 2]);
            for (out, x) in out.iter_mut().zip(sound) {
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

/// A voz de uma pessoa: limpa o barulho, muda o som e lembra o tom de costume.
struct Voicer<'a> {
    cleaner: Cleaner,
    changer: Changer,
    usual: &'a AtomicU32,
}

impl<'a> Voicer<'a> {
    fn new(mix: Mix, usual: &'a AtomicU32) -> Self {
        let known = Some(f32::from_bits(usual.load(Relaxed))).filter(|hz| *hz > 0.0);
        Self {
            cleaner: Cleaner::new(mix.clean),
            changer: Changer::new(mix.sound, known),
            usual,
        }
    }
    fn process(&mut self, block: &mut [f32; BLOCK], mix: Mix) {
        self.changer.set(mix.sound);
        self.cleaner.process(block, mix.clean);
        self.changer.process(block);
        if let Some(hz) = self.changer.usual() {
            self.usual.store(hz.to_bits(), Relaxed);
        }
    }
}

/// Diz a quem pediu se abriu. `None`: não abriu, ou ninguém espera mais.
fn opened<T>(ready: &Ready, result: windows::core::Result<T>) -> Option<T> {
    let (answer, opened) = match result {
        Ok(opened) => (Ok(()), Some(opened)),
        Err(error) => (Err(error), None),
    };
    ready.send(answer).ok()?;
    opened
}

/// Chama `each` com cada bloco do microfone, até pedirem para parar, ele sumir ou `each` devolver `false`.
fn hear(
    ear: &Ear,
    shared: &Shared,
    mut each: impl FnMut(&mut [f32; BLOCK]) -> windows::core::Result<bool>,
) -> windows::core::Result<()> {
    let mut heard: Vec<f32> = Vec::with_capacity(RATE);
    let mut last = Instant::now();
    while !shared.stop.load(Relaxed) {
        // SAFETY: o aviso vive tanto quanto `ear`.
        let woke = unsafe { WaitForSingleObject(ear.event.0, 200) };
        ear.read(&mut heard)?;
        if woke == WAIT_OBJECT_0 && !heard.is_empty() {
            last = Instant::now();
        } else if last.elapsed() > DEAD {
            return Ok(());
        }
        let (blocks, _) = heard.as_chunks_mut::<BLOCK>();
        let done = blocks.as_flattened().len();
        for block in blocks {
            shared.show(block);
            if !each(block)? {
                return Ok(());
            }
        }
        heard.drain(..done);
    }
    Ok(())
}

/// Leva a voz até pedirem para parar ou um aparelho sumir.
fn carry(route: &Route, usual: &AtomicU32, shared: &Shared, ready: &Ready) {
    let open = || {
        let ear = Ear::open(&route.mic)?;
        let mouths = route.to.iter().map(|id| Mouth::open(id)).collect();
        let mouths: Vec<Mouth> = windows::core::Result::from(mouths)?;
        // SAFETY: o cliente acabou de ser preparado.
        unsafe { ear.client.Start() }?;
        windows::core::Result::Ok((ear, mouths))
    };
    let Some((ear, mut mouths)) = opened(ready, open()) else {
        return;
    };
    let _priority = Priority::new();
    let mut voicer = Voicer::new(*lock(&shared.mix), usual);
    let passed = hear(&ear, shared, |block| {
        let mix = *lock(&shared.mix);
        voicer.process(block, mix);
        for mouth in &mut mouths {
            mouth.say(block)?;
        }
        Ok(true)
    });
    if let Err(error) = passed {
        tracing::warn!("a voz parou: {error}");
    }
}

/// Anota o que a pessoa diz, por no máximo `most` amostras.
fn write_down(mic: &str, most: usize, shared: &Shared, ready: &Ready) {
    let open = || {
        let ear = Ear::open(mic)?;
        // SAFETY: o cliente acabou de ser preparado.
        unsafe { ear.client.Start() }?;
        windows::core::Result::Ok(ear)
    };
    let Some(ear) = opened(ready, open()) else {
        return;
    };
    let result = hear(&ear, shared, |block| {
        let mut said = lock(&shared.said);
        said.extend_from_slice(block);
        Ok(said.len() < most)
    });
    if let Err(error) = result {
        tracing::warn!("a gravação parou: {error}");
    }
}

/// Toca uma frase gravada, mudada, e o eco que sobra dela.
fn say_again(speaker: &str, phrase: &[f32], usual: &AtomicU32, shared: &Shared, ready: &Ready) {
    /// O eco de uma catedral leva uns segundos. Em blocos.
    const TAIL: usize = 400;
    /// Depois deste tempo sem som, não vem mais eco nenhum.
    const QUIET: usize = 40;
    /// Quanto fica na fila: aqui não há pressa, e uma travada do PC não corta a frase.
    const AHEAD: usize = 6 * BLOCK;
    let Some(mouth) = opened(ready, Mouth::open(speaker)) else {
        return;
    };
    let _priority = Priority::new();
    let mut voicer = Voicer::new(*lock(&shared.mix), usual);
    let silence = [0.0; BLOCK];
    let (blocks, _) = phrase.as_chunks::<BLOCK>();
    let mut quiet = 0;
    let mut say = || {
        for (i, block) in blocks.iter().chain([&silence; TAIL]).enumerate() {
            // A caixa de som dita o ritmo.
            while mouth.waiting()? > AHEAD {
                if shared.stop.load(Relaxed) {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(3));
            }
            let mut block = *block;
            shared.show(&block);
            let mix = *lock(&shared.mix);
            voicer.process(&mut block, mix);
            mouth.put(BLOCK, block.into_iter())?;
            let heard = i < blocks.len() || block.iter().any(|x| x.abs() > 1e-3);
            quiet = if heard { 0 } else { quiet + 1 };
            if quiet > QUIET {
                break;
            }
        }
        windows::core::Result::Ok(())
    };
    if let Err(error) = say() {
        tracing::warn!("a frase parou: {error}");
    }
}
