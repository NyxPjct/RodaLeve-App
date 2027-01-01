//! O que vem depois do tom: sopro, robô, rádio, ecos. Cada peça só existe se a voz usa.

use super::{
    parts::{Echo, Filter, Noise, Room, Sway, Swing, rest, slowness},
    sound::{RATE, SILENCE, Sound},
};
use std::f32::consts::TAU;

/// As faixas em que o sopro e o robô copiam a fala, da mais grave à mais aguda.
const BANDS: usize = 22;
const BAND_LIMITS: (f32, f32) = (130.0, 9_500.0);

/// Uma faixa: quanto a fala tem ali, e o mesmo tanto de outro som no lugar.
struct Band {
    heard: [Filter; 2],
    made: [Filter; 2],
    /// A força da fala nesta faixa.
    force: f32,
    slow: f32,
    /// O quanto o sopro entra nesta faixa.
    breath: f32,
    synth: f32,
    even: f32,
}

/// Troca a garganta por outro som, com a mesma boca: chiado vira sussurro, pulsos viram robô.
struct Swap {
    bands: Vec<Band>,
    noise: Noise,
    /// Em que ponto está cada nota do robô, e o passo dela.
    notes: [(f32, f32); 3],
    has_synth: bool,
    /// Quanto da voz original ainda passa.
    dry: f32,
}

impl Swap {
    fn new(whisper: f32, synth: f32, hz: f32) -> Self {
        let (low, high) = BAND_LIMITS;
        let apart = (high / low).powf(1.0 / (BANDS - 1) as f32);
        // Dois filtros seguidos estreitam a faixa. Assim, uma encosta na outra, sem buracos.
        let narrow = 0.64 / (apart.sqrt() - 1.0 / apart.sqrt());
        let bands = (0..BANDS).map(|i| {
            let hz = low * apart.powi(i as i32);
            let place = i as f32 / (BANDS - 1) as f32;
            Band {
                heard: [Filter::band(hz, narrow); 2],
                made: [Filter::band(hz, narrow); 2],
                force: 0.0,
                // Rápido demais, um sussurro ainda teria o tom da garganta.
                slow: slowness(match (hz > 2_000.0, synth > 0.0) {
                    (true, _) => 3.0,
                    (false, true) => 7.0,
                    (false, false) => 7.0 + 9.0 * whisper,
                }),
                // Um sopro de leve fica só nos agudos, como em uma fala ao pé do ouvido.
                breath: whisper.powf(1.0 + 1.5 * (1.0 - place)),
                synth,
                // Chiado e pulsos têm a mesma força em toda parte: a faixa larga ouviria mais.
                // Onde duas se encostam, elas se anulariam. Uma sim e outra não, a onda sai ao contrário.
                even: (RATE as f32 / (3.2 * hz / narrow)).sqrt()
                    * if i % 2 == 0 { 1.0 } else { -1.0 },
            }
        });
        Self {
            bands: bands.collect(),
            noise: Noise::new(0x9e37_79b9),
            notes: [1.0, 1.498, 2.005].map(|times| (0.0, hz * times / RATE as f32)),
            has_synth: synth > 0.0,
            dry: (1.0 - whisper.max(synth).powi(2)).max(0.0).sqrt(),
        }
    }

    fn pass(&mut self, x: f32) -> f32 {
        let noise = self.noise.next() * 3_f32.sqrt();
        let mut pulses = 0.0;
        if self.has_synth {
            for (at, step) in &mut self.notes {
                *at += *step;
                if *at >= 1.0 {
                    *at -= 1.0;
                    pulses += 0.577 / step.sqrt();
                }
            }
        }
        let mut y = x * self.dry;
        for (i, band) in self.bands.iter_mut().enumerate() {
            let heard = band.heard.iter_mut().fold(x, |x, filter| filter.pass(x));
            band.force = rest(heard.abs() + (band.force - heard.abs()) * band.slow);
            // As consoantes de um robô também são chiado.
            let hiss = if i > BANDS / 2 { 0.6 } else { 0.12 };
            let sound = noise * (band.breath + band.synth * hiss) + pulses * band.synth;
            let made = band.made.iter_mut().fold(sound, |x, filter| filter.pass(x));
            y += made * band.force * band.even;
        }
        y
    }
}

/// Deixa a fala baixa e a alta com quase o mesmo volume, como um microfone bem perto da boca.
struct Close {
    amount: f32,
    power: f32,
    gain: f32,
}

