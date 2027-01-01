//! O som do modificador de voz, com uma vogal feita por conta.

use smoothvoicer_core::voice::{
    Kind,
    clean::Cleaner,
    sound::{BLOCK, Changer, DELAY, RATE, Sound},
};
use std::f32::consts::TAU;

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

fn run(changer: &mut Changer, input: &[f32]) -> Vec<f32> {
    let blocks = input.as_chunks::<BLOCK>().0.iter();
    blocks
        .flat_map(|block| {
            let mut block = *block;
            changer.process(&mut block);
            block
        })
        .collect()
}

fn change(sound: Sound, input: &[f32]) -> Vec<f32> {
    run(&mut Changer::new(sound, None), input)
}

fn random() -> impl FnMut() -> f32 {
    let mut seed = 7_u32;
    move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// O tom de um trecho, em Hz, e o quanto ele se repete, de 0 a 1.
fn tone_of(sound: &[f32]) -> (f32, f32) {
    let sound = &sound[..6_000];
    let like = |lag: usize| {
        let (now, later) = (&sound[..sound.len() - lag], &sound[lag..]);
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
        dot(now, later) / (dot(now, now) * dot(later, later)).sqrt()
    };
    let likes: Vec<f32> = (80..1_100).map(like).collect();
    let most = likes.iter().copied().fold(0.0, f32::max);
    let first = (1..likes.len() - 1)
        .find(|&i| likes[i] > 0.93 * most && likes[i] >= likes[i - 1] && likes[i] >= likes[i + 1])
        .expect("não há tom");
    (RATE as f32 / (first + 80) as f32, most)
}

fn pitch_of(sound: &[f32]) -> f32 {
    tone_of(sound).0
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
        for pitch in [-9.0, -4.0, 5.0, 10.0] {
            let sound = Sound {
                pitch,
                ..Sound::NONE
            };
            let heard = pitch_of(middle(&change(sound, &voice)));
            let wanted = from * (pitch / 12.0_f32).exp2();
            assert!(
                (heard / wanted - 1.0).abs() < 0.03,
                "{from} Hz, {pitch}: esperava {wanted}, saiu {heard}"
            );
        }
    }
}

/// É o que separa uma voz mais aguda de uma fita acelerada: o tamanho da garganta muda à parte.
#[test]
fn the_throat_changes_without_the_pitch() {
    // Em vários tons, porque um só cai em poucos pontos das ressonâncias.
    let tones = [95.0, 110.0, 125.0, 140.0, 155.0];
    let color_with = |throat, pitch: f32| {
        let one = |from: f32| {
            let sound = Sound {
                throat,
                pitch,
                ..Sound::NONE
            };
            let out = change(sound, &vowel(1.0, |_| from));
            let heard = pitch_of(middle(&out));
            let wanted = from * (pitch / 12.0).exp2();
            assert!((heard / wanted - 1.0).abs() < 0.03, "{throat}: {heard} Hz");
            color(middle(&out))
        };
        tones.map(one).iter().sum::<f32>() / tones.len() as f32
    };
    let same = color_with(1.0, 0.0);
    let (small, big) = (color_with(1.3, 0.0) / same, color_with(0.75, 0.0) / same);
    assert!(small > 1.15 && big < 0.87, "{big} {small}");
    let higher = color_with(1.0, 7.0) / same;
    assert!(
        (higher - 1.0).abs() < 0.12,
        "só o tom devia mudar: {higher}"
    );
}

/// Uma voz de gente tem o mesmo tom para quem fala grosso e para quem fala fino.
#[test]
fn a_voice_is_the_same_whoever_speaks() {
    for (kind, wanted) in [
        (Kind::SexyMan, 88.0),
        (Kind::SoftWoman, 205.0),
        (Kind::Man, 112.0),
        (Kind::Woman, 215.0),
        (Kind::Kid, 290.0),
    ] {
        for from in [95.0, 130.0, 180.0, 240.0] {
            let out = change(kind.sound(), &vowel(6.0, |_| from));
            let heard = pitch_of(&out[5 * RATE..]);
            assert!(
                (heard / wanted - 1.0).abs() < 0.06,
                "{kind:?} com {from} Hz: esperava {wanted}, saiu {heard}"
            );
        }
    }
}

