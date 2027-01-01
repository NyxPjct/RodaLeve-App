//! Até a 0.7.0, este programa era o RodaLeve, depois Smoth RunVoice, e mexia no Windows e nos jogos para
//! deixar o PC mais leve. O instalador pede para o programa velho desfazer tudo antes de sair. Se ele não
//! conseguir, como com um jogo aberto, o instalador guarda o programa velho aqui, para tentar de novo depois.

use std::{fs, io, path::Path, process::Command};

/// O programa velho, na pasta dos ajustes.
const OLD: &str = "antigo.exe";
/// Onde o programa velho anotava o que mudou.
const RECORDS: &str = "jogos";
/// O ajuste do modificador de voz da 0.7.0, dentro de [`RECORDS`].
pub(crate) const OLD_VOICE: &str = "jogos/voz.json";

/// Tenta de novo o que ficou por desfazer. Devolve se não falta mais nada.
pub fn finish(data: &Path) -> bool {
    finish_with(data, |old| {
        let mut command = Command::new(old);
        Ok(command.arg(crate::program::UNDO).status()?.success())
    })
}

fn finish_with(data: &Path, undo: impl FnOnce(&Path) -> io::Result<bool>) -> bool {
    let old = data.join(OLD);
    if !old.is_file() {
        return true;
    }
    match undo(&old) {
        Ok(true) => {}
        Ok(false) => {
            tracing::warn!("ainda falta desfazer algo da versão antiga");
            return false;
        }
        Err(error) => {
            tracing::warn!("o programa antigo não abriu: {error}");
            return false;
        }
    }
    let removed =
        fs::remove_file(&old).and_then(|()| match fs::remove_dir_all(data.join(RECORDS)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        });
    if let Err(error) = removed {
        tracing::warn!("sobrou algo da versão antiga: {error}");
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_left_is_undone_once() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        assert!(finish_with(data, |_| panic!("não há nada a desfazer")));

        fs::write(data.join(OLD), "programa").unwrap();
        fs::create_dir(data.join(RECORDS)).unwrap();
        fs::write(data.join("jogos/monstro.json"), "{}").unwrap();
        // Um jogo aberto: fica tudo guardado para a próxima.
        assert!(!finish_with(data, |_| Ok(false)));
        assert!(!finish_with(data, |_| Err(io::Error::other("bloqueado"))));
        assert!(data.join("jogos/monstro.json").exists());

        assert!(finish_with(data, |old| Ok(old == data.join(OLD))));
        assert!(!data.join(OLD).exists() && !data.join(RECORDS).exists());
        assert!(finish_with(data, |_| panic!("já foi desfeito")));
    }
}
