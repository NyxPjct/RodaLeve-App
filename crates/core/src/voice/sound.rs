//! Muda a voz: o tom, o tamanho da garganta e os efeitos, em blocos de 10 ms.
//!
//! A voz é cortada em pedaços de dois ciclos da garganta. Eles são colados de novo mais perto ou mais
//! longe, o que muda o tom, e lidos mais rápido ou mais devagar, o que muda o timbre.

use super::{
    effects::{Effects, tremor},
    parts::{Filter, Tape},
};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, f32::consts::TAU};

/// Amostras por segundo.
pub const RATE: usize = 48_000;
/// Amostras em um bloco.
pub const BLOCK: usize = RATE / 100;
/// Quanto a voz sai atrasada, em amostras. É o que dá tempo de ver dois ciclos da voz mais grave.
pub const DELAY: usize = 4 * BLOCK;

/// O ciclo mais longo e o mais curto de uma voz: 75 e 500 Hz.
const LONGEST: usize = RATE / 75;
const SHORTEST: usize = RATE / 500;
/// Sem tom (s, f, x, respiração), os pedaços têm este tamanho.
const BREATH: f32 = 480.0;
/// Os limites da garganta, para um pedaço esticado caber no atraso.
const THROATS: (f32, f32) = (0.7, 1.7);
/// O maior pedaço que sai, do meio até a ponta.
const REACH: i64 = (LONGEST as f32 / THROATS.0) as i64 + 1;
/// Os limites do tom que sai, em Hz.
const TONES: (f32, f32) = (38.0, 900.0);

/// O tom é procurado em uma cópia com menos amostras, que custa bem menos.
const SKIP: usize = 4;
const SLOW_WINDOW: usize = 2 * LONGEST / SKIP;

const MEMORY: usize = 8_192;
const SLOW_MEMORY: usize = MEMORY / SKIP;

/// Abaixo disto não há voz, só o chiado do microfone.
pub(super) const SILENCE: f32 = 1e-6;

/// Como a voz sai. Sem outra explicação, cada número vai de 0, nada, a 1, tudo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    /// Quantos meios-tons a voz sobe. Abaixo de zero, desce.
    pub pitch: f32,
    /// Leva o tom de costume da pessoa, seja qual for, para este, em Hz. A garganta vai junto.
    pub aim: Option<f32>,
    /// O quanto a fala sobe e desce: 0 é um tom só, 1 é como a pessoa fala, 2 exagera.
    pub lively: f32,
    /// Encaixa a fala nas notas de uma escala.
    pub tune: bool,
    /// O tom treme, em meios-tons.
    pub tremor: f32,
    /// Acima de 1, uma garganta menor, como a de uma criança. Abaixo, maior.
    pub throat: f32,
    /// Outra voz junto: uma oitava abaixo, e uma quinta acima.
    pub below: f32,
    pub above: f32,
    pub growl: f32,
    /// Sopro. No máximo, só um sussurro.
    pub whisper: f32,
    /// Um robô falando no lugar da pessoa.
    pub synth: f32,
    /// Voz de extraterrestre, `ring_hz` vezes por segundo.
    pub ring: f32,
    pub ring_hz: f32,
    /// Som de videogame antigo.
    pub crush: f32,
    /// Só passa o que está entre `low` e `high`, em Hz, estourando conforme `drive`.
    pub radio: f32,
    pub low: f32,
    pub high: f32,
    pub drive: f32,
    /// Várias pessoas falando juntas.
    pub crowd: f32,
    /// A voz ondula até `wave` milissegundos, `wave_hz` vezes por segundo.
    pub wave: f32,
    pub wave_hz: f32,
    /// O volume corta, `chop_hz` vezes por segundo.
    pub chop: f32,
    pub chop_hz: f32,
    /// Mais ou menos grave e agudo, em dB.
    pub warm: f32,
    pub bright: f32,
    /// O microfone parece mais perto da boca.
    pub close: f32,
    /// Dentro de uma lata.
    pub metal: f32,
    pub echo: f32,
    pub echo_ms: f32,
    /// O eco de um lugar fechado, e o tamanho dele.
    pub room: f32,
    pub size: f32,
}

impl Default for Sound {
    fn default() -> Self {
        Self::NONE
    }
}

