//! Acesso aos ajustes do Windows, só os da própria pessoa.

use serde::{Deserialize, Serialize};
use std::io;

/// Um ajuste do Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Slot {
    /// Valor no registro, dentro de `HKEY_CURRENT_USER`.
    User { key: String, name: String },
    /// Plano de energia em uso.
    PowerPlan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    Number(u32),
    Bytes(Vec<u8>),
    Text(String),
}

pub trait System: Send + Sync {
    /// `None`: o ajuste não existe, e o Windows usa o padrão.
    fn read(&self, slot: &Slot) -> io::Result<Option<Value>>;
    /// `None` apaga o ajuste.
    fn write(&self, slot: &Slot, value: Option<&Value>) -> io::Result<()>;
    /// Programas que abrem junto com o Windows e que a pessoa pode pausar sem ser administradora.
    fn startup(&self) -> io::Result<Vec<String>>;
    fn is_laptop(&self) -> bool;
}

/// O Windows deste PC.
#[cfg(windows)]
#[derive(Default)]
pub struct Windows;

/// Programas que abrem junto com o Windows.
pub(crate) const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
impl System for Windows {
    fn read(&self, slot: &Slot) -> io::Result<Option<Value>> {
        use windows_registry::{CURRENT_USER, Type};

        let Slot::User { key, name } = slot else {
            return power_plan().map(|plan| Some(Value::Text(plan)));
        };
        let value = match CURRENT_USER.open(key).and_then(|key| key.get_value(name)) {
            Ok(value) => value,
            Err(error) => return missing(error).map(|()| None),
        };
        match value.ty() {
            Type::U32 => Ok(Some(Value::Number(u32::try_from(value)?))),
            Type::Bytes => Ok(Some(Value::Bytes(value.to_vec()))),
            Type::String | Type::ExpandString => Ok(Some(Value::Text(String::try_from(value)?))),
            _ => Err(io::Error::other("o ajuste está em um formato inesperado")),
        }
    }

    fn write(&self, slot: &Slot, value: Option<&Value>) -> io::Result<()> {
        use windows_registry::{CURRENT_USER, Type};

        match (slot, value) {
            (Slot::PowerPlan, Some(Value::Text(plan))) => set_power_plan(plan),
            (Slot::User { key, name }, Some(Value::Number(number))) => {
                Ok(CURRENT_USER.create(key)?.set_u32(name, *number)?)
            }
            (Slot::User { key, name }, Some(Value::Bytes(bytes))) => Ok(CURRENT_USER
                .create(key)?
                .set_bytes(name, Type::Bytes, bytes)?),
            (Slot::User { key, name }, Some(Value::Text(text))) => {
                Ok(CURRENT_USER.create(key)?.set_string(name, text)?)
            }
            (Slot::User { key, name }, None) => CURRENT_USER
                .create(key)?
                .remove_value(name)
                .or_else(missing),
            (Slot::PowerPlan, _) => Err(io::Error::other("valor inválido para este ajuste")),
        }
    }

    fn startup(&self) -> io::Result<Vec<String>> {
        let key = match windows_registry::CURRENT_USER.open(RUN) {
            Ok(key) => key,
            Err(error) => return missing(error).map(|()| Vec::new()),
        };
        // O nome vazio é o valor padrão da chave, e não um programa.
        Ok(key
            .values()?
            .map(|(name, _)| name)
            .filter(|name| !name.is_empty())
            .collect())
    }

    fn is_laptop(&self) -> bool {
        plugged_in().is_some()
    }
}

/// `None`: este PC não tem bateria.
#[cfg(windows)]
pub(crate) fn plugged_in() -> Option<bool> {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    const ON_BATTERY: u8 = 0;
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: a estrutura vive durante a chamada.
    unsafe { GetSystemPowerStatus(&mut status) }.ok()?;
    let has_battery = status.BatteryFlag != UNKNOWN && status.BatteryFlag & NO_BATTERY == 0;
    has_battery.then_some(status.ACLineStatus != ON_BATTERY)
}

/// Não existir é uma resposta, e não um erro. O registro devolve o código do Windows dentro de um
/// HRESULT, que a biblioteca padrão não reconhece.
#[cfg(windows)]
fn missing(error: impl Into<io::Error>) -> io::Result<()> {
    const FILE_NOT_FOUND: i32 = 0x8007_0002_u32 as i32;
    let error = error.into();
    if error.raw_os_error() == Some(FILE_NOT_FOUND) || error.kind() == io::ErrorKind::NotFound {
        Ok(())
    } else {
        Err(error)
    }
}

#[cfg(windows)]
fn power_plan() -> io::Result<String> {
    use windows::Win32::{
        Foundation::{HLOCAL, LocalFree},
        System::Power::PowerGetActiveScheme,
    };

    let mut plan = std::ptr::null_mut();
    // SAFETY: o Windows entrega um GUID que é copiado e depois liberado, como a função pede.
    unsafe {
        PowerGetActiveScheme(None, &mut plan).ok()?;
        if plan.is_null() {
            return Err(io::Error::other(
                "o Windows não informou o plano de energia",
            ));
        }
        let text = format!("{:?}", *plan).to_lowercase();
        LocalFree(Some(HLOCAL(plan.cast())));
        Ok(text)
    }
}

#[cfg(windows)]
fn set_power_plan(plan: &str) -> io::Result<()> {
    use windows::{Win32::System::Power::PowerSetActiveScheme, core::GUID};

    let digits = plan.replace('-', "");
    let number = u128::from_str_radix(&digits, 16).map_err(io::Error::other)?;
    let guid = GUID::from_u128(number);
    // SAFETY: o GUID vive durante a chamada.
    Ok(unsafe { PowerSetActiveScheme(None, Some(&guid)) }.ok()?)
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct Windows;

#[cfg(not(windows))]
impl System for Windows {
    fn read(&self, _: &Slot) -> io::Result<Option<Value>> {
        Err(unsupported())
    }
    fn write(&self, _: &Slot, _: Option<&Value>) -> io::Result<()> {
        Err(unsupported())
    }
    fn startup(&self) -> io::Result<Vec<String>> {
        Err(unsupported())
    }
    fn is_laptop(&self) -> bool {
        false
    }
}

#[cfg(not(windows))]
fn unsupported() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, "só funciona no Windows")
}
