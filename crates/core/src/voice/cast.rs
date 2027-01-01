//! O elenco: as vozes prontas.

use super::sound::Sound;
use serde::{Deserialize, Serialize};

/// Uma voz pronta. O nome que a pessoa lê está na tela.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    // Gente.
    #[default]
    SexyMan,
    SoftWoman,
    Announcer,
    Man,
    Woman,
    HuskyWoman,
    Deep,
    High,
    Kid,
    Baby,
    Grandpa,
    Grandma,
    Whisper,
    // Criaturas.
    Monster,
    Demon,
    Giant,
    Orc,
    Zombie,
    Ghost,
    Witch,
    Goblin,
    Squirrel,
    Alien,
    // Máquinas.
    Robot,
    Cyborg,
    DarkLord,
    Computer,
    Arcade,
    Autotune,
    Choir,
    // Lugares e aparelhos.
    Radio,
    Phone,
    Megaphone,
    Stadium,
    Cave,
    Church,
    Water,
    Fan,
    /// A voz de sempre, para falar sério sem desligar nada.
    Normal,
}

impl Kind {
    pub const ALL: [Self; 39] = [
        Self::SexyMan,
        Self::SoftWoman,
        Self::Announcer,
        Self::Man,
        Self::Woman,
        Self::HuskyWoman,
        Self::Deep,
        Self::High,
        Self::Kid,
        Self::Baby,
        Self::Grandpa,
        Self::Grandma,
        Self::Whisper,
        Self::Monster,
        Self::Demon,
        Self::Giant,
        Self::Orc,
        Self::Zombie,
        Self::Ghost,
        Self::Witch,
        Self::Goblin,
        Self::Squirrel,
        Self::Alien,
        Self::Robot,
        Self::Cyborg,
        Self::DarkLord,
        Self::Computer,
        Self::Arcade,
        Self::Autotune,
        Self::Choir,
        Self::Radio,
        Self::Phone,
        Self::Megaphone,
        Self::Stadium,
        Self::Cave,
        Self::Church,
        Self::Water,
        Self::Fan,
        Self::Normal,
    ];

