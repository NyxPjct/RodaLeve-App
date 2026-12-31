//! O som do modificador de voz, com uma vogal feita por conta.

use rodaleve_core::voice::{
    Kind,
    sound::{BLOCK, Changer, DELAY, RATE, Sound},
};
use std::f32::consts::TAU;

const FLAT: Sound = Sound {
    pitch: 1.0,
    throat: 1.0,
    ..Sound::NONE
};

/// Pulsos da garganta passando por duas ressonâncias da boca. `pitch` diz o tom em cada instante.
fn vowel(seconds: f32, pitch: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut phase = 0.0_f32;
    let mut mouths = [(700.0, 90.0), (1_200.0, 110.0)].map(|(hz, width): (f32, f32)| {
        let r = (-std::f32::consts::PI * width / RATE as f32).exp();
        (2.0 * r * (TAU * hz / RATE as f32).cos(), -r * r, 0.0, 0.0)
    });
    let mut voice: Vec<f32> = (0..(seconds * RATE as f32) as usize)
        .map(|i| {
            phase += pitch(i as f32 / RATE as f32) / RATE as f32;
            let mut pulse = 0.0;
            if phase >= 1.0 {
                phase -= 1.0;
                pulse = 1.0;
            }
            let mut out = pulse;
            for (a, b, one, two) in &mut mouths {
                let now = out + *a * *one + *b * *two;
                (*two, *one) = (*one, now);
                out = now;
            }
            out
        })
        .collect();
    let most = voice.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
    voice.iter_mut().for_each(|x| *x *= 0.4 / most);
    voice
}

fn change(sound: Sound, input: &[f32]) -> Vec<f32> {
    let mut changer = Changer::new(sound);
    input
        .as_chunks::<BLOCK>()
        .0
        .iter()
        .flat_map(|block| {
            let mut block = *block;
            changer.process(&mut block);
            block
        })
        .collect()
}

/// O tom de um trecho, em Hz: a menor repetição que mais se parece com ele mesmo.
fn pitch_of(sound: &[f32]) -> f32 {
    let sound = &sound[..6_000];
    let like = |lag: usize| {
        let (now, later) = (&sound[..sound.len() - lag], &sound[lag..]);
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        dot(now, later) / (dot(now, now) * dot(later, later)).sqrt()
    };
    let likes: Vec<f32> = (80..900).map(like).collect();
    let most = likes.iter().copied().fold(0.0, f32::max);
    let first = (1..likes.len() - 1)
        .find(|&i| likes[i] > 0.93 * most && likes[i] >= likes[i - 1] && likes[i] >= likes[i + 1])
        .expect("não há tom");
    RATE as f32 / (first + 80) as f32
}

