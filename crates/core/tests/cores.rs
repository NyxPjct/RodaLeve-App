//! O Kaibam 777: quais núcleos ficam para os programas segurados.

use rodaleve_core::cores::{Thread, split};

/// `each` tarefas por núcleo; `cache` e `strength` dependem do número do núcleo.
fn cpu(cores: u8, each: u32, cache: impl Fn(u8) -> u8, strength: impl Fn(u8) -> u8) -> Vec<Thread> {
    (0..cores)
        .flat_map(|core| {
            let (cache, strength) = (cache(core), strength(core));
            (0..each).map(move |n| Thread {
                id: 256 + u32::from(core) * each + n,
                group: 0,
                core: core * each as u8,
                cache,
                strength,
            })
        })
        .collect()
}

fn shared(threads: &[Thread]) -> (usize, usize, Vec<u32>) {
    let cores = split(threads);
    let mut ids = cores.ids().to_vec();
    ids.sort_unstable();
    (cores.total, cores.shared, ids)
}

#[test]
fn a_common_processor_gives_a_quarter_to_the_others() {
    let same = |_| 0;
    assert_eq!(shared(&cpu(4, 1, same, same)), (4, 1, vec![259]));
    // Os dois lados do mesmo núcleo vão juntos: meio núcleo ainda atrapalharia o jogo.
    assert_eq!(shared(&cpu(6, 2, same, same)), (6, 1, vec![266, 267]));
    assert_eq!(
        shared(&cpu(8, 2, same, same)),
        (8, 2, vec![268, 269, 270, 271])
    );
}

#[test]
fn a_small_processor_is_not_divided() {
    let same = |_| 0;
    assert_eq!(shared(&cpu(2, 2, same, same)), (2, 0, vec![]));
    assert_eq!(shared(&[]), (0, 0, vec![]));
}

/// Ryzen de duas partes: os outros programas ficam na segunda, longe da memória rápida do jogo.
#[test]
fn the_others_stay_out_of_the_game_cache() {
    let (total, shared, ids) = shared(&cpu(12, 2, |core| core / 6, |_| 0));
    assert_eq!((total, shared), (12, 3));
    assert!(ids.iter().all(|id| *id >= 256 + 6 * 2), "{ids:?}");
}

/// Intel de 12ª geração em diante: 6 núcleos fortes e 4 econômicos.
#[test]
fn economy_cores_go_to_the_others() {
    let mut threads = cpu(6, 2, |_| 0, |_| 1);
    threads.extend((0..4).map(|n| Thread {
        id: 300 + n,
        group: 0,
        core: 12 + n as u8,
        cache: 0,
        strength: 0,
    }));
    assert_eq!(shared(&threads), (10, 4, vec![300, 301, 302, 303]));
}
