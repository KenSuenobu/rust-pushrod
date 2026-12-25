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

//! # Form files saved as text
//!
//! ```text
//! object Form1: TForm1
//!   Caption = 'Two'#13#10'lines'
//!   Anchors = [akLeft, akTop]
//!   Items.Strings = (
//!     'One'
//!     'Two')
//!   Columns = <
//!     item
//!       Width = 50
//!     end>
//!   Glyph.Data = {
//!     424D}
//!   object Button1: TButton
//!   end
//! end
//! ```
//!
//! `inherited` and `inline` stand in the place of `object` for a component whose other half is in
//! another form or frame.

use super::super::ImportError;
use super::super::captions::decode;
use super::stream::{Component, Limits, Value, no_form};

/// Reads a form saved as text.
///
/// # Arguments
///
/// * `text` - The file.
///
/// # Returns
///
/// The form.
///
/// # Errors
///
/// An [`ImportError`] when it is no form, or, with the line, when it is damaged or too large.
pub(super) fn parse(text: &str) -> Result<Component, ImportError> {
    let mut parser = Parser {
        text,
        at: 0,
        limits: Limits::default(),
    };
    let word = parser.word();
    let Some(inherited) = starts(word) else {
        return Err(no_form());
    };

    parser.component(inherited, 0)
}

/// Returns whether a word starts a component.
///
/// # Arguments
///
/// * `word` - The word.
///
/// # Returns
///
/// Whether another form or frame has the rest of the component; `None` when it starts none.
fn starts(word: &str) -> Option<bool> {
    if word.eq_ignore_ascii_case("object") {
        Some(false)
    } else if word.eq_ignore_ascii_case("inherited") || word.eq_ignore_ascii_case("inline") {
        Some(true)
    } else {
        None
    }
}

/// Reads the text.
struct Parser<'a> {
    /// The file.
    text: &'a str,
    /// Where it is, in bytes.
    at: usize,
    /// What may still be read.
    limits: Limits,
}

impl<'a> Parser<'a> {
    /// Passes white space, and returns what is left.
    ///
    /// # Returns
    ///
    /// The rest of the text.
    fn rest(&mut self) -> &'a str {
        let text = self.text;
        let rest = text[self.at..].trim_start();

