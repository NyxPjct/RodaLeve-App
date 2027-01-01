//! Só para os testes: passa um arquivo de fala por uma voz, ou por todas.
//!
//! `vozes <fala.f32> <pasta> [voz]`

use smoothvoicer_core::voice::{
    Kind,
    sound::{BLOCK, Changer},
};
use std::{path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&arguments[0])?;
    let speech: Vec<f32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|x| f32::from_le_bytes(*x))
        .collect();
    for kind in Kind::ALL {
        let name = serde_json::to_value(kind)?;
        let name = name.as_str().unwrap_or_default();
        if arguments.get(2).is_some_and(|only| only != name) {
            continue;
        }
        let mut changer = Changer::new(kind.sound(), None);
        let start = Instant::now();
        let mut out = Vec::with_capacity(bytes.len());
        for block in speech.as_chunks::<BLOCK>().0 {
            let mut block = *block;
            changer.process(&mut block);
            out.extend(block.iter().flat_map(|x| x.to_le_bytes()));
        }
        let cost = start.elapsed().as_secs_f32() / (speech.len() as f32 / 48_000.0);
        println!("{name}: {:.2}% de um núcleo", 100.0 * cost);
        std::fs::write(Path::new(&arguments[1]).join(format!("{name}.f32")), out)?;
    }
    Ok(())
}