impl Close {
    fn pass(&mut self, x: f32) -> f32 {
        const USUAL: f32 = 0.1;
        self.power = rest(x * x + (self.power - x * x) * slowness(20.0));
        let loud = self.power.sqrt();
        let wanted = if loud < 0.003 {
            1.0
        } else {
            (USUAL / loud).powf(0.6 * self.amount).clamp(0.4, 3.5)
        };
        let slow = slowness(if wanted < self.gain { 5.0 } else { 120.0 });
        self.gain = wanted + (self.gain - wanted) * slow;
        x * self.gain
    }
}

/// Deixa a voz mudada com o volume da voz de verdade. Cada efeito tira ou põe um pouco.
struct Even {
    real: f32,
    made: f32,
    gain: f32,
}

impl Even {
    fn pass(&mut self, x: f32, real: f32) -> f32 {
        // Só enquanto a pessoa fala: depois, sobra o eco, que tem mesmo que sumir.
        if self.real > 1e-5 || real.abs() > 0.01 {
            let slow = slowness(250.0);
            self.real = rest(real * real + (self.real - real * real) * slow);
            self.made = rest(x * x + (self.made - x * x) * slow);
            if self.real > 1e-5 && self.made > 1e-7 {
                let wanted = (self.real / self.made).sqrt().clamp(0.4, 3.0);
                self.gain = wanted + (self.gain - wanted) * slowness(300.0);
            }
        }
        x * self.gain
    }
}

/// Segura a mesma amostra por um tempo, como um videogame antigo.
struct Crush {
    amount: f32,
    at: f32,
    held: f32,
}

impl Crush {
    fn pass(&mut self, x: f32) -> f32 {
        // De 24 mil a 5 mil amostras por segundo, e de 10 a 4 bits.
        self.at += (24_000.0 - 19_000.0 * self.amount) / RATE as f32;
        if self.at >= 1.0 {
            self.at -= 1.0;
            let steps = 2_f32.powf(9.0 - 6.0 * self.amount);
            self.held = (x * steps).round() / steps;
        }
        x + (self.held - x) * self.amount.sqrt()
    }
}

struct Radio {
    amount: f32,
    drive: f32,
    band: [Filter; 4],
}

impl Radio {
    fn pass(&mut self, x: f32) -> f32 {
        let thin = self.band.iter_mut().fold(x, |x, filter| filter.pass(x));
        let push = 1.0 + 7.0 * self.drive;
        // Mais empurrado também sairia mais alto.
        let pushed = (push * thin).tanh() * 1.5 / push.powf(0.72);
        x + (pushed - x) * self.amount
    }
}

/// Um rosnado: a voz treme rápido e raspa.
struct Growl {
    amount: f32,
    shake: [Swing; 2],
}

impl Growl {
    fn pass(&mut self, x: f32) -> f32 {
        let [one, two] = &mut self.shake;
        let shake = 0.5 + 0.35 * one.next() + 0.15 * two.next();
        let rough = (3.2 * x * (1.0 - 0.55 * shake)).tanh() * 0.5;
        x + (rough - x) * self.amount
    }
}

pub(super) struct Effects {
    growl: Option<Growl>,
    swap: Option<Swap>,
    ring: Option<(f32, Swing)>,
    crush: Option<Crush>,
    radio: Option<Radio>,
    /// Quanto da voz passa direto, e os atrasos que balançam junto.
    sway: Option<(f32, Vec<Sway>)>,
    chop: Option<(f32, Swing)>,
    color: Vec<Filter>,
    metal: Option<(f32, Echo)>,
    echo: Option<(f32, Echo)>,
    room: Option<(f32, Filter, Room)>,
    even: Option<Even>,
    close: Option<Close>,
}