        self.at = text.len() - rest.len();
        rest
    }

    /// Makes an error that names the line.
    ///
    /// # Arguments
    ///
    /// * `what` - What is wrong.
    ///
    /// # Returns
    ///
    /// The error.
    fn damaged(&self, what: &str) -> ImportError {
        let line = self.text[..self.at].matches('\n').count() + 1;

        ImportError(format!("it is damaged: line {line} {what}"))
    }

    /// Takes a character, if it is next.
    ///
    /// # Arguments
    ///
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `true` if it was next.
    fn takes(&mut self, c: char) -> bool {
        let next = self.rest().starts_with(c);

        if next {
            self.at += c.len_utf8();
        }

        next
    }

    /// Takes a character that must be next.
    ///
    /// # Arguments
    ///
    /// * `c` - The character.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when another is.
    fn needs(&mut self, c: char) -> Result<(), ImportError> {
        if self.takes(c) {
            Ok(())
        } else {
            Err(self.damaged(&format!("has no {c:?} where one belongs")))
        }
    }

    /// Takes a name, with the dots in it.
    ///
    /// # Returns
    ///
    /// The name; empty when none is next.
    fn word(&mut self) -> &'a str {
        let rest = self.rest();
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '&')))
            .unwrap_or(rest.len());

        self.at += end;
        &rest[..end]
    }

    /// Reads a component, after the word that starts it.
    ///
    /// # Arguments
    ///
    /// * `inherited` - Whether another form or frame has the rest of it.
    /// * `depth` - How deep it is.
    ///
    /// # Returns
    ///
    /// The component.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn component(&mut self, inherited: bool, depth: usize) -> Result<Component, ImportError> {
        self.limits.component(depth)?;

        let first = self.word().to_string();
        let mut component = Component {
            inherited,
            ..Component::default()
        };

        if self.takes(':') {
            component.name = first;
            component.class = self.word().to_string();
        } else {
            component.class = first;
        }

        if component.class.is_empty() {
            return Err(self.damaged("names no type"));
        }

        // The place among the components of the base form.
        if self.takes('[') {
            self.word();
            self.needs(']')?;
        }

        loop {
            let word = self.word();

            if let Some(inherited) = starts(word) {
                component
                    .children
                    .push(self.component(inherited, depth + 1)?);
            } else if word.eq_ignore_ascii_case("end") {
                return Ok(component);
            } else if word.is_empty() {
                return Err(self.damaged(&format!("is where {} should end", component.class)));
            } else {
                self.needs('=')?;

                let value = self.value(0)?;

                component.properties.push((word.to_string(), value));
            }
        }
    }

    /// Reads a value.
    ///
    /// # Arguments
    ///
    /// * `depth` - How many lists and collections it is in.
    ///
    /// # Returns
    ///
    /// The value.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or one too many.
    fn value(&mut self, depth: usize) -> Result<Value, ImportError> {
        self.limits.value(depth)?;

        match self.rest().chars().next() {
            Some('\'' | '#') => self.string().map(Value::Text),
            Some('[') => {
                let mut names = Vec::new();

                self.at += 1;

                while !self.takes(']') {
                    let name = self.word();

                    if name.is_empty() {
                        return Err(self.damaged("has a set with no end"));
                    }

                    self.limits.value(depth)?;
                    names.push(name.to_string());
                    self.takes(',');
                }

                Ok(Value::Set(names))
            }
            Some('(') => {
                let mut values = Vec::new();

                self.at += 1;

                while !self.takes(')') {
                    values.push(self.value(depth + 1)?);
                }

                Ok(Value::List(values))
            }
            Some('<') => {
                self.at += 1;
                self.items(depth + 1)
            }
            Some('{') => self.binary(),
            Some(c) if c.is_ascii_digit() || matches!(c, '-' | '+' | '$') => self.number(),
            _ => match self.word() {
                "" => Err(self.damaged("has no value")),
                w if w.eq_ignore_ascii_case("true") => Ok(Value::Bool(true)),
                w if w.eq_ignore_ascii_case("false") => Ok(Value::Bool(false)),
                w if w.eq_ignore_ascii_case("nil") || w.eq_ignore_ascii_case("null") => {
                    Ok(Value::Nil)
                }
                name => Ok(Value::Name(name.to_string())),
            },
        }
    }

    /// Reads a number: `12`, `-1.5E3`, or `$FF`, maybe with the letter of its kind after it.
    ///
    /// # Returns
    ///
    /// The number.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is none.
    fn number(&mut self) -> Result<Value, ImportError> {
        let rest = self.rest();

        if let Some(digits) = rest.strip_prefix('$') {
            let end = digits
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(digits.len());
            let number = u64::from_str_radix(&digits[..end], 16)
                .map_err(|_| self.damaged("has a number that is none"))?;

            self.at += end + 1;
            return Ok(Value::Int(number as i64));
        }

        let end = rest
            .char_indices()
            .find(|(at, c)| {
                let sign =
                    matches!(c, '-' | '+') && (*at == 0 || rest[..*at].ends_with(['e', 'E']));

                !(sign || c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E'))
            })
            .map_or(rest.len(), |(at, _)| at);
        let digits = &rest[..end];
        let value = match digits.parse::<i64>() {
            Ok(number) => Value::Int(number),
            Err(_) => digits
                .parse()
                .map(Value::Float)
                .map_err(|_| self.damaged("has a number that is none"))?,
        };

        self.at += end;

        // Single, currency, and date.
        if rest[end..].starts_with(['s', 'c', 'd', 'S', 'C', 'D']) {
            self.at += 1;

            if let Value::Int(number) = value {
                return Ok(Value::Float(number as f64));
            }
        }

        Ok(value)
    }

    /// Reads binary data, two digits for each byte.
    ///
    /// # Returns
    ///
    /// The data.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it has no end or something else is in it.
    fn binary(&mut self) -> Result<Value, ImportError> {
        self.at += 1;

        let rest = &self.text[self.at..];
        let end = rest
            .find('}')
            .ok_or_else(|| self.damaged("has binary data with no end"))?;
        let mut digits = rest[..end].chars().filter(|c| !c.is_whitespace());
        let mut bytes = Vec::with_capacity(end / 2);

        while let Some(high) = digits.next() {
            let byte = high
                .to_digit(16)
                .zip(digits.next().and_then(|low| low.to_digit(16)))
                .map(|(high, low)| (high * 16 + low) as u8)
                .ok_or_else(|| self.damaged("has binary data that is damaged"))?;

            bytes.push(byte);
        }

        self.at += end + 1;
        Ok(Value::Binary(bytes))
    }

    /// Reads the items of a collection, after the `<`.
    ///
    /// # Arguments
    ///
    /// * `depth` - How many lists and collections they are in.
    ///
    /// # Returns
    ///
    /// The collection.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn items(&mut self, depth: usize) -> Result<Value, ImportError> {
        let mut items = Vec::new();

        while !self.takes('>') {
            if !self.word().eq_ignore_ascii_case("item") {
                return Err(self.damaged("has something else where an item belongs"));
            }

            self.limits.value(depth)?;

            // Its number.
            if self.takes('[') {
                self.word();
                self.needs(']')?;
            }

            let mut properties = Vec::new();

            loop {
                match self.word() {
                    "" => return Err(self.damaged("is where an item should end")),
                    w if w.eq_ignore_ascii_case("end") => break,
                    name => {
                        self.needs('=')?;
                        properties.push((name.to_string(), self.value(depth)?));
                    }
                }
            }

            items.push(properties);
        }

        Ok(Value::Items(items))
    }

    /// Reads a text: quoted parts, characters by number, and `+` where it goes on on the next
    /// line.
    ///
    /// # Returns
    ///
    /// The text.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when a quoted part does not end on its line, or a number is no
    /// character.
    fn string(&mut self) -> Result<String, ImportError> {
        let mut parts = Characters::default();

        loop {
            let rest = &self.text[self.at..];

            if let Some(quoted) = rest.strip_prefix('\'') {
                let end = quoted
                    .find(['\'', '\n'])
                    .filter(|end| quoted[*end..].starts_with('\''))
                    .ok_or_else(|| self.damaged("has a text with no end"))?;

                parts.quoted(&quoted[..end]);
                self.at += end + 2;

                // Two quotes are one.
                if self.text[self.at..].starts_with('\'') {
                    parts.quoted("'");
                }
            } else if let Some(digits) = rest.strip_prefix('#') {
                let end = digits
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(digits.len());
                let number: u16 = digits[..end]
                    .parse()
                    .map_err(|_| self.damaged("has a character that is none"))?;

                parts.numbered(number);
                self.at += end + 1;
            } else {
                let before = self.at;

                if self.takes('+') && self.rest().starts_with(['\'', '#']) {
                    continue;
                }

                self.at = before;
                return Ok(parts.finish());
            }
        }
    }
}