    pub fn sound(self) -> Sound {
        let same = Sound::NONE;
        // Uma voz de gente tem um tom certo, e quem fala é levado até ele.
        let person = |hz, lively| Sound {
            aim: Some(hz),
            lively,
            close: 0.5,
            ..same
        };
        let shift = |pitch, throat| Sound {
            pitch,
            throat,
            ..same
        };
        match self {
            Self::SexyMan => Sound {
                throat: 0.96,
                whisper: 0.42,
                warm: 5.0,
                bright: 1.0,
                close: 0.9,
                room: 0.06,
                size: 0.1,
                ..person(88.0, 0.8)
            },
            Self::SoftWoman => Sound {
                throat: 1.02,
                whisper: 0.38,
                warm: 1.5,
                bright: -2.0,
                close: 0.8,
                room: 0.05,
                size: 0.1,
                ..person(205.0, 0.85)
            },
            Self::Announcer => Sound {
                warm: 5.0,
                bright: 4.0,
                close: 1.0,
                ..person(98.0, 1.25)
            },
            Self::Man => person(112.0, 1.0),
            Self::Woman => person(215.0, 1.05),
            Self::HuskyWoman => Sound {
                throat: 0.98,
                whisper: 0.35,
                growl: 0.14,
                warm: 3.0,
                close: 0.8,
                ..person(172.0, 0.8)
            },
            Self::Deep => Sound {
                warm: 3.0,
                ..shift(-4.0, 0.9)
            },
            Self::High => shift(4.0, 1.1),
            Self::Kid => Sound {
                throat: 1.13,
                bright: 1.5,
                ..person(290.0, 1.2)
            },
            Self::Baby => Sound {
                throat: 1.28,
                tremor: 0.35,
                ..person(385.0, 1.35)
            },
            Self::Grandpa => Sound {
                throat: 1.02,
                tremor: 0.9,
                whisper: 0.3,
                growl: 0.2,
                warm: -3.0,
                ..person(128.0, 1.1)
            },
            Self::Grandma => Sound {
                tremor: 1.0,
                whisper: 0.32,
                growl: 0.12,
                warm: -3.0,
                ..person(198.0, 1.15)
            },
            Self::Whisper => Sound {
                whisper: 1.0,
                close: 0.7,
                bright: -2.0,
                ..same
            },
            Self::Monster => Sound {
                throat: 0.88,
                growl: 0.75,
                warm: 3.0,
                close: 0.4,
                ..person(62.0, 0.9)
            },
            Self::Demon => Sound {
                throat: 0.9,
                below: 0.5,
                above: 0.22,
                growl: 0.5,
                warm: 4.0,
                room: 0.18,
                size: 0.6,
                ..person(70.0, 0.9)
            },
            Self::Giant => Sound {
                throat: 0.87,
                warm: 6.0,
                room: 0.12,
                size: 0.7,
                ..person(56.0, 0.7)
            },
            Self::Orc => Sound {
                throat: 0.85,
                growl: 0.6,
                below: 0.35,
                bright: -2.0,
                ..person(82.0, 1.1)
            },
            Self::Zombie => Sound {
                throat: 0.92,
                growl: 0.7,
                whisper: 0.5,
                tremor: 1.4,
                ..person(92.0, 0.5)
            },
            Self::Ghost => Sound {
                whisper: 0.7,
                tremor: 1.6,
                room: 0.4,
                size: 0.8,
                warm: -6.0,
                ..person(190.0, 0.8)
            },
            Self::Witch => Sound {
                lively: 1.6,
                tremor: 0.7,
                growl: 0.35,
                bright: 4.0,
                warm: -5.0,
                ..person(250.0, 1.6)
            },
            Self::Goblin => Sound {
                throat: 0.8,
                growl: 0.4,
                bright: 2.0,
                ..person(260.0, 1.5)
            },
            Self::Squirrel => Sound {
                throat: 1.2,
                ..person(430.0, 1.1)
            },
            Self::Alien => Sound {
                ring: 0.55,
                ring_hz: 74.0,
                crowd: 0.7,
                ..person(200.0, 1.3)
            },
            Self::Robot => Sound {
                aim: Some(110.0),
                lively: 0.0,
                metal: 0.55,
                ..same
            },
            Self::Cyborg => Sound {
                aim: Some(82.0),
                lively: 0.35,
                throat: 0.94,
                below: 0.4,
                ring: 0.22,
                ring_hz: 52.0,
                metal: 0.4,
                crush: 0.18,
                ..same
            },
            Self::DarkLord => Sound {
                throat: 0.93,
                whisper: 0.22,
                metal: 0.35,
                warm: 6.0,
                close: 0.8,
                room: 0.12,
                size: 0.3,
                ..person(74.0, 0.55)
            },
            Self::Computer => Sound {
                aim: Some(98.0),
                synth: 1.0,
                bright: 2.0,
                close: 0.6,
                ..same
            },
            Self::Arcade => Sound {
                crush: 0.75,
                lively: 1.3,
                ..shift(3.0, 1.1)
            },
            Self::Autotune => Sound {
                tune: true,
                lively: 1.7,
                crowd: 0.25,
                bright: 3.0,
                close: 0.7,
                room: 0.14,
                size: 0.5,
                ..same
            },
            Self::Choir => Sound {
                crowd: 0.85,
                below: 0.25,
                above: 0.3,
                room: 0.28,
                size: 0.7,
                ..same
            },
            Self::Radio => Sound {
                radio: 1.0,
                drive: 0.57,
                ..same
            },
            Self::Phone => Sound {
                radio: 1.0,
                low: 330.0,
                high: 3_300.0,
                drive: 0.05,
                crush: 0.08,
                ..same
            },
            Self::Megaphone => Sound {
                radio: 1.0,
                low: 600.0,
                high: 4_200.0,
                drive: 1.0,
                echo: 0.3,
                echo_ms: 90.0,
                ..same
            },
            Self::Stadium => Sound {
                warm: 2.0,
                close: 0.6,
                echo: 0.4,
                echo_ms: 330.0,
                room: 0.2,
                size: 1.0,
                ..same
            },
            Self::Cave => Sound {
                room: 0.45,
                size: 0.6,
                echo: 0.15,
                echo_ms: 210.0,
                ..same
            },
            Self::Church => Sound {
                room: 0.45,
                size: 0.9,
                bright: -2.0,
                ..same
            },
            Self::Water => Sound {
                radio: 1.0,
                low: 60.0,
                high: 950.0,
                drive: 0.0,
                wave: 1.3,
                wave_hz: 2.6,
                chop: 0.3,
                chop_hz: 5.1,
                warm: 4.0,
                ..same
            },
            Self::Fan => Sound {
                chop: 0.8,
                chop_hz: 17.0,
                wave: 0.25,
                wave_hz: 17.0,
                ..same
            },
            Self::Normal => same,
        }
    }
}
