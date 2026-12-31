//! Muda valores em arquivos de configuração sem tocar no resto do arquivo.

use std::{fs, io, ops::Range, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    /// Arquivo "ANSI" antigo: cada byte vira um caractere, e volta igual.
    Latin1,
}

/// Texto de um arquivo e a codificação em que ele deve voltar para o disco.
#[derive(Debug, Clone)]
pub struct Text {
    pub text: String,
    pub encoding: Encoding,
    around: Around,
}

/// O que há no arquivo além do texto.
#[derive(Debug, Clone)]
enum Around {
    Nothing,
    /// Arquivo salvo da Unreal, com os ajustes em um item dele.
    Save {
        before: Vec<u8>,
        after: Vec<u8>,
    },
    /// Arquivo salvo que não é como se espera. Volta igual, aconteça o que acontecer com o texto.
    Strange(Vec<u8>),
}

/// O item do arquivo salvo que guarda os ajustes, como lista de letras.
const SETTINGS: &[u8] = b"\x0d\0\0\0SettingsData\0\x0e\0\0\0ArrayProperty\0";
const LETTERS: &[u8] = b"\x0d\0\0\0ByteProperty\0\0";
const END: &[u8] = b"\x05\0\0\0None\0";

/// O que vem antes, o texto e o que vem depois. Só se cada parte estiver no lugar esperado, porque é um
/// arquivo salvo da pessoa.
fn open_save(bytes: &[u8]) -> Option<[&[u8]; 3]> {
    let mut found = bytes
        .windows(SETTINGS.len())
        .enumerate()
        .filter(|(_, part)| *part == SETTINGS)
        .map(|(at, _)| at + SETTINGS.len());
    let start = found.next()?;
    if !bytes.starts_with(b"GVAS") || found.next().is_some() {
        return None;
    }
    let (size, rest) = bytes[start..].split_first_chunk()?;
    let (count, rest) = rest.strip_prefix(LETTERS)?.split_first_chunk()?;
    let count = usize::try_from(i32::from_le_bytes(*count)).ok()?;
    let (text, after) = rest.split_at_checked(count)?;
    // Depois do fim só pode haver zeros: outra coisa ali também guardaria um tamanho.
    let last = after.strip_prefix(END)?.iter().all(|byte| *byte == 0);
    let fits = usize::try_from(i64::from_le_bytes(*size)).ok()? == count + size_of::<i32>();
    (last && fits).then_some([&bytes[..start], text, after])
}

impl Text {
    pub fn read(path: &Path) -> io::Result<Self> {
        Ok(Self::from_bytes(&fs::read(path)?))
    }

    /// O arquivo da segunda cópia dos ajustes de um jogo.
    pub(crate) fn from_save(bytes: &[u8]) -> Self {
        match open_save(bytes) {
            Some([before, text, after]) => Self {
                around: Around::Save {
                    before: before.to_vec(),
                    after: after.to_vec(),
                },
                ..Self::plain(text)
            },
            None => Self {
                around: Around::Strange(bytes.to_vec()),
                ..Self::plain(b"")
            },
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        // Um `.ini` ou `.xml` nunca começa assim.
        if bytes.starts_with(b"GVAS") {
            Self::from_save(bytes)
        } else {
            Self::plain(bytes)
        }
    }

    fn plain(bytes: &[u8]) -> Self {
        let around = Around::Nothing;
        if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            let units: Vec<u16> = rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            return Self {
                text: String::from_utf16_lossy(&units),
                encoding: Encoding::Utf16Le,
                around,
            };
        }
        let (rest, encoding) = match bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            Some(rest) => (rest, Encoding::Utf8Bom),
            None => (bytes, Encoding::Utf8),
        };
        match std::str::from_utf8(rest) {
            Ok(text) => Self {
                text: text.to_owned(),
                encoding,
                around,
            },
            Err(_) => Self {
                text: bytes.iter().map(|&b| char::from(b)).collect(),
                encoding: Encoding::Latin1,
                around,
            },
        }
    }

    /// Tem mais que texto, então nunca é apagado por ficar sem ele.
    pub(crate) fn is_save(&self) -> bool {
        !matches!(self.around, Around::Nothing)
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let text = self.text_bytes();
        match &self.around {
            Around::Nothing => text,
            Around::Strange(bytes) => bytes.clone(),
            Around::Save { before, after } => {
                let count = text.len() as i32;
                let size = i64::from(count) + size_of::<i32>() as i64;
                [
                    before,
                    &size.to_le_bytes()[..],
                    LETTERS,
                    &count.to_le_bytes(),
                    &text,
                    after,
                ]
                .concat()
            }
        }
    }

    fn text_bytes(&self) -> Vec<u8> {
        match self.encoding {
            Encoding::Utf8 => self.text.clone().into_bytes(),
            Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF], self.text.as_bytes()].concat(),
            Encoding::Utf16Le => std::iter::once(0xFEFF)
                .chain(self.text.encode_utf16())
                .flat_map(u16::to_le_bytes)
                .collect(),
            Encoding::Latin1 => self
                .text
                .chars()
                .map(|c| u8::try_from(c).unwrap_or(b'?'))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `settings.xml` do GTA V: `<graphics><Item value="…" />`.
    Gta,
    /// `.ini` da Unreal: `[Seção]` e `Item=valor`.
    Ini,
}

/// Onde está cada valor do item. Um arquivo pode repetir o mesmo item.
fn values(text: &str, format: Format, section: &str, key: &str) -> Vec<Range<usize>> {
    match format {
        Format::Gta => gta_values(text, section, key),
        Format::Ini => ini_values(text, section, key),
    }
}