fn loudness(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// Onde está a maior parte da força do som, em Hz, sem olhar para o tom.
fn color(sound: &[f32]) -> f32 {
    let sound = &sound[..9_600];
    let (mut sum, mut all) = (0.0, 0.0);
    for step in 0..120 {
        let hz = 200.0 + 25.0 * step as f32;
        let (mut a, mut b) = (0.0, 0.0);
        for (i, x) in sound.iter().enumerate() {
            let turn = TAU * hz * i as f32 / RATE as f32;
            a += x * turn.cos();
            b += x * turn.sin();
        }
        let power = a * a + b * b;
        sum += hz * power;
        all += power;
    }
    sum / all
}

/// O meio do som, já passado o começo.
fn middle(sound: &[f32]) -> &[f32] {
    &sound[RATE / 2..]
}

#[test]
fn the_pitch_moves_by_what_was_asked() {
    for from in [90.0, 130.0, 210.0, 300.0] {
        let voice = vowel(1.2, |_| from);
        for pitch in [0.6, 0.8, 1.0, 1.35, 1.8] {
            let heard = pitch_of(middle(&change(Sound { pitch, ..FLAT }, &voice)));
            let wanted = from * pitch;
            assert!(
                (heard / wanted - 1.0).abs() < 0.03,
                "{from} Hz × {pitch}: esperava {wanted}, saiu {heard}"
            );
        }
    }
}

/// É o que separa uma voz mais aguda de uma fita acelerada: o tamanho da garganta muda à parte.
#[test]
fn the_throat_changes_without_the_pitch() {
    // Em vários tons, porque um só cai em poucos pontos das ressonâncias.
    let tones = [95.0, 110.0, 125.0, 140.0, 155.0];
    let color_with = |throat, pitch| {
        let one = |from: f32| {
            let out = change(
                Sound {
                    throat,
                    pitch,
                    ..FLAT
                },
                &vowel(1.0, |_| from),
            );
            let heard = pitch_of(middle(&out));
            let wanted = from * pitch;
            assert!((heard / wanted - 1.0).abs() < 0.03, "{throat}: {heard} Hz");
            color(middle(&out))
        };
        tones.map(one).iter().sum::<f32>() / tones.len() as f32
    };
    let same = color_with(1.0, 1.0);
    let (small, big) = (color_with(1.3, 1.0) / same, color_with(0.75, 1.0) / same);
    assert!(small > 1.15 && big < 0.87, "{big} {small}");
    let higher = color_with(1.0, 1.5) / same;
    assert!(
        (higher - 1.0).abs() < 0.12,
        "só o tom devia mudar: {higher}"
    );
}

#[test]
fn a_robot_speaks_in_one_tone() {
    let voice = vowel(2.0, |time| 100.0 + 60.0 * time);
    let out = change(Kind::Robot.sound(0.0), &voice);
    let wanted = Kind::Robot.sound(0.0).one_tone.unwrap();
    for at in [24_000, 48_000, 72_000] {
        let heard = pitch_of(&out[at..]);
        assert!((heard / wanted - 1.0).abs() < 0.03, "{at}: {heard}");
    }
}

/// Sem efeito, o som é o mesmo, só um pouco atrasado.
#[test]
fn without_an_effect_nothing_changes() {
    let voice = vowel(0.5, |_| 140.0);
    let out = change(Kind::Normal.sound(0.0), &voice);
    for (i, x) in out.iter().enumerate().skip(DELAY) {
        assert!((x - voice[i - DELAY]).abs() < 1e-6, "{i}");
    }
    const { assert!(DELAY <= RATE / 20, "atraso de no máximo 50 ms") };
}

#[test]
fn every_voice_is_about_as_loud_as_the_real_one() {
    for from in [110.0, 220.0] {
        let voice = vowel(1.5, |_| from);
        let before = loudness(middle(&voice));
        for kind in Kind::ALL {
            let after = loudness(middle(&change(kind.sound(0.0), &voice)));
            let db = 20.0 * (after / before).log10();
            assert!(db.abs() < 5.0, "{kind:?} em {from} Hz: {db:.1} dB");
        }
    }
}

/// Ruído, estouro, silêncio e defeito do aparelho: nada passa do limite nem deixa o som quebrado.
#[test]
fn nothing_breaks_the_sound() {
    let mut seed = 7_u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let mut input: Vec<f32> = (0..RATE / 2).map(|_| noise()).collect();
    input.extend((0..RATE / 4).map(|i| if i / 200 % 2 == 0 { 1.0 } else { -1.0 }));
    input.extend([f32::NAN; 3 * BLOCK]);
    input.extend([f32::INFINITY; BLOCK]);
    input.extend([1.0; RATE / 4]);
    input.extend(vec![0.0; 6 * RATE]);
    for kind in Kind::ALL {
        for tone in [-6.0, 0.0, 6.0] {
            let out = change(kind.sound(tone), &input);
            assert!(out.iter().all(|x| x.abs() <= 1.0), "{kind:?}");
            let end = loudness(&out[out.len() - RATE / 2..]);
            assert_eq!(end, 0.0, "{kind:?}: o silêncio tem que voltar");
        }
    }
}

/// Trocar de voz no meio da fala não estala.
#[test]
fn changing_the_voice_does_not_click() {
    let tone: Vec<f32> = (0..2 * RATE)
        .map(|i| 0.3 * (TAU * 200.0 * i as f32 / RATE as f32).sin())
        .collect();
    let steepest = |out: &[f32]| {
        out.windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    };
    let quiet = [Kind::Normal, Kind::Deep, Kind::Cave];
    let alone = quiet
        .map(|kind| steepest(middle(&change(kind.sound(0.0), &tone))))
        .into_iter()
        .fold(0.0, f32::max);
    let mut changer = Changer::new(quiet[0].sound(0.0));
    let mut out = Vec::new();
    for (i, block) in tone.as_chunks::<BLOCK>().0.iter().enumerate() {
        if i % 25 == 24 {
            changer.set(quiet[i / 25 % 3].sound(0.0));
        }
        let mut block = *block;
        changer.process(&mut block);
        out.extend(block);
    }
    let changing = steepest(middle(&out));
    assert!(changing < 2.0 * alone, "{changing} contra {alone}");
}

/// O ajuste fino anda de meio em meio tom, como em um instrumento.
#[test]
fn fine_tuning_moves_in_semitones() {
    let voice = vowel(1.2, |_| 150.0);
    let base = pitch_of(middle(&change(Kind::Deep.sound(0.0), &voice)));
    let up = pitch_of(middle(&change(Kind::Deep.sound(6.0), &voice)));
    assert!((up / base - 2_f32.powf(0.5)).abs() < 0.05, "{base} {up}");
    let robot =
        Kind::Robot.sound(-6.0).one_tone.unwrap() / Kind::Robot.sound(0.0).one_tone.unwrap();
    assert!((robot - 2_f32.powf(-0.5)).abs() < 1e-3);
}