/// O costume de quem fala passa de uma vez para a outra, e a voz já começa no tom certo.
#[test]
fn the_usual_tone_is_learned_and_remembered() {
    let voice = vowel(4.0, |time| 120.0 + 12.0 * (TAU * time).sin());
    let mut changer = Changer::new(Kind::SoftWoman.sound(), None);
    assert_eq!(changer.usual(), None);
    run(&mut changer, &voice);
    let usual = changer.usual().unwrap();
    assert!((usual / 120.0 - 1.0).abs() < 0.05, "{usual}");
    let out = run(
        &mut Changer::new(Kind::SoftWoman.sound(), Some(120.0)),
        &vowel(0.5, |_| 120.0),
    );
    let heard = pitch_of(&out[RATE / 5..]);
    assert!((heard / 205.0 - 1.0).abs() < 0.03, "{heard}");
}

#[test]
fn a_robot_speaks_in_one_tone() {
    let voice = vowel(2.0, |time| 100.0 + 60.0 * time);
    let out = change(Kind::Robot.sound(), &voice);
    for at in [24_000, 48_000, 72_000] {
        let heard = pitch_of(&out[at..]);
        assert!((heard / 110.0 - 1.0).abs() < 0.03, "{at}: {heard}");
    }
}

#[test]
fn autotune_lands_on_notes() {
    let sound = Sound {
        tune: true,
        ..Sound::NONE
    };
    for (from, note) in [
        (112.0, 110.0),
        (128.5, 130.8),
        (160.0, 164.8),
        (190.0, 196.0),
    ] {
        let heard = pitch_of(middle(&change(sound, &vowel(1.2, |_| from))));
        assert!((heard / note - 1.0).abs() < 0.012, "{from}: {heard}");
    }
}

/// Um sussurro não tem tom nenhum, mas ainda tem a boca de quem fala.
#[test]
fn a_whisper_has_no_tone() {
    let voice = vowel(1.5, |_| 130.0);
    let sound = Sound {
        whisper: 1.0,
        ..Sound::NONE
    };
    let out = change(sound, &voice);
    let (_, same) = tone_of(middle(&out));
    assert!(same < 0.6, "ainda se repete {same}");
    let (real, whispered) = (color(middle(&voice)), color(middle(&out)));
    assert!((whispered / real - 1.0).abs() < 0.2, "{real} {whispered}");
}

/// Sem efeito, o som é o mesmo, só um pouco atrasado.
#[test]
fn without_an_effect_nothing_changes() {
    let voice = vowel(0.5, |_| 140.0);
    let out = change(Kind::Normal.sound(), &voice);
    for (i, x) in out.iter().enumerate().skip(DELAY) {
        assert!((x - voice[i - DELAY]).abs() < 1e-6, "{i}");
    }
    const { assert!(DELAY <= RATE / 20, "atraso de no máximo 50 ms") };
}

#[test]
fn every_voice_is_about_as_loud_as_the_real_one() {
    for from in [110.0, 220.0] {
        let mut voice = vowel(3.0, |_| from);
        voice.iter_mut().for_each(|x| *x *= 0.5);
        let before = loudness(&voice[2 * RATE..]);
        for kind in Kind::ALL {
            let after = loudness(&change(kind.sound(), &voice)[2 * RATE..]);
            let db = 20.0 * (after / before).log10();
            assert!(db.abs() < 4.0, "{kind:?} em {from} Hz: {db:.1} dB");
        }
    }
}

/// Um som com todos os números em posições quaisquer, até as que não existem.
fn any_sound(random: &mut impl FnMut() -> f32) -> Sound {
    let mut number = |most: f32| match random() {
        x if x > 0.95 => f32::NAN,
        x if x > 0.9 => f32::INFINITY,
        x => x * most,
    };
    Sound {
        pitch: number(30.0),
        aim: Some(number(600.0)).filter(|hz| *hz > 0.0),
        lively: number(3.0),
        tune: number(1.0) > 0.5,
        tremor: number(4.0),
        throat: number(3.0),
        below: number(1.5),
        above: number(1.5),
        growl: number(1.5),
        whisper: number(1.5),
        synth: number(1.5),
        ring: number(1.5),
        ring_hz: number(3_000.0),
        crush: number(1.5),
        radio: number(1.5),
        low: number(4_000.0),
        high: number(30_000.0),
        drive: number(1.5),
        crowd: number(1.5),
        wave: number(20.0),
        wave_hz: number(40.0),
        chop: number(1.5),
        chop_hz: number(90.0),
        warm: number(30.0),
        bright: number(30.0),
        close: number(1.5),
        metal: number(1.5),
        echo: number(1.5),
        echo_ms: number(3_000.0),
        room: number(1.5),
        size: number(1.5),
    }
}