fn gta_values(text: &str, section: &str, key: &str) -> Vec<Range<usize>> {
    let Some(start) = text.find(&format!("<{section}>")) else {
        return Vec::new();
    };
    let end = text[start..]
        .find(&format!("</{section}>"))
        .map_or(text.len(), |i| start + i);
    let opening = format!("<{key} value=\"");
    let mut found = Vec::new();
    let mut from = start;
    while let Some(i) = text[from..end].find(&opening) {
        let value = from + i + opening.len();
        let Some(len) = text[value..end].find('"') else {
            break;
        };
        found.push(value..value + len);
        from = value + len;
    }
    found
}

/// Linhas com a posição de cada uma, sem o fim de linha.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    text.split_inclusive('\n').map(move |line| {
        let start = at;
        at += line.len();
        (start, line.trim_end_matches(['\r', '\n']))
    })
}

fn header(line: &str) -> Option<&str> {
    line.trim().strip_prefix('[')?.strip_suffix(']')
}

fn ini_values(text: &str, section: &str, key: &str) -> Vec<Range<usize>> {
    let mut inside = false;
    let mut found = Vec::new();
    for (start, line) in lines(text) {
        if let Some(name) = header(line) {
            inside = name.eq_ignore_ascii_case(section);
        } else if inside
            && let Some((name, value)) = line.split_once('=')
            && name.trim().eq_ignore_ascii_case(key)
        {
            let value_start = start + name.len() + 1;
            found.push(value_start..value_start + value.len());
        }
    }
    found
}

/// O valor em uso. Com o item repetido, vale o último.
pub fn get(text: &str, format: Format, section: &str, key: &str) -> Option<String> {
    values(text, format, section, key)
        .pop()
        .map(|range| text[range].trim().to_owned())
}

/// Troca o valor de um item que já existe. Devolve `false` se ele não existe.
pub fn set(text: &mut String, format: Format, section: &str, key: &str, value: &str) -> bool {
    let found = values(text, format, section, key);
    for range in found.iter().rev() {
        text.replace_range(range.clone(), value);
    }
    !found.is_empty()
}

/// Troca o valor ou, se o item não existe, cria o item (só em `.ini`).
pub fn set_or_add(text: &mut String, section: &str, key: &str, value: &str) {
    if set(text, Format::Ini, section, key, value) {
        return;
    }
    let end = if text.contains("\r\n") || text.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let item = format!("{key}={value}{end}");
    let after_header = lines(text)
        .find(|(_, line)| header(line).is_some_and(|name| name.eq_ignore_ascii_case(section)))
        .map(|(start, line)| start + line.len());
    match after_header {
        Some(at) => match text[at..].find('\n') {
            Some(i) => text.insert_str(at + i + 1, &item),
            None => text.push_str(&format!("{end}{item}")),
        },
        None => {
            if !text.is_empty() {
                text.push_str(if text.ends_with('\n') {
                    end
                } else {
                    "\r\n\r\n"
                });
            }
            text.push_str(&format!("[{section}]{end}{item}"));
        }
    }
}

/// Tira um item de um `.ini`, e a seção dele se ela ficar vazia.
pub fn remove(text: &mut String, section: &str, key: &str) {
    for value in ini_values(text, section, key).into_iter().rev() {
        let start = text[..value.start].rfind('\n').map_or(0, |i| i + 1);
        let end = text[value.end..]
            .find('\n')
            .map_or(text.len(), |i| value.end + i + 1);
        text.replace_range(start..end, "");
    }
    let mut emptied: Option<Range<usize>> = None;
    for (start, line) in lines(text) {
        if let Some(name) = header(line) {
            if emptied.is_some() {
                break;
            }
            if name.eq_ignore_ascii_case(section) {
                emptied = Some(start..text.len());
            }
        } else if !line.trim().is_empty() && emptied.is_some() {
            return;
        }
    }
    if let Some(range) = emptied {
        let end = lines(&text[range.start..])
            .skip(1)
            .find(|(_, line)| header(line).is_some())
            .map_or(text.len(), |(i, _)| range.start + i);
        text.replace_range(range.start..end, "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_names_ignore_case_and_other_sections() {
        let text = "[A]\nx=1\n[/Script/B]\nX = 2 \n";
        assert_eq!(get(text, Format::Ini, "/script/b", "x").unwrap(), "2");
        assert_eq!(get(text, Format::Ini, "C", "x"), None);
    }

    #[test]
    fn repeated_items_all_change() {
        let mut text = "<graphics><S value=\"1\" /><S value=\"2\" /></graphics><video><S value=\"9\" /></video>".to_owned();
        assert!(set(&mut text, Format::Gta, "graphics", "S", "0"));
        assert_eq!(
            text,
            "<graphics><S value=\"0\" /><S value=\"0\" /></graphics><video><S value=\"9\" /></video>"
        );
    }

    #[test]
    fn adding_then_removing_gives_back_the_text() {
        for original in ["", "[A]\r\nx=1\r\n", "[SystemSettings]\nr.A=1\n[B]\ny=2\n"] {
            let mut text = original.to_owned();
            set_or_add(&mut text, "SystemSettings", "r.X", "0");
            set_or_add(&mut text, "SystemSettings", "r.Y", "0");
            assert_eq!(
                get(&text, Format::Ini, "SystemSettings", "r.X").unwrap(),
                "0"
            );
            remove(&mut text, "SystemSettings", "r.X");
            remove(&mut text, "SystemSettings", "r.Y");
            assert_eq!(text.trim_end(), original.trim_end());
        }
    }

    #[test]
    fn old_ansi_files_come_back_equal() {
        let bytes = b"[A]\r\nnome=Jo\xE3o\r\n";
        let text = Text::from_bytes(bytes);
        assert_eq!(text.encoding, Encoding::Latin1);
        assert_eq!(text.to_bytes(), bytes);
    }
}