impl Sound {
    /// A voz como ela é.
    pub const NONE: Self = Self {
        pitch: 0.0,
        aim: None,
        lively: 1.0,
        tune: false,
        tremor: 0.0,
        throat: 1.0,
        below: 0.0,
        above: 0.0,
        growl: 0.0,
        whisper: 0.0,
        synth: 0.0,
        ring: 0.0,
        ring_hz: 60.0,
        crush: 0.0,
        radio: 0.0,
        low: 420.0,
        high: 2_900.0,
        drive: 0.5,
        crowd: 0.0,
        wave: 0.0,
        wave_hz: 4.0,
        chop: 0.0,
        chop_hz: 12.0,
        warm: 0.0,
        bright: 0.0,
        close: 0.0,
        metal: 0.0,
        echo: 0.0,
        echo_ms: 260.0,
        room: 0.0,
        size: 0.5,
    };

    /// A mesma voz, com cada número dentro do que o som aguenta. Vale para o que veio da tela ou do disco.
    pub fn tame(self) -> Self {
        let keep = |x: f32, low: f32, high: f32| {
            if x.is_finite() {
                x.clamp(low, high)
            } else {
                low
            }
        };
        let part = |x: f32| keep(x, 0.0, 1.0);
        Self {
            pitch: keep(self.pitch, -24.0, 24.0),
            aim: self.aim.map(|hz| keep(hz, 60.0, 500.0)),
            lively: keep(self.lively, 0.0, 2.0),
            tune: self.tune,
            tremor: keep(self.tremor, 0.0, 3.0),
            throat: keep(self.throat, THROATS.0, THROATS.1),
            below: part(self.below),
            above: part(self.above),
            growl: part(self.growl),
            whisper: part(self.whisper),
            synth: part(self.synth),
            ring: part(self.ring),
            ring_hz: keep(self.ring_hz, 1.0, 2_000.0),
            crush: part(self.crush),
            radio: part(self.radio),
            low: keep(self.low, 20.0, 2_000.0),
            high: keep(self.high, 300.0, 16_000.0),
            drive: part(self.drive),
            crowd: part(self.crowd),
            wave: keep(self.wave, 0.0, 8.0),
            wave_hz: keep(self.wave_hz, 0.1, 20.0),
            chop: part(self.chop),
            chop_hz: keep(self.chop_hz, 0.5, 40.0),
            warm: keep(self.warm, -12.0, 12.0),
            bright: keep(self.bright, -12.0, 12.0),
            close: part(self.close),
            metal: part(self.metal),
            echo: part(self.echo),
            echo_ms: keep(self.echo_ms, 20.0, 1_000.0),
            room: part(self.room),
            size: part(self.size),
        }
    }

    /// O tom e a garganta ficam como vieram?
    fn is_plain(&self) -> bool {
        let same = Self::NONE;
        self.pitch == same.pitch
            && self.aim.is_none()
            && self.lively == same.lively
            && !self.tune
            && self.tremor == same.tremor
            && self.throat == same.throat
            && self.below == same.below
            && self.above == same.above
    }
}

/// O tom em que a pessoa costuma falar.
#[derive(Clone, Copy)]
struct Usual {
    /// Em oitavas, porque é assim que o ouvido mede.
    octaves: f32,
    /// Em quantos blocos com voz ele se apoia.
    heard: f32,
}

impl Usual {
    /// Ainda sem ouvir ninguém: entre um homem e uma mulher.
    const GUESS: f32 = 150.0;

    fn new(known: Option<f32>) -> Self {
        Self {
            octaves: known.unwrap_or(Self::GUESS).clamp(75.0, 500.0).log2(),
            heard: if known.is_some() { 300.0 } else { 3.0 },
        }
    }
    fn hear(&mut self, hz: f32) {
        // Depois de uns segundos de fala, só uma mudança que dura muda o costume.
        self.heard = (self.heard + 1.0).min(600.0);
        self.octaves += (hz.log2() - self.octaves).clamp(-0.5, 0.5) / self.heard;
    }
    fn hz(&self) -> f32 {
        self.octaves.exp2()
    }
}

/// A nota da escala mais perto de `hz`.
fn note(hz: f32) -> f32 {
    /// Os meios-tons de uma escala menor.
    const SCALE: [f32; 8] = [0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0, 12.0];
    let from_a = 12.0 * (hz / 110.0).log2();
    let octave = (from_a / 12.0).floor() * 12.0;
    let near = |a: &&f32, b: &&f32| {
        let far = |note: f32| (from_a - octave - note).abs();
        far(**a).total_cmp(&far(**b))
    };
    let best = SCALE.iter().min_by(near).copied().unwrap_or(0.0);
    110.0 * ((octave + best) / 12.0).exp2()
}

/// O meio de um pedaço da voz.
#[derive(Clone, Copy)]
struct Mark {
    at: f64,
    /// Tamanho do ciclo ali.
    cycle: f32,
    voiced: bool,
}

