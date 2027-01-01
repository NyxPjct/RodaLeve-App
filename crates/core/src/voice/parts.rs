//! As peças do som: memória, filtros e ecos.

use super::sound::RATE;
use std::f32::consts::TAU;

/// As últimas amostras, achadas pelo número delas desde o começo.
pub(super) struct Tape(Vec<f32>);

impl Tape {
    /// `length`: uma potência de dois.
    pub fn new(length: usize) -> Self {
        debug_assert!(length.is_power_of_two());
        Self(vec![0.0; length])
    }
    pub fn at(&self, time: i64) -> f32 {
        self.0[time as usize & (self.0.len() - 1)]
    }
    pub fn put(&mut self, time: i64, value: f32) {
        let last = self.0.len() - 1;
        self.0[time as usize & last] = value;
    }
    pub fn add(&mut self, time: i64, value: f32) {
        let last = self.0.len() - 1;
        self.0[time as usize & last] += value;
    }
    pub fn take(&mut self, time: i64) -> f32 {
        let last = self.0.len() - 1;
        std::mem::take(&mut self.0[time as usize & last])
    }
    /// Entre duas amostras, por uma curva que passa pelas quatro em volta. Uma reta abafaria a voz.
    pub fn between(&self, time: f64) -> f32 {
        let before = time.floor();
        let (x, i) = ((time - before) as f32, before as i64);
        let [a, b, c, d] = [-1, 0, 1, 2].map(|far| self.at(i + far));
        let one = 0.5 * (c - a);
        let two = a - 2.5 * b + 2.0 * c - 0.5 * d;
        let three = 0.5 * (d - a) + 1.5 * (b - c);
        ((three * x + two) * x + one) * x + b
    }
}

/// Um filtro de segunda ordem.
#[derive(Clone, Copy, Default)]
pub(super) struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    state: [f32; 2],
}

