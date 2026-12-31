//! Muda a voz: o tom, o tamanho da garganta e os efeitos, em blocos de 10 ms.
//!
//! A voz é cortada em pedaços de dois ciclos da garganta. Eles são colados de novo mais perto ou mais
//! longe, o que muda o tom, e lidos mais rápido ou mais devagar, o que muda o timbre.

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

/// O tom é procurado em uma cópia com menos amostras, que custa bem menos.
const SKIP: usize = 4;
const SLOW_WINDOW: usize = 2 * LONGEST / SKIP;

const MEMORY: usize = 8_192;
const SLOW_MEMORY: usize = MEMORY / SKIP;

/// Abaixo disto não há voz, só o chiado do microfone.
const SILENCE: f32 = 1e-6;

/// Como a voz sai.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    /// Quantas vezes o tom sobe. Abaixo de 1, desce.
    pub pitch: f32,
    /// Acima de 1, uma garganta menor, como a de uma criança. Abaixo, maior.
    pub throat: f32,
    /// A fala inteira em um tom só, em Hz.
    pub one_tone: Option<f32>,
    /// De 0 a 1.
    pub radio: f32,
    pub cave: f32,
    pub growl: f32,
}

impl Sound {
    pub const NONE: Self = Self {
        pitch: 1.0,
        throat: 1.0,
        one_tone: None,
        radio: 0.0,
        cave: 0.0,
        growl: 0.0,
    };

    /// A voz passa como veio?
    fn is_plain(&self) -> bool {
        self.pitch == 1.0 && self.throat == 1.0 && self.one_tone.is_none()
    }
}

/// As últimas amostras, achadas pelo número delas desde o começo.
struct Tape(Vec<f32>);

impl Tape {
    fn new(length: usize) -> Self {
        Self(vec![0.0; length])
    }
    fn at(&self, time: i64) -> f32 {
        self.0[time as usize & (self.0.len() - 1)]
    }
    fn put(&mut self, time: i64, value: f32) {
        let last = self.0.len() - 1;
        self.0[time as usize & last] = value;
    }
    fn add(&mut self, time: i64, value: f32) {
        let last = self.0.len() - 1;
        self.0[time as usize & last] += value;
    }
    fn take(&mut self, time: i64) -> f32 {
        let last = self.0.len() - 1;
        std::mem::take(&mut self.0[time as usize & last])
    }
    /// Entre duas amostras.
    fn between(&self, time: f64) -> f32 {
        let before = time.floor();
        let part = (time - before) as f32;
        let (a, b) = (self.at(before as i64), self.at(before as i64 + 1));
        a + (b - a) * part
    }
}

/// Um filtro de segunda ordem.
#[derive(Clone, Copy)]
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    state: [f32; 2],
}

impl Filter {
    /// `high`: deixa passar só o que está acima de `hz`. Senão, só o que está abaixo.
    fn new(hz: f32, high: bool) -> Self {
        let turn = TAU * hz / RATE as f32;
        let (cos, alpha) = (turn.cos(), turn.sin() / 2_f32.sqrt());
        let scale = 1.0 / (1.0 + alpha);
        let side = if high { 1.0 + cos } else { 1.0 - cos } / 2.0 * scale;
        Self {
            b: [side, if high { -2.0 } else { 2.0 } * side, side],
            a: [-2.0 * cos * scale, (1.0 - alpha) * scale],
            state: [0.0; 2],
        }
    }
    fn pass(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.state[0];
        self.state[0] = rest(self.b[1] * x - self.a[0] * y + self.state[1]);
        self.state[1] = rest(self.b[2] * x - self.a[1] * y);
        y
    }
}

/// Zera o que é pequeno demais. Números quase zero deixam o processador dezenas de vezes mais lento.
fn rest(x: f32) -> f32 {
    if x.abs() < 1e-12 { 0.0 } else { x }
}

/// Uma quantidade que muda aos poucos, para não estalar.
#[derive(Clone, Copy)]
struct Smooth {
    now: f32,
    wanted: f32,
}

