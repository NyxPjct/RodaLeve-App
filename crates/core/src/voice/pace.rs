//! O microfone e a saída têm relógios um pouco diferentes. Sem cuidado, a voz atrasa cada vez mais ou falha.

use super::sound::BLOCK;

/// Quanto som fica esperando para tocar: no começo e, se falhar, no máximo. 20 e 60 ms.
const FIRST: usize = 2 * BLOCK;
const MOST: usize = 6 * BLOCK;
/// Mais que isto acima do normal veio de uma travada, e é jogado fora. 60 ms.
const LATE: usize = 6 * BLOCK;
/// O máximo de amostras tiradas de um bloco para alcançar o normal: 2%, que mal se ouve.
const FAST: usize = 10;

/// Cabe tudo o que pode estar esperando em uma saída.
pub(super) const ROOM: usize = 2 * (MOST + LATE);

/// O ritmo de uma saída.
pub(super) struct Pace {
    wanted: usize,
    /// A média do que está esperando.
    usual: f32,
    started: bool,
}

/// O que tocar agora.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Step {
    /// Silêncio antes do bloco, para juntar uma folga.
    pub silence: usize,
    /// Em quantas amostras o bloco cabe. Zero: ele é jogado fora.
    pub samples: usize,
}

impl Pace {
    pub fn new() -> Self {
        Self {
            wanted: FIRST,
            usual: FIRST as f32,
            started: false,
        }
    }

    /// `waiting`: amostras que ainda não tocaram.
    pub fn next(&mut self, waiting: usize) -> Step {
        if waiting == 0 {
            if self.started {
                // O PC não deu conta: uma folga maior daqui em diante.
                self.wanted = (self.wanted + BLOCK / 2).min(MOST);
            }
            self.started = true;
            self.usual = self.wanted as f32;
            return Step {
                silence: self.wanted,
                samples: BLOCK,
            };
        }
        if waiting > self.wanted + LATE {
            return Step {
                silence: 0,
                samples: 0,
            };
        }
        self.usual += (waiting as f32 - self.usual) * 0.02;
        let off = self.usual - self.wanted as f32;
        const SPARE: f32 = BLOCK as f32 / 5.0;
        let samples = if off < -SPARE {
            BLOCK + 1
        } else {
            BLOCK - ((off / SPARE) as usize).min(FAST)
        };
        Step {
            silence: 0,
            samples,
        }
    }
}

/// O bloco esticado ou apertado para `samples` amostras. Uma a mais ou a menos não se ouve.
pub(super) fn stretch(block: &[f32; BLOCK], samples: usize) -> impl Iterator<Item = f32> + '_ {
    let step = (BLOCK - 1) as f32 / samples.saturating_sub(1).max(1) as f32;
    (0..samples).map(move |i| {
        let at = i as f32 * step;
        let before = (at as usize).min(BLOCK - 2);
        block[before] + (block[before + 1] - block[before]) * (at - before as f32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma saída que toca `speed` vezes mais rápido que o microfone, com o PC atrasando de vez em quando.
    /// Devolve quantas vezes faltou som depois do primeiro segundo e o maior atraso.
    fn play(seconds: usize, speed: f64, late: impl Fn(usize) -> usize) -> (usize, usize) {
        let mut pace = Pace::new();
        let (mut waiting, mut gaps, mut most) = (0.0_f64, 0, 0);
        let mut held = 0;
        for i in 0..seconds * 100 {
            waiting = (waiting - BLOCK as f64 * speed).max(0.0);
            held += 1;
            if late(i) > 0 {
                continue;
            }
            for _ in 0..std::mem::take(&mut held) {
                let now = waiting as usize;
                gaps += usize::from(now == 0 && i > 100);
                let step = pace.next(now);
                waiting += (step.silence + step.samples) as f64;
                most = most.max(now);
            }
        }
        (gaps, most)
    }

    #[test]
    fn different_clocks_never_run_dry_nor_pile_up() {
        for speed in [0.9990, 0.9997, 1.0, 1.0003, 1.0010] {
            let (gaps, most) = play(600, speed, |_| 0);
            assert_eq!(gaps, 0, "{speed}");
            assert!(most < 4 * BLOCK, "{speed}: {most}");
        }
    }

    /// Um PC fraco perde a vez por 30 ms a cada segundo: a folga cresce até parar de falhar.
    #[test]
    fn a_struggling_pc_gets_more_slack() {
        let (gaps, most) = play(60, 1.0, |i| usize::from(i % 100 < 3));
        assert!(gaps <= 6, "{gaps}");
        assert!(most <= MOST + LATE, "{most}");
    }

    /// O PC parou por um segundo: a voz volta sem ficar um segundo atrasada para sempre.
    #[test]
    fn a_freeze_does_not_leave_the_voice_behind() {
        let mut pace = Pace::new();
        let mut waiting = 0;
        for _ in 0..100 {
            let step = pace.next(waiting);
            waiting += step.silence + step.samples;
            assert!(waiting <= ROOM);
        }
        assert!(waiting <= FIRST + LATE + BLOCK);
    }

    /// Há saídas que só andam em pedaços grandes, e a sobra delas não é atraso. Nada é jogado fora.
    #[test]
    fn a_coarse_output_loses_nothing() {
        for chunk in [2, 4, 6] {
            let mut pace = Pace::new();
            let (mut waiting, mut thrown, mut gaps) = (0_usize, 0, 0);
            for i in 0..6_000 {
                let step = pace.next(waiting);
                thrown += usize::from(step.samples == 0);
                gaps += usize::from(step.silence > 0 && i > 200);
                waiting += step.silence + step.samples;
                if i % chunk == chunk - 1 {
                    waiting = waiting.saturating_sub(chunk * BLOCK);
                }
            }
            assert_eq!(thrown, 0, "{chunk}");
            // Com pedaços de 60 ms, falha uma vez até aprender.
            assert!(gaps <= usize::from(chunk == 6), "{chunk}: {gaps}");
        }
    }

    #[test]
    fn stretching_keeps_both_ends() {
        let block: [f32; BLOCK] = std::array::from_fn(|i| i as f32);
        for samples in [BLOCK - FAST, BLOCK - 1, BLOCK, BLOCK + 1] {
            let out: Vec<f32> = stretch(&block, samples).collect();
            assert_eq!(out.len(), samples);
            assert_eq!(out[0], 0.0);
            assert!((out[samples - 1] - (BLOCK - 1) as f32).abs() < 0.01);
            assert!(
                out.windows(2)
                    .all(|pair| (pair[1] - pair[0] - 1.0).abs() < 0.03)
            );
        }
        assert_eq!(stretch(&block, 0).count(), 0);
    }
}