impl Filter {
    fn from(b: [f32; 3], a: [f32; 3]) -> Self {
        Self {
            b: b.map(|x| x / a[0]),
            a: [a[1] / a[0], a[2] / a[0]],
            state: [0.0; 2],
        }
    }
    /// O seno e o cosseno de uma volta em `hz`.
    fn turn(hz: f32) -> (f32, f32) {
        (TAU * hz / RATE as f32).sin_cos()
    }
    /// Só o que está abaixo de `hz`.
    pub fn low(hz: f32) -> Self {
        let (sin, cos) = Self::turn(hz);
        let alpha = sin / 2_f32.sqrt();
        let side = (1.0 - cos) / 2.0;
        Self::from(
            [side, 1.0 - cos, side],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }
    /// Só o que está acima de `hz`.
    pub fn high(hz: f32) -> Self {
        let (sin, cos) = Self::turn(hz);
        let alpha = sin / 2_f32.sqrt();
        let side = (1.0 + cos) / 2.0;
        Self::from(
            [side, -1.0 - cos, side],
            [1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        )
    }
    /// Só uma faixa em volta de `hz`. `narrow`: `hz` dividido pela largura dela.
    pub fn band(hz: f32, narrow: f32) -> Self {
        let (sin, cos) = Self::turn(hz);
        let alpha = sin / (2.0 * narrow);
        Self::from([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }
    /// Aumenta ou diminui, em dB, o que está abaixo de `hz`.
    pub fn bass(hz: f32, db: f32) -> Self {
        Self::shelf(hz, db, 1.0)
    }
    /// Aumenta ou diminui, em dB, o que está acima de `hz`.
    pub fn treble(hz: f32, db: f32) -> Self {
        Self::shelf(hz, db, -1.0)
    }
    fn shelf(hz: f32, db: f32, side: f32) -> Self {
        let size = 10_f32.powf(db / 40.0);
        let (sin, cos) = Self::turn(hz);
        let cos = side * cos;
        let (more, less) = (size + 1.0, size - 1.0);
        let slope = 2_f32.sqrt() * sin * size.sqrt();
        Self::from(
            [
                size * (more - less * cos + slope),
                side * 2.0 * size * (less - more * cos),
                size * (more - less * cos - slope),
            ],
            [
                more + less * cos + slope,
                side * -2.0 * (less + more * cos),
                more + less * cos - slope,
            ],
        )
    }
    pub fn pass(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.state[0];
        self.state[0] = rest(self.b[1] * x - self.a[0] * y + self.state[1]);
        self.state[1] = rest(self.b[2] * x - self.a[1] * y);
        y
    }
}

/// Zera o que é pequeno demais. Números quase zero deixam o processador dezenas de vezes mais lento.
pub(super) fn rest(x: f32) -> f32 {
    if x.abs() < 1e-12 { 0.0 } else { x }
}

/// Quanto de uma média sobra a cada amostra, para ela acompanhar o som em `ms`.
pub(super) fn slowness(ms: f32) -> f32 {
    (-1.0 / (ms / 1000.0 * RATE as f32)).exp()
}

/// Um número qualquer de -1 a 1, sempre na mesma ordem.
pub(super) struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed | 1)
    }
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Uma onda que vai e volta, `hz` vezes por segundo.
pub(super) struct Swing {
    at: f32,
    step: f32,
}

impl Swing {
    pub fn new(hz: f32) -> Self {
        Self {
            at: 0.0,
            step: hz / RATE as f32,
        }
    }
    /// De -1 a 1.
    pub fn next(&mut self) -> f32 {
        self.at = (self.at + self.step).fract();
        (TAU * self.at).sin()
    }
}

/// Um eco que volta para si mesmo.
pub(super) struct Echo {
    line: Vec<f32>,
    at: usize,
    dull: f32,
}

impl Echo {
    pub fn new(length: usize) -> Self {
        Self {
            line: vec![0.0; length.max(1)],
            at: 0,
            dull: 0.0,
        }
    }
    pub fn of_ms(ms: f32) -> Self {
        Self::new((ms / 1000.0 * RATE as f32) as usize)
    }
    fn step(&mut self, value: f32) {
        self.line[self.at] = rest(value);
        self.at = (self.at + 1) % self.line.len();
    }
    /// Cada volta sai mais fraca (`back`) e mais abafada (`dull`).
    pub fn wall(&mut self, x: f32, back: f32, dull: f32) -> f32 {
        let y = self.line[self.at];
        self.dull = rest(y + (self.dull - y) * dull);
        self.step(x + self.dull * back);
        y
    }
    /// Espalha sem mudar a força.
    pub fn spread(&mut self, x: f32) -> f32 {
        let old = self.line[self.at];
        let y = old - 0.5 * x;
        self.step(x + 0.5 * y);
        y
    }
}

/// O eco de um lugar fechado.
pub(super) struct Room {
    walls: [Echo; 6],
    spread: [Echo; 3],
    back: f32,
}

impl Room {
    /// `size`: de 0, um quarto, a 1, uma catedral.
    pub fn new(size: f32) -> Self {
        let stretch = 0.45 + 0.75 * size;
        let length = |samples: f32| Echo::new((samples * stretch) as usize);
        Self {
            walls: [1_687.0, 1_931.0, 2_213.0, 2_477.0, 2_749.0, 3_011.0].map(length),
            spread: [605.0, 211.0, 89.0].map(length),
            back: 0.72 + 0.19 * size,
        }
    }
    pub fn pass(&mut self, x: f32) -> f32 {
        let mut y = 0.0;
        for wall in &mut self.walls {
            y += wall.wall(x, self.back, 0.35);
        }
        for spread in &mut self.spread {
            y = spread.spread(y);
        }
        y * 0.3
    }
}

/// Um atraso que balança: faz a voz ondular ou parecer mais de uma.
pub(super) struct Sway {
    line: Tape,
    time: i64,
    swing: Swing,
    /// Em amostras.
    depth: f32,
}

impl Sway {
    pub fn new(hz: f32, depth_ms: f32) -> Self {
        Self {
            line: Tape::new(4_096),
            time: 0,
            swing: Swing::new(hz),
            depth: (depth_ms / 1000.0 * RATE as f32).min(1_800.0),
        }
    }
    pub fn pass(&mut self, x: f32) -> f32 {
        self.line.put(self.time, x);
        let late = 4.0 + self.depth * (1.0 + self.swing.next());
        let y = self.line.between(self.time as f64 - f64::from(late));
        self.time += 1;
        y
    }
}