impl Effects {
    /// `sound` já está dentro dos limites.
    pub fn new(sound: &Sound) -> Self {
        let on = |amount: f32| (amount > 0.0).then_some(amount);
        let sway = if sound.crowd > 0.0 {
            let voices = [(0.31, 2.3), (0.47, 3.9), (0.67, 5.7)];
            let sways = voices.map(|(hz, depth)| Sway::new(hz, depth));
            Some((1.0 - 0.45 * sound.crowd, Vec::from(sways)))
        } else {
            on(sound.wave).map(|depth| (0.0, vec![Sway::new(sound.wave_hz, depth)]))
        };
        let color = [
            (sound.warm != 0.0).then(|| Filter::bass(240.0, sound.warm)),
            (sound.bright != 0.0).then(|| Filter::treble(3_800.0, sound.bright)),
        ];
        Self {
            growl: on(sound.growl).map(|amount| Growl {
                amount,
                shake: [43.0, 27.0].map(Swing::new),
            }),
            swap: on(sound.whisper.max(sound.synth))
                .map(|_| Swap::new(sound.whisper, sound.synth, sound.aim.unwrap_or(98.0))),
            ring: on(sound.ring).map(|amount| (amount, Swing::new(sound.ring_hz))),
            crush: on(sound.crush).map(|amount| Crush {
                amount,
                at: 0.0,
                held: 0.0,
            }),
            radio: on(sound.radio).map(|amount| Radio {
                amount,
                drive: sound.drive,
                band: [
                    Filter::high(sound.low),
                    Filter::high(sound.low),
                    Filter::low(sound.high),
                    Filter::low(sound.high),
                ],
            }),
            sway,
            chop: on(sound.chop).map(|amount| (amount, Swing::new(sound.chop_hz))),
            color: color.into_iter().flatten().collect(),
            metal: on(sound.metal).map(|amount| (amount, Echo::of_ms(6.3))),
            echo: on(sound.echo).map(|amount| (amount, Echo::of_ms(sound.echo_ms))),
            room: on(sound.room).map(|amount| (amount, Filter::high(180.0), Room::new(sound.size))),
            even: (*sound != Sound::NONE).then_some(Even {
                real: 0.0,
                made: 0.0,
                gain: 1.0,
            }),
            close: on(sound.close).map(|amount| Close {
                amount,
                power: 0.0,
                gain: 1.0,
            }),
        }
    }

    /// `real`: a voz de verdade, na mesma hora.
    pub fn pass(&mut self, x: f32, real: f32) -> f32 {
        let mut y = x;
        if let Some(growl) = &mut self.growl {
            y = growl.pass(y);
        }
        if let Some(swap) = &mut self.swap {
            y = swap.pass(y);
        }
        if let Some((amount, swing)) = &mut self.ring {
            y *= 1.0 - *amount + *amount * 1.4 * swing.next();
        }
        if let Some(crush) = &mut self.crush {
            y = crush.pass(y);
        }
        if let Some(radio) = &mut self.radio {
            y = radio.pass(y);
        }
        if let Some((same, sways)) = &mut self.sway {
            let each = (1.0 - *same) / (sways.len() as f32).sqrt();
            let others: f32 = sways.iter_mut().map(|sway| sway.pass(y)).sum();
            y = y * *same + others * each;
        }
        if let Some((amount, swing)) = &mut self.chop {
            y *= 1.0 - *amount * (0.5 - 0.5 * swing.next());
        }
        for filter in &mut self.color {
            y = filter.pass(y);
        }
        if let Some((amount, echo)) = &mut self.metal {
            y = y * (1.0 - 0.45 * *amount) + echo.wall(y, 0.78 * *amount, 0.1) * 0.6 * *amount;
        }
        if let Some((amount, echo)) = &mut self.echo {
            y += echo.wall(y, 0.25 + 0.45 * *amount, 0.3) * *amount * 0.7;
        }
        if let Some((amount, thin, room)) = &mut self.room {
            // Os graves voltando várias vezes embolariam a fala.
            let far = room.pass(thin.pass(y));
            y = y * (1.0 - 0.35 * *amount) + far * *amount;
        }
        if let Some(even) = &mut self.even {
            y = even.pass(y, real);
        }
        if let Some(close) = &mut self.close {
            y = close.pass(y);
        }
        soften(y)
    }
}

/// Perto do máximo, achata aos poucos em vez de estourar.
fn soften(x: f32) -> f32 {
    const FREE: f32 = 0.8;
    let size = x.abs();
    if size < SILENCE {
        0.0
    } else if size > FREE {
        (FREE + (1.0 - FREE) * ((size - FREE) / (1.0 - FREE)).tanh()).copysign(x)
    } else {
        x
    }
}

/// Uma volta inteira, usada só para o tremor do tom.
pub(super) fn tremor(time: f64) -> f32 {
    let turn = |hz: f64| (f64::from(TAU) * (time / RATE as f64 * hz).fract()).sin() as f32;
    0.75 * turn(5.3) + 0.25 * turn(8.1)
}