/// Ruído, estouro, silêncio e defeito do aparelho: nada passa do limite nem deixa o som quebrado.
fn hard_times() -> Vec<f32> {
    let mut noise = random();
    let mut input: Vec<f32> = (0..RATE / 4).map(|_| noise()).collect();
    input.extend((0..RATE / 4).map(|i| if i / 200 % 2 == 0 { 1.0 } else { -1.0 }));
    input.extend([f32::NAN; 3 * BLOCK]);
    input.extend([f32::INFINITY; BLOCK]);
    input.extend([1.0; RATE / 4]);
    input.extend(vec![0.0; 6 * RATE]);
    input
}

fn survives(name: &str, sound: Sound, input: &[f32]) {
    let out = change(sound, input);
    assert!(out.iter().all(|x| x.abs() <= 1.0), "{name}");
    let end = loudness(&out[out.len() - RATE / 2..]);
    assert_eq!(end, 0.0, "{name}: o silêncio tem que voltar");
}

#[test]
fn nothing_breaks_the_voices() {
    let input = hard_times();
    for kind in Kind::ALL {
        survives(&format!("{kind:?}"), kind.sound(), &input);
    }
}

/// A pessoa mexe em tudo na própria voz, e o arquivo dela pode estar estragado.
#[test]
fn nothing_breaks_a_voice_made_by_the_person() {
    let input = hard_times();
    let mut random = random();
    for _ in 0..30 {
        let sound = any_sound(&mut random);
        survives(&format!("{sound:?}"), sound, &input);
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
    let quiet = [Kind::Normal, Kind::Deep, Kind::Cave, Kind::Water];
    let alone = quiet
        .map(|kind| steepest(middle(&change(kind.sound(), &tone))))
        .into_iter()
        .fold(0.0, f32::max);
    let mut changer = Changer::new(quiet[0].sound(), None);
    let mut out = Vec::new();
    for (i, block) in tone.as_chunks::<BLOCK>().0.iter().enumerate() {
        if i % 25 == 24 {
            changer.set(quiet[i / 25 % quiet.len()].sound());
        }
        let mut block = *block;
        changer.process(&mut block);
        out.extend(block);
    }
    let changing = steepest(middle(&out));
    assert!(changing < 2.0 * alone, "{changing} contra {alone}");
}

/// Um ventilador ligado atrás da fala some, e a fala fica.
#[test]
fn cleaning_takes_the_noise_and_keeps_the_voice() {
    let clean = |input: &[f32], on: bool| -> Vec<f32> {
        let mut cleaner = Cleaner::new(on);
        let blocks = input.as_chunks::<BLOCK>().0.iter();
        blocks
            .flat_map(|block| {
                let mut block = *block;
                cleaner.process(&mut block, on);
                block
            })
            .collect()
    };
    let mut random = random();
    let fan: Vec<f32> = (0..3 * RATE).map(|_| 0.03 * random()).collect();
    let quiet = loudness(&clean(&fan, true)[2 * RATE..]) / loudness(&fan[2 * RATE..]);
    assert!(quiet < 0.32, "sobrou {quiet} do barulho");
    // Desligada, só atrasa um bloco.
    let same = clean(&fan, false);
    assert_eq!(same[BLOCK..], fan[..fan.len() - BLOCK]);
    // Nem um microfone com defeito estraga a limpeza para sempre.
    let mut broken = vec![f32::NAN; BLOCK];
    broken.extend(&fan);
    assert!(clean(&broken, true).iter().all(|x| x.is_finite()));
}

/// A tela sabe o nome e a cor de cada voz. Uma que faltasse lá não teria como ser escolhida.
#[test]
fn every_voice_has_a_poster() {
    let posters = include_str!("../../../app/src/cast.ts");
    let on_screen: Vec<&str> = posters
        .lines()
        .filter_map(|line| line.trim().strip_prefix("id: \"")?.split('"').next())
        .collect();
    for kind in Kind::ALL {
        let id = serde_json::to_value(kind).unwrap();
        let id = id.as_str().unwrap();
        assert!(on_screen.contains(&id), "falta o cartaz de {id}");
    }
    assert_eq!(on_screen.len(), Kind::ALL.len());
}