/// The characters of a text, until it is known what their numbers mean.
#[derive(Default)]
struct Characters {
    /// The characters as Unicode's numbers.
    units: Vec<u16>,
    /// Whether every character over 127 was given by a number below 256.
    bytes: bool,
}

impl Characters {
    /// Adds a quoted part.
    ///
    /// # Arguments
    ///
    /// * `text` - The part.
    fn quoted(&mut self, text: &str) {
        // One that is there as it is says that the numbers are no bytes.
        if !text.is_ascii() {
            self.units.push(0xFFFF);
        }

        self.units.extend(text.encode_utf16());
    }

    /// Adds a character by its number.
    ///
    /// # Arguments
    ///
    /// * `number` - The number.
    fn numbered(&mut self, number: u16) {
        self.bytes |= (128..256).contains(&number);
        self.units.push(number);
    }

    /// Makes the text.  A number is one of Unicode's, or a byte: of UTF-8 in Lazarus, of
    /// Windows-1252 in the first versions of Delphi.
    ///
    /// # Returns
    ///
    /// The text.
    fn finish(self) -> String {
        let bytes: Option<Vec<u8>> = self
            .units
            .iter()
            .map(|unit| u8::try_from(*unit).ok())
            .collect();

        if let Some(bytes) = bytes.filter(|_| self.bytes) {
            return decode(&bytes);
        }

        let units: Vec<u16> = self.units.into_iter().filter(|u| *u != 0xFFFF).collect();

        String::from_utf16_lossy(&units)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads one value.
    fn value(text: &str) -> Result<Value, ImportError> {
        parse(&format!("object A: TA\n  B = {text}\nend"))
            .map(|c| c.properties.into_iter().next().unwrap().1)
    }

    /// Reads a text.
    fn string(text: &str) -> String {
        match value(text) {
            Ok(Value::Text(text)) => text,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_kind_of_value_is_read() {
        for (text, expected) in [
            ("12", Value::Int(12)),
            ("-3", Value::Int(-3)),
            ("$00FF8000", Value::Int(0xFF_8000)),
            ("1.500000000000000000", Value::Float(1.5)),
            ("-1.1E1000", Value::Float(f64::NEG_INFINITY)),
            ("1E-2", Value::Float(0.01)),
            ("2s", Value::Float(2.0)),
            ("True", Value::Bool(true)),
            ("nil", Value::Nil),
            ("Owner.Go", Value::Name("Owner.Go".to_string())),
            ("[]", Value::Set(Vec::new())),
            ("[a, b]", Value::Set(vec!["a".to_string(), "b".to_string()])),
            ("(1 'x'\n)", {
                Value::List(vec![Value::Int(1), Value::Text("x".to_string())])
            }),
            ("{\n 0aFF\n 01}", Value::Binary(vec![10, 255, 1])),
            ("<item\nA = 1\nend\nitem [3]\nend>", {
                Value::Items(vec![vec![("A".to_string(), Value::Int(1))], Vec::new()])
            }),
        ] {
            assert_eq!(value(text), Ok(expected), "{text}");
        }
    }

    #[test]
    fn texts_are_put_together() {
        assert_eq!(string("'It''s'"), "It's");
        assert_eq!(string("''"), "");
        assert_eq!(string("''''"), "'");
        assert_eq!(string("'a'#13#10'b' +\n  'c'"), "a\r\nbc");
        assert_eq!(string("#8364' '#55357#56832"), "€ 😀");
    }

    #[test]
    fn a_character_over_127_may_be_a_byte() {
        // Unicode or Windows-1252, UTF-8, and one that is there as it is.
        assert_eq!(string("'Caf'#233"), "Café");
        assert_eq!(string("#147'x'#148"), "“x”");
        assert_eq!(string("'Caf'#195#169"), "Café");
        assert_eq!(string("'Café'#195#169"), "CaféÃ©");
    }

    #[test]
    fn damage_is_named_with_its_line() {
        for (text, message) in [
            ("'x", "it is damaged: line 2 has a text with no end"),
            ("{0", "it is damaged: line 2 has binary data with no end"),
            (
                "{0}",
                "it is damaged: line 2 has binary data that is damaged",
            ),
            ("[a", "it is damaged: line 3 has"),
            ("(", "it is damaged: line 3"),
            ("<x", "it is damaged: line 2 has something else"),
            (
                "#99999",
                "it is damaged: line 2 has a character that is none",
            ),
            ("$", "it is damaged: line 2 has a number that is none"),
            ("1 2", "it is damaged: line 3 has no '='"),
        ] {
            let error = value(text).unwrap_err().0;

            assert!(error.starts_with(message), "{text}: {error}");
        }

        assert_eq!(parse("unit Unit1;"), Err(no_form()));
        assert_eq!(parse(""), Err(no_form()));
        assert!(value(&"(".repeat(100)).unwrap_err().0.contains("32 deep"));
    }
}