/// Uma das vozes que saem juntas.
#[derive(Clone, Copy)]
struct Layer {
    /// Em relação à voz principal: meios-tons e garganta.
    pitch: f32,
    throat: f32,
    /// O meio do próximo pedaço que sai.
    next: f64,
}

pub struct Changer {
    sound: Sound,
    /// Quantas amostras já entraram.
    time: i64,
    input: Tape,
    slow: Tape,
    smooth: [Filter; 2],
    /// O ciclo da voz em cada bloco, do mais velho para o mais novo.
    cycles: VecDeque<(i64, Option<f32>)>,
    usual: Usual,
    marks: VecDeque<Mark>,
    out: Tape,
    /// A principal, a de baixo e a de cima.
    layers: [Layer; 3],
    /// Quanto da voz passa sem mudar o tom, de 0 a 1.
    plain: f32,
    effects: Effects,
    /// Há quantas amostras esta voz entrou.
    age: usize,
    /// As vozes de antes, com o eco que ainda sobra nelas, e há quantas amostras saíram.
    leaving: VecDeque<(Effects, usize)>,
    /// Há quantos blocos só entra silêncio.
    quiet: usize,
}

/// Quanto dura a passagem de uma voz para outra, em amostras.
const FADE: usize = 3 * BLOCK;
/// Por quanto tempo o eco da voz de antes ainda soa.
const TAIL: usize = 120 * BLOCK;

impl Changer {
    /// `usual`: o tom de costume da pessoa, em Hz, se já se sabe.
    pub fn new(sound: Sound, usual: Option<f32>) -> Self {
        let sound = sound.tame();
        let layer = |pitch, throat| Layer {
            pitch,
            throat,
            next: REACH as f64,
        };
        Self {
            sound,
            time: 0,
            input: Tape::new(MEMORY),
            slow: Tape::new(SLOW_MEMORY),
            smooth: [Filter::low(900.0); 2],
            cycles: VecDeque::new(),
            usual: Usual::new(usual),
            marks: VecDeque::from([Mark {
                at: 0.0,
                cycle: BREATH,
                voiced: false,
            }]),
            out: Tape::new(MEMORY),
            layers: [layer(0.0, 1.0), layer(-12.0, 0.88), layer(7.0, 1.06)],
            plain: f32::from(u8::from(sound.is_plain())),
            effects: Effects::new(&sound),
            age: FADE,
            leaving: VecDeque::new(),
            quiet: 0,
        }
    }

    /// O tom em que a pessoa costuma falar, em Hz. `None`: ainda falou pouco.
    pub fn usual(&self) -> Option<f32> {
        (self.usual.heard > 50.0).then(|| self.usual.hz())
    }

    /// Troca de voz, sem estalar.
    pub fn set(&mut self, sound: Sound) {
        let sound = sound.tame();
        if sound == self.sound {
            return;
        }
        self.sound = sound;
        let before = std::mem::replace(&mut self.effects, Effects::new(&sound));
        self.leaving.push_back((before, 0));
        // Trocando muito depressa, as mais velhas já quase não se ouvem.
        if self.leaving.len() > 3 {
            self.leaving.pop_front();
        }
        self.age = 0;
    }

    /// Muda um bloco no lugar.
    pub fn process(&mut self, block: &mut [f32; BLOCK]) {
        self.listen(block);
        self.time += BLOCK as i64;
        // O eco de uma catedral ainda dura uns segundos depois da fala.
        if self.quiet > 500 {
            block.fill(0.0);
            self.skip();
            return;
        }
        let cycle = self.find_cycle();
        if let Some(cycle) = cycle {
            self.usual.hear(RATE as f32 / cycle);
        }
        let middle = self.time - (SLOW_WINDOW * SKIP / 2) as i64;
        self.cycles.push_back((middle, cycle));
        self.follow();
        self.paste();
        const STEP: f32 = 1.0 / FADE as f32;
        let plain = f32::from(u8::from(self.sound.is_plain()));
        for (i, x) in block.iter_mut().enumerate() {
            let now = self.time - (BLOCK - i) as i64;
            let changed = self.out.take(now);
            self.plain += (plain - self.plain).clamp(-STEP, STEP);
            let same = self.input.at(now - DELAY as i64);
            let voice = changed + (same - changed) * self.plain;
            // Quem muda aos poucos é o que entra em cada uma, para um eco não começar nem acabar de repente.
            let part = (self.age as f32 * STEP).min(1.0);
            self.age += 1;
            *x = self.effects.pass(voice * part, same * part);
            for (before, age) in &mut self.leaving {
                let part = (1.0 - *age as f32 * STEP).max(0.0);
                let fading = 1.0 - *age as f32 / TAIL as f32;
                *x += before.pass(voice * part, same * part) * fading;
                *age += 1;
            }
        }
        self.leaving.retain(|(_, age)| *age < TAIL);
        // Somadas na troca, duas vozes podem passar do limite.
        block.iter_mut().for_each(|x| *x = x.clamp(-1.0, 1.0));
        // Quem ficou para trás não é mais usado.
        while self.cycles.len() > 8 {
            self.cycles.pop_front();
        }
    }

