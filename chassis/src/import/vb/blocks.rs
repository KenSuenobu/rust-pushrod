// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # The text of a Visual Basic form
//!
//! [`parse`] reads the part of a `.frm` file that describes the form as [`Block`]s: the form, its
//! controls, and its menus, each with its properties as written.  What follows is code
//! ([`procedures`](super::procedures)).

use super::super::model::ImportedValue;
use super::super::{ImportError, MAX_DEPTH, MAX_WIDGETS};

/// The most groups of properties inside each other.
const MAX_GROUPS: usize = 8;

/// Decodes text: UTF-8 when it is that, else Windows-1252, which Visual Basic wrote on Western
/// systems.
///
/// # Arguments
///
/// * `bytes` - The text's bytes.
///
/// # Returns
///
/// The text.
pub(super) fn decode(bytes: &[u8]) -> String {
    /// The characters of bytes `80` to `9F`; the five unused ones stay control characters.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];

    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes
            .iter()
            .map(|b| match b {
                0x80..=0x9F => HIGH[usize::from(*b) - 0x80],
                b => char::from(*b),
            })
            .collect(),
    }
}

/// A property's value as written in the file.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Raw {
    /// A value on the line itself.
    Value(ImportedValue),
    /// A record of a `.frx` file.
    Record {
        /// The file.
        file: String,
        /// Where the record starts.
        at: usize,
        /// Whether it is marked as a long text.
        long: bool,
    },
}

/// A form, control, or menu as written in the file.
#[derive(Debug, Default)]
pub(super) struct Block {
    /// The type, without Visual Basic's own `VB.`.
    pub class: String,
    /// The name.
    pub name: String,
    /// The properties, in order; those of a group are named after it, as `Font.Size`.
    pub properties: Vec<(String, Raw)>,
    /// What is inside it, front to back.
    pub children: Vec<Block>,
}

impl Block {
    /// Takes a property out.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name, compared without regard to case.
    ///
    /// # Returns
    ///
    /// Its value; `None` when it has none on its line.
    pub fn take(&mut self, name: &str) -> Option<ImportedValue> {
        let at = self.properties.iter().position(|(n, value)| {
            n.eq_ignore_ascii_case(name) && matches!(value, Raw::Value(_))
        })?;

        match self.properties.remove(at).1 {
            Raw::Value(value) => Some(value),
            Raw::Record { .. } => None,
        }
    }

    /// Takes a number out.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    ///
    /// # Returns
    ///
    /// The number; `None` when the block has none.
    pub fn number(&mut self, name: &str) -> Option<f64> {
        match self.take(name)? {
            ImportedValue::Number(n) => Some(n),
            _ => None,
        }
    }

    /// Returns whether a property is on its line with a value.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// `true` when it is.
    pub fn is(&self, name: &str, value: &ImportedValue) -> bool {
        self.properties
            .iter()
            .any(|(n, v)| n.eq_ignore_ascii_case(name) && matches!(v, Raw::Value(v) if v == value))
    }

    /// Sets a property to a value, or changes it.
    ///
    /// # Arguments
    ///
    /// * `name` - The property's name.
    /// * `value` - The value.
    pub fn set(&mut self, name: &str, value: ImportedValue) {
        match self
            .properties
            .iter_mut()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
        {
            Some((_, old)) => *old = Raw::Value(value),
            None => self.properties.push((name.to_string(), Raw::Value(value))),
        }
    }
}

/// Reads a color.
///
/// # Arguments
///
/// * `value` - The number Visual Basic writes for it: blue, green, and red bytes, or the number
///   of a system color.
///
/// # Returns
///
/// The color; `None` for a system color with no one color to stand for it, such as a button's
/// face.
fn color(value: u32) -> Option<ImportedValue> {
    let [red, green, blue, system] = value.to_le_bytes();

    match (system, red) {
        (0, _) => Some(ImportedValue::Color(red, green, blue)),
        // A window's background, then the text of menus, windows, and buttons.
        (0x80, 0x05) => Some(ImportedValue::Color(255, 255, 255)),
        (0x80, 0x07 | 0x08 | 0x12) => Some(ImportedValue::Color(0, 0, 0)),
        _ => None,
    }
}

