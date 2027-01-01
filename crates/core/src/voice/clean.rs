//! Tira o barulho do microfone: ventilador, teclado, chuva, rua. É o RNNoise, uma rede pequena que aprendeu a
//! separar fala de barulho e roda no próprio PC.

use super::sound::BLOCK;
use nnnoiseless::DenoiseState;

const _: () = assert!(BLOCK == DenoiseState::FRAME_SIZE);

pub struct Cleaner {
    state: Box<DenoiseState<'static>>,
    /// Quanto do som sai limpo, de 0 a 1. Muda aos poucos, para ligar e desligar sem estalar.
    amount: f32,
    /// O bloco de antes, porque a limpeza sai um bloco atrasada.
    before: [f32; BLOCK],
}

impl Cleaner {
    pub fn new(on: bool) -> Self {
        Self {
            state: DenoiseState::new(),
            amount: f32::from(u8::from(on)),
            before: [0.0; BLOCK],
        }
    }

    /// Limpa um bloco no lugar.
    pub fn process(&mut self, block: &mut [f32; BLOCK], on: bool) {
        /// A rede foi ensinada com números deste tamanho.
        const SCALE: f32 = 32_768.0;
        const STEP: f32 = 1.0 / (2 * BLOCK) as f32;
        let sound = block.map(|x| {
            if x.is_finite() {
                x.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        });
        let wanted = f32::from(u8::from(on));
        let late = std::mem::replace(&mut self.before, sound);
        if self.amount == 0.0 && !on {
            *block = late;
            return;
        }
        let mut clean = [0.0; BLOCK];
        self.state
            .process_frame(&mut clean, &sound.map(|x| x * SCALE));
        for ((out, clean), late) in block.iter_mut().zip(clean).zip(late) {
            self.amount += (wanted - self.amount).clamp(-STEP, STEP);
            *out = late + (clean / SCALE - late) * self.amount;
        }
    }
}
