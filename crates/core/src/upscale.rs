//! Prepara o Magpie, que amplia a janela de qualquer jogo por fora dele.

use serde_json::json;
use std::{fs, io, path::Path};

const ALT: u32 = 0x400;
const SHIFT: u32 = 0x800;

/// Cria a configuração em português ao lado do Magpie. Se já existe, é da pessoa e fica como está.
pub fn prepare(magpie: &Path) -> io::Result<()> {
    let folder = magpie.join("config");
    let path = folder.join("config.json");
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(&folder)?;
    let config = json!({
        "language": "pt-br",
        // A versão é fixa e conferida, então ele não se atualiza sozinho.
        "autoCheckForUpdates": false,
        "shortcuts": {
            "scale": ALT | SHIFT | u32::from(b'A'),
            "windowedModeScale": ALT | SHIFT | u32::from(b'Q'),
            "toolbar": ALT | SHIFT | u32::from(b'D'),
        },
        "scalingModes": [{
            "name": "FSR",
            "effects": [
                // 1: ocupa a tela sem esticar a imagem.
                { "name": "FSR\\FSR_EASU", "scalingType": 1 },
                { "name": "FSR\\FSR_RCAS", "parameters": { "sharpness": 0.87 } },
            ],
        }],
        "profiles": [{ "scalingMode": 0, "3DGameMode": true }],
    });
    fs::write(path, serde_json::to_vec_pretty(&config)?)
}