    /// Depois de um silêncio longo, continua de onde o tempo está, sem o eco de antes.
    fn skip(&mut self) {
        for layer in &mut self.layers {
            layer.next = (self.time + REACH) as f64;
        }
        if self.quiet == 501 {
            self.effects = Effects::new(&self.sound);
            self.leaving.clear();
        }
        self.marks.clear();
        self.marks.push_back(Mark {
            at: (self.time - DELAY as i64) as f64,
            cycle: BREATH,
            voiced: false,
        });
    }

    fn listen(&mut self, block: &[f32; BLOCK]) {
        let mut loudest = 0.0_f32;
        for (i, &x) in block.iter().enumerate() {
            let x = if x.is_finite() {
                x.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            loudest = loudest.max(x.abs());
            let time = self.time + i as i64;
            self.input.put(time, x);
            let low = self.smooth.iter_mut().fold(x, |x, filter| filter.pass(x));
            if time as usize % SKIP == SKIP - 1 {
                self.slow.put(time / SKIP as i64, low);
            }
        }
        self.quiet = if loudest > SILENCE { 0 } else { self.quiet + 1 };
    }

    /// O tamanho do ciclo da voz agora, em amostras. `None`: não há tom.
    fn find_cycle(&self) -> Option<f32> {
        let start = self.time / SKIP as i64 - SLOW_WINDOW as i64;
        let mut heard = [0.0; SLOW_WINDOW];
        for (i, x) in heard.iter_mut().enumerate() {
            *x = self.slow.at(start + i as i64);
        }
        let power: f32 = heard.iter().map(|x| x * x).sum();
        if power / (SLOW_WINDOW as f32) < 1e-7 {
            return None;
        }
        const FIRST: usize = SHORTEST / SKIP - 1;
        const LAST: usize = LONGEST / SKIP + 1;
        let mut likes = [0.0_f32; LAST + 1];
        let mut both = 2.0 * power;
        for (lag, like) in likes.iter_mut().enumerate() {
            if lag > 0 {
                both -= heard[lag - 1].powi(2) + heard[SLOW_WINDOW - lag].powi(2);
            }
            if lag >= FIRST {
                let same: f32 = heard[lag..].iter().zip(&heard).map(|(a, b)| a * b).sum();
                *like = 2.0 * same / both.max(1e-9);
            }
        }
        let is_top = |i: usize| likes[i] >= likes[i - 1] && likes[i] >= likes[i + 1];
        let tops = || (FIRST + 1..LAST).filter(|&i| is_top(i));
        let most = tops().map(|i| likes[i]).fold(0.0, f32::max);
        let was_voiced = self.cycles.back().is_some_and(|(_, cycle)| cycle.is_some());
        if most < if was_voiced { 0.45 } else { 0.6 } {
            return None;
        }
        // O dobro do ciclo também combina, então vale o primeiro que chega perto do melhor.
        let top = tops().find(|&i| likes[i] >= 0.88 * most)?;
        let (a, b, c) = (likes[top - 1], likes[top], likes[top + 1]);
        let bend = a - 2.0 * b + c;
        let shift = if bend < 0.0 {
            0.5 * (a - c) / bend
        } else {
            0.0
        };
        Some((top as f32 + shift) * SKIP as f32)
    }

    fn cycle_at(&self, time: f64) -> Option<f32> {
        self.cycles
            .iter()
            .min_by_key(|(at, _)| (at - time as i64).abs())
            .and_then(|(_, cycle)| *cycle)
    }

    /// Marca o meio dos próximos ciclos da voz que entrou.
    fn follow(&mut self) {
        let end = (self.time - LONGEST as i64) as f64;
        while let Some(&last) = self.marks.back() {
            let next = match self.cycle_at(last.at) {
                None => Mark {
                    at: last.at + f64::from(BREATH),
                    cycle: BREATH,
                    voiced: false,
                },
                Some(cycle) if last.voiced => Mark {
                    at: last.at + f64::from(self.next_cycle(last.at, cycle)),
                    cycle,
                    voiced: true,
                },
                Some(cycle) => Mark {
                    at: self.loudest(last.at + f64::from(cycle) / 2.0, cycle),
                    cycle,
                    voiced: true,
                },
            };
            if next.at > end {
                break;
            }
            self.marks.push_back(next);
        }
    }

    /// Onde a garganta bateu mais forte dentro de um ciclo.
    fn loudest(&self, from: f64, cycle: f32) -> f64 {
        let first = from as i64 / SKIP as i64;
        let most = (first..=first + (cycle as i64 / SKIP as i64))
            .max_by(|&a, &b| self.slow.at(a).abs().total_cmp(&self.slow.at(b).abs()));
        (most.unwrap_or(first) * SKIP as i64) as f64
    }

    /// Quanto falta para o próximo ciclo ficar igual a este.
    fn next_cycle(&self, at: f64, cycle: f32) -> f32 {
        let around = (cycle / SKIP as f32) as i64;
        let here = at as i64 / SKIP as i64;
        let like = |lag: i64| {
            let (mut same, mut power) = (0.0, 1e-9);
            for i in here - around / 2..=here + around / 2 {
                let (a, b) = (self.slow.at(i), self.slow.at(i + lag));
                same += a * b;
                power += a * a + b * b;
            }
            same / power
        };
        let spare = (around / 6).max(1);
        let lags = around - spare..=around + spare;
        let best = lags
            .map(|lag| (lag, like(lag)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((lag, top)) = best else {
            return cycle;
        };
        let (a, c) = (like(lag - 1), like(lag + 1));
        let bend = a - 2.0 * top + c;
        let shift = if bend < 0.0 {
            0.5 * (a - c) / bend
        } else {
            0.0
        };
        (lag as f32 + shift.clamp(-0.5, 0.5)) * SKIP as f32
    }

    /// O tom em que um pedaço sai, em Hz, e a garganta dele.
    fn wanted(&self, hz: f32, layer: &Layer) -> (f32, f32) {
        let sound = &self.sound;
        let usual = self.usual.hz();
        let up = ((sound.pitch + layer.pitch) / 12.0).exp2();
        // `lively` estica ou aperta as subidas e descidas em volta do costume.
        let bend = (hz / usual).powf(sound.lively - 1.0);
        let moved = sound.aim.map_or(1.0, |aim| aim / usual);
        let mut tone = hz * bend * moved * up;
        if sound.tune {
            tone = note(tone);
        }
        if sound.tremor > 0.0 {
            tone *= (sound.tremor / 12.0 * tremor(layer.next)).exp2();
        }
        // Quem fala mais fino também tem a garganta menor.
        let throat = sound.throat * layer.throat * moved.powf(0.27);
        (
            tone.clamp(TONES.0, TONES.1),
            throat.clamp(THROATS.0, THROATS.1),
        )
    }

    /// Cola os pedaços que começam antes do fim deste bloco.
    fn paste(&mut self) {
        let loud = [1.0, self.sound.below, self.sound.above];
        let all = loud.iter().map(|x| x * x).sum::<f32>().sqrt();
        for (i, loud) in loud.into_iter().enumerate() {
            let mut layer = self.layers[i];
            if loud == 0.0 {
                layer.next = (self.time + REACH) as f64;
            }
            while layer.next - (REACH as f64) < self.time as f64 {
                let wanted = layer.next - DELAY as f64;
                let far = |mark: &Mark| (mark.at - wanted).abs();
                let near = self.marks.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
                let Some(&mark) = near else { break };
                let (tone, throat) = self.wanted(RATE as f32 / mark.cycle, &layer);
                let apart = if mark.voiced {
                    RATE as f32 / tone
                } else {
                    mark.cycle
                };
                let reach = mark.cycle / throat;
                // Mais pedaços por segundo sairiam mais alto.
                let force = (apart / reach).sqrt() * loud / all;
                let first = (layer.next - f64::from(reach)).ceil() as i64;
                let last = (layer.next + f64::from(reach)).floor() as i64;
                for time in first..=last {
                    let far = (time as f64 - layer.next) as f32;
                    let window = 0.5 + 0.5 * (TAU / 2.0 * far / reach).cos();
                    let read = mark.at + f64::from(far * throat);
                    self.out
                        .add(time, force * window * self.input.between(read));
                }
                layer.next += f64::from(apart);
            }
            self.layers[i] = layer;
        }
        // Ninguém mais volta para pedaços tão velhos.
        let old = (self.time - DELAY as i64 - 2 * LONGEST as i64) as f64;
        while self.marks.len() > 1 && self.marks[1].at < old {
            self.marks.pop_front();
        }
    }
}