/// Reads the value of a property.
///
/// # Arguments
///
/// * `name` - The property's name.
/// * `text` - What follows the `=`.
///
/// # Returns
///
/// The value; what it does not know becomes text.
fn value(name: &str, text: &str) -> Raw {
    let text = text.trim();
    let record = |file: &str, offset: &str, long: bool| {
        let offset = offset.split_whitespace().next()?;

        Some(Raw::Record {
            file: file.rsplit(['/', '\\']).next()?.to_string(),
            at: usize::from_str_radix(offset, 16).ok()?,
            long,
        })
    };
    let long = text.starts_with('$');

    if let Some(quoted) = text.trim_start_matches('$').strip_prefix('"') {
        let mut content = String::new();
        let mut chars = quoted.char_indices().peekable();
        let mut rest = "";

        while let Some((at, c)) = chars.next() {
            if c != '"' {
                content.push(c);
            } else if chars.peek().is_some_and(|(_, next)| *next == '"') {
                chars.next();
                content.push('"');
            } else {
                rest = &quoted[at + 1..];
                break;
            }
        }

        return rest
            .strip_prefix(':')
            .and_then(|offset| record(&content, offset, long))
            .unwrap_or(Raw::Value(ImportedValue::Text(content)));
    }

    // Visual Basic 3 writes the file's name with no quotes.
    if let Some((file, offset)) = text.rsplit_once(':')
        && file.to_ascii_lowercase().ends_with(".frx")
        && let Some(record) = record(file, offset, false)
    {
        return record;
    }

    let (plain, comment) = text
        .split_once('\'')
        .map_or((text, ""), |(plain, comment)| {
            (plain.trim(), comment.trim())
        });

    Raw::Value(match comment {
        "True" => ImportedValue::Bool(true),
        "False" => ImportedValue::Bool(false),
        _ => {
            let hex = plain
                .strip_prefix("&H")
                .and_then(|hex| u32::from_str_radix(hex.trim_end_matches('&'), 16).ok());
            let number = plain.parse().ok().filter(|n: &f64| n.is_finite());

            match (hex, number) {
                (Some(hex), _) if name.to_ascii_lowercase().ends_with("color") => {
                    color(hex).unwrap_or_else(|| ImportedValue::Text(plain.to_string()))
                }
                (Some(hex), _) => ImportedValue::Number(f64::from(hex)),
                (None, Some(number)) => ImportedValue::Number(number),
                (None, None) => ImportedValue::Text(plain.to_string()),
            }
        }
    })
}