impl Smooth {
    fn new(value: f32) -> Self {
        Self {
            now: value,
            wanted: value,
        }
    }
    /// Uma amostra mais perto. Vai de 0 a 1 em 20 ms.
    fn next(&mut self) -> f32 {
        const STEP: f32 = 1.0 / (2 * BLOCK) as f32;
        self.now += (self.wanted - self.now).clamp(-STEP, STEP);
        self.now
    }
    fn is_off(&self) -> bool {
        self.now == 0.0 && self.wanted == 0.0
    }
}

/// Um eco curto que volta para si mesmo.
struct Echo {
    line: Vec<f32>,
    at: usize,
    dull: f32,
}

impl Echo {
    fn new(length: usize) -> Self {
        Self {
            line: vec![0.0; length],
            at: 0,
            dull: 0.0,
        }
    }
    fn step(&mut self, value: f32) {
        self.line[self.at] = rest(value);
        self.at = (self.at + 1) % self.line.len();
    }
    /// Cada volta sai mais fraca e mais abafada.
    fn wall(&mut self, x: f32) -> f32 {
        let y = self.line[self.at];
        self.dull = rest(y + (self.dull - y) * 0.35);
        self.step(x + self.dull * 0.82);
        y
    }
    /// Espalha sem mudar a força.
    fn spread(&mut self, x: f32) -> f32 {
        let old = self.line[self.at];
        let y = old - 0.5 * x;
        self.step(x + 0.5 * y);
        y
    }
}

struct Cave {
    walls: [Echo; 4],
    spread: [Echo; 2],
}

impl Cave {
    fn new() -> Self {
        Self {
            walls: [1_687, 1_931, 2_213, 2_477].map(Echo::new),
            spread: [605, 211].map(Echo::new),
        }
    }
    fn pass(&mut self, x: f32) -> f32 {
        let mut y = self.walls.iter_mut().map(|wall| wall.wall(x)).sum::<f32>() * 0.25;
        for spread in &mut self.spread {
            y = spread.spread(y);
        }
        y
    }
}

/// O meio de um pedaço da voz.
#[derive(Clone, Copy)]
struct Mark {
    at: f64,
    /// Tamanho do ciclo ali.
    cycle: f32,
    voiced: bool,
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
    marks: VecDeque<Mark>,
    out: Tape,
    /// O meio do próximo pedaço que sai.
    next: f64,
    plain: Smooth,
    radio: Smooth,
    cave: Smooth,
    growl: Smooth,
    band: [Filter; 3],
    echo: Cave,
    /// Em que ponto está o tremor do rosnado, de 0 a 1.
    shake: f32,
    /// Há quantos blocos só entra silêncio.
    quiet: usize,
}

impl Changer {
    pub fn new(sound: Sound) -> Self {
        let mut changer = Self {
            sound,
            time: 0,
            input: Tape::new(MEMORY),
            slow: Tape::new(SLOW_MEMORY),
            smooth: [Filter::new(900.0, false); 2],
            cycles: VecDeque::new(),
            marks: VecDeque::from([Mark {
                at: 0.0,
                cycle: BREATH,
                voiced: false,
            }]),
            out: Tape::new(MEMORY),
            next: REACH as f64,
            plain: Smooth::new(0.0),
            radio: Smooth::new(0.0),
            cave: Smooth::new(0.0),
            growl: Smooth::new(0.0),
            band: [
                Filter::new(420.0, true),
                Filter::new(420.0, true),
                Filter::new(2_900.0, false),
            ],
            echo: Cave::new(),
            shake: 0.0,
            quiet: 0,
        };
        changer.set(sound);
        for part in [
            &mut changer.plain,
            &mut changer.radio,
            &mut changer.cave,
            &mut changer.growl,
        ] {
            part.now = part.wanted;
        }
        changer
    }

