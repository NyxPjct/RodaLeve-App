//! O que deu errado, em um código. As palavras ficam na tela, nas línguas que ela fala.

use crate::{
    download::DownloadError,
    update::UpdateError,
    voice::{VoiceError, cable::CableError},
};
use serde::Serialize;
use std::io::ErrorKind;

macro_rules! codes {
    ($($code:ident),* $(,)?) => {
        /// O nome de cada um na tela é este, com hífens: `NoCable` é `no-cable`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum Code { $($code),* }

        impl Code {
            pub const ALL: &[Self] = &[$(Self::$code),*];
        }
    };
}

codes! {
    NoCable, NoMic, NoSpeaker, MicBlocked, SoundBusy, SoundSilent, Sound,
    File, NoPhrase, Unheard, NoName, TooMany,
    CableDenied, CableClosed, CableSlow, Cable,
    Network, WrongFile, BadZip, Disk,
    Search, BadRelease, NoSource, Newest,
    KeyInvalid, KeyAlone, KeyCommon, KeyTaken,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: Code,
    /// O que só o computador sabe: um caminho, um número ou o aviso do Windows.
    pub detail: Option<String>,
}

impl Code {
    pub fn with(self, detail: impl ToString) -> Problem {
        Problem {
            code: self,
            detail: Some(detail.to_string()),
        }
    }
}

impl From<Code> for Problem {
    fn from(code: Code) -> Self {
        Self { code, detail: None }
    }
}

impl From<VoiceError> for Problem {
    fn from(error: VoiceError) -> Self {
        match error {
            VoiceError::NoCable => Code::NoCable.into(),
            VoiceError::NoMic => Code::NoMic.into(),
            VoiceError::NoSpeaker => Code::NoSpeaker.into(),
            VoiceError::Audio(error) => match error.kind() {
                ErrorKind::PermissionDenied => Code::MicBlocked.into(),
                ErrorKind::ResourceBusy => Code::SoundBusy.into(),
                ErrorKind::TimedOut => Code::SoundSilent.into(),
                _ => Code::Sound.with(error),
            },
            VoiceError::File(error) => Code::File.with(error.detail()),
            VoiceError::Cable(error) => error.into(),
            VoiceError::NoPhrase => Code::NoPhrase.into(),
            VoiceError::NoName => Code::NoName.into(),
            VoiceError::TooMany => Code::TooMany.with(crate::voice::MINE),
        }
    }
}

impl From<CableError> for Problem {
    fn from(error: CableError) -> Self {
        match error {
            CableError::Download(error) => error.into(),
            CableError::Denied => Code::CableDenied.into(),
            CableError::Closed => Code::CableClosed.into(),
            CableError::Slow => Code::CableSlow.into(),
            CableError::Failed(error) => Code::Cable.with(error),
        }
    }
}

impl From<DownloadError> for Problem {
    fn from(error: DownloadError) -> Self {
        match error {
            DownloadError::Network(_) => Code::Network,
            DownloadError::WrongHash => Code::WrongFile,
            DownloadError::BadZip(_) => Code::BadZip,
            DownloadError::Disk(_) => Code::Disk,
        }
        .into()
    }
}

impl From<UpdateError> for Problem {
    fn from(error: UpdateError) -> Self {
        match error {
            UpdateError::Network(_) => Code::Search,
            UpdateError::BadRelease => Code::BadRelease,
        }
        .into()
    }
}