/// Reads a file's form and what is in it.
///
/// # Arguments
///
/// * `text` - The file.
///
/// # Returns
///
/// The form, the code after it, and the notes on what is before it.
///
/// # Errors
///
/// An [`ImportError`] when it is no Visual Basic form, is damaged, or is too large.
pub(super) fn parse(text: &str) -> Result<(Block, &str, Vec<String>), ImportError> {
    let refuse = |message: String| Err(ImportError(message));
    let mut notes = Vec::new();
    let mut stack: Vec<Block> = Vec::new();
    let mut groups: Vec<String> = Vec::new();
    let mut count = 0;
    let mut read = 0;

    for line in text.split_inclusive('\n') {
        read += line.len();

        let line = line.trim();
        let (word, rest) = line
            .split_once([' ', '\t'])
            .map_or((line, ""), |(word, rest)| (word, rest.trim()));

        if word.eq_ignore_ascii_case("Begin") {
            let mut words = rest.split_whitespace();
            let class = words.next().unwrap_or_default();
            let class = match class.get(..3) {
                Some(library) if library.eq_ignore_ascii_case("VB.") => &class[3..],
                _ => class,
            };

            if stack.is_empty() {
                if class.starts_with('{') {
                    return refuse(
                        "it is an Office form, whose controls are not in the file as text"
                            .to_string(),
                    );
                }

                if !["Form", "MDIForm"]
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(class))
                {
                    return refuse(format!("it holds a {class:?}, not a form"));
                }
            }

            if stack.len() > MAX_DEPTH {
                return refuse(format!(
                    "controls are inside each other more than {MAX_DEPTH} deep"
                ));
            }

            count += 1;

            if count > MAX_WIDGETS {
                return refuse(format!("it has more than {MAX_WIDGETS} controls"));
            }

            stack.push(Block {
                class: class.to_string(),
                name: words.next().unwrap_or_default().to_string(),
                ..Block::default()
            });
        } else if stack.is_empty() {
            if word.eq_ignore_ascii_case("Object") {
                notes.push(format!(
                    "it uses the library {}",
                    rest.trim_start_matches(['=', ' '])
                ));
            } else if !line.is_empty() && !word.eq_ignore_ascii_case("VERSION") {
                return refuse("it is not a Visual Basic form".to_string());
            }
        } else if word.eq_ignore_ascii_case("BeginProperty") {
            if groups.len() == MAX_GROUPS {
                return refuse(format!(
                    "it is damaged: properties are more than {MAX_GROUPS} deep"
                ));
            }

            groups.push(
                rest.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            );
        } else if word.eq_ignore_ascii_case("EndProperty") {
            groups.pop();
        } else if line.eq_ignore_ascii_case("End") {
            groups.clear();

            let Some(block) = stack.pop() else {
                continue;
            };

            match stack.last_mut() {
                Some(parent) => parent.children.push(block),
                None => return Ok((block, &text[read..], notes)),
            }
        } else if let (Some(block), Some((name, rest))) = (stack.last_mut(), line.split_once('=')) {
            let name = name.trim();
            let value = value(name, rest);
            let name = if groups.is_empty() {
                name.to_string()
            } else {
                format!("{}.{name}", groups.join("."))
            };

            block.properties.push((name, value));
        } else if !line.is_empty() {
            notes.push(format!("the line {line:?} was not understood"));
        }
    }

    match stack.first() {
        Some(form) => refuse(format!("it is damaged: {} has no End", form.name)),
        None => refuse("it is not a Visual Basic form".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value on its line.
    fn on_line(name: &str, text: &str) -> ImportedValue {
        match value(name, text) {
            Raw::Value(value) => value,
            Raw::Record { .. } => panic!("{text} is a record"),
        }
    }

    #[test]
    fn values_are_read_as_the_file_writes_them() {
        let text = |text: &str| ImportedValue::Text(text.to_string());
        let record = |file: &str, at: usize, long: bool| Raw::Record {
            file: file.to_string(),
            at,
            long,
        };

        assert_eq!(
            on_line("Caption", "\"Say \"\"it's\"\"\""),
            text("Say \"it's\"")
        );
        assert_eq!(on_line("Visible", "0   'False"), ImportedValue::Bool(false));
        assert_eq!(
            on_line("ScaleMode", "3  'Pixel"),
            ImportedValue::Number(3.0)
        );
        assert_eq!(on_line("Size", "8.25"), ImportedValue::Number(8.25));
        assert_eq!(on_line("Shortcut", "^O"), text("^O"));
        assert_eq!(
            on_line("BackColor", "&H000080FF&"),
            ImportedValue::Color(255, 128, 0)
        );
        assert_eq!(
            on_line("BackColor", "&H80000005&"),
            ImportedValue::Color(255, 255, 255)
        );
        assert_eq!(on_line("BackColor", "&H8000000F&"), text("&H8000000F&"));
        assert_eq!(on_line("Mask", "&HFF&"), ImportedValue::Number(255.0));
        assert_eq!(
            value("Icon", "\"A b.frx\":00E8"),
            record("A b.frx", 0xE8, false)
        );
        assert_eq!(value("Text", "$\"A.frx\":0000"), record("A.frx", 0, true));
        assert_eq!(
            value("Icon", "C:\\A.FRX:030A"),
            record("A.FRX", 0x30A, false)
        );
        assert_eq!(on_line("Caption", "\"open"), text("open"));
    }

    #[test]
    fn text_that_is_not_utf_8_is_windows_1252() {
        assert_eq!(decode(b"Caf\xE9 \x80 \x93x\x94"), "Café € “x”");
        assert_eq!(decode("Café".as_bytes()), "Café");
    }
}