    /// Troca de voz, sem estalar.
    pub fn set(&mut self, sound: Sound) {
        self.sound = Sound {
            pitch: sound.pitch.clamp(0.3, 3.0),
            throat: sound.throat.clamp(THROATS.0, THROATS.1),
            ..sound
        };
        // O que ficou guardado da última vez não pode voltar.
        if self.cave.is_off() {
            self.echo = Cave::new();
        }
        if self.radio.is_off() {
            self.band
                .iter_mut()
                .for_each(|filter| filter.state = [0.0; 2]);
        }
        self.plain.wanted = f32::from(u8::from(sound.is_plain()));
        self.radio.wanted = sound.radio;
        self.cave.wanted = sound.cave;
        self.growl.wanted = sound.growl;
    }

    /// Muda um bloco no lugar.
    pub fn process(&mut self, block: &mut [f32; BLOCK]) {
        self.listen(block);
        // O eco da caverna ainda dura uns segundos depois da fala.
        if self.quiet > 500 {
            block.fill(0.0);
            self.time += BLOCK as i64;
            self.skip();
            return;
        }
        self.time += BLOCK as i64;
        let cycle = self.find_cycle();
        let middle = self.time - (SLOW_WINDOW * SKIP / 2) as i64;
        self.cycles.push_back((middle, cycle));
        self.follow();
        self.paste();
        for (i, x) in block.iter_mut().enumerate() {
            let now = self.time - (BLOCK - i) as i64;
            let changed = self.out.take(now);
            let plain = self.plain.next();
            let same = self.input.at(now - DELAY as i64);
            *x = self.effects(changed + (same - changed) * plain);
        }
        // Quem ficou para trás não é mais usado.
        while self.cycles.len() > 8 {
            self.cycles.pop_front();
        }
    }

    /// Depois de um silêncio longo, continua de onde o tempo está.
    fn skip(&mut self) {
        self.next = (self.time + REACH) as f64;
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

    /// Cola os pedaços que começam antes do fim deste bloco.
    fn paste(&mut self) {
        while self.next - (REACH as f64) < self.time as f64 {
            let wanted = self.next - DELAY as f64;
            while self.marks.len() > 1
                && (self.marks[1].at - wanted).abs() <= (self.marks[0].at - wanted).abs()
            {
                self.marks.pop_front();
            }
            let mark = self.marks[0];
            let apart = match self.sound.one_tone {
                _ if !mark.voiced => mark.cycle,
                Some(hz) => RATE as f32 / hz,
                None => mark.cycle / self.sound.pitch,
            };
            let reach = mark.cycle / self.sound.throat;
            // Mais pedaços por segundo sairiam mais alto.
            let force = (apart / reach).sqrt();
            let first = (self.next - f64::from(reach)).ceil() as i64;
            let last = (self.next + f64::from(reach)).floor() as i64;
            for time in first..=last {
                let far = (time as f64 - self.next) as f32;
                let window = 0.5 + 0.5 * (TAU / 2.0 * far / reach).cos();
                let read = mark.at + f64::from(far * self.sound.throat);
                self.out
                    .add(time, force * window * self.input.between(read));
            }
            self.next += f64::from(apart);
        }
    }

    fn effects(&mut self, x: f32) -> f32 {
        let mut y = x;
        let growl = self.growl.next();
        if growl > 0.0 {
            self.shake = (self.shake + 41.0 / RATE as f32).fract();
            let shaken = y * (1.0 - 0.45 * (0.5 - 0.5 * (TAU * self.shake).cos()));
            let rough = (3.0 * shaken).tanh() * 0.55;
            y += (rough - y) * growl;
        }
        let radio = self.radio.next();
        if radio > 0.0 {
            let thin = self.band.iter_mut().fold(y, |x, filter| filter.pass(x));
            y += ((5.0 * thin).tanh() * 0.32 - y) * radio;
        }
        let cave = self.cave.next();
        if !self.cave.is_off() {
            y = y * (1.0 - 0.3 * cave) + self.echo.pass(y * cave) * cave;
        }
        // Perto do máximo, achata aos poucos em vez de estourar.
        let size = y.abs();
        if size > 0.8 {
            y = (0.8 + 0.2 * ((size - 0.8) / 0.2).tanh()).copysign(y);
        }
        if y.abs() < SILENCE { 0.0 } else { y }
    }
}
