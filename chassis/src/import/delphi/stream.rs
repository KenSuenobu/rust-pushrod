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

//! # The components of a Delphi or Lazarus form
//!
//! A form file holds one component with others inside it, each with its type, name, and
//! properties.  [`parse`] reads both ways it is saved into the same [`Component`]s: as text
//! ([`text`](super::text)), and as the binary stream a program is built with, which starts with
//! `TPF0`:
//!
//! ```text
//! "TPF0" component
//! component = [flags] type name {property} 0 {component} 0
//! property  = name value
//! value     = kind data
//! ```
//!
//! Older versions put the stream inside a Windows resource, whose header is skipped.

use super::super::captions::decode;
use super::super::{ImportError, MAX_DEPTH, MAX_WIDGETS};
use super::text;

/// The most values a file may hold together, those inside lists and collections too.
pub(super) const MAX_VALUES: usize = 500_000;

/// The value of a property.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    /// A whole number.
    Int(i64),
    /// A number with a fraction, or a date.
    Float(f64),
    /// `True` or `False`.
    Bool(bool),
    /// A text.
    Text(String),
    /// A name, such as `alClient`, `clRed`, or the name of a component or procedure.
    Name(String),
    /// A set, such as `[akLeft, akTop]`.
    Set(Vec<String>),
    /// A list, such as the lines of a text.
    List(Vec<Value>),
    /// A collection, such as the columns of a grid: the properties of each item.
    Items(Vec<Vec<(String, Value)>>),
    /// Binary data, such as a picture.
    Binary(Vec<u8>),
    /// Nothing.
    Nil,
}

/// A component, with what is inside it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Component {
    /// Its type, such as `TButton`.
    pub(super) class: String,
    /// Its name; may be empty.
    pub(super) name: String,
    /// Whether another form or frame has the rest of it.
    pub(super) inherited: bool,
    /// Its properties, in the file's order.
    pub(super) properties: Vec<(String, Value)>,
    /// The components inside it, in the file's order.
    pub(super) children: Vec<Component>,
}

/// Finds a property.
///
/// # Arguments
///
/// * `properties` - The properties.
/// * `name` - The name, compared without regard to case.
///
/// # Returns
///
/// Its value; `None` when it is not there.
pub(super) fn find<'a>(properties: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    properties
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

impl Component {
    /// Returns a property.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name, compared without regard to case.
    ///
    /// # Returns
    ///
    /// Its value; `None` when it is not there.
    pub(super) fn get(&self, name: &str) -> Option<&Value> {
        find(&self.properties, name)
    }

    /// Takes a property out.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name, compared without regard to case.
    ///
    /// # Returns
    ///
    /// Its value; `None` when it is not there.
    pub(super) fn take(&mut self, name: &str) -> Option<Value> {
        let at = self
            .properties
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case(name))?;

        Some(self.properties.remove(at).1)
    }

    /// Adds a property, in the place of one with the same name.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name.
    /// * `value` - Its value.
    pub(super) fn set(&mut self, name: &str, value: Value) {
        self.take(name);
        self.properties.push((name.to_string(), value));
    }

    /// Returns a property that is a number.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name.
    ///
    /// # Returns
    ///
    /// The number; `None` when it is not there or is no number.
    pub(super) fn number(&self, name: &str) -> Option<f64> {
        match self.get(name)? {
            Value::Int(n) => Some(*n as f64),
            Value::Float(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }

    /// Returns a property that is true or false.
    ///
    /// # Arguments
    ///
    /// * `name` - Its name.
    ///
    /// # Returns
    ///
    /// The value; `None` when it is not there or is neither.
    pub(super) fn flag(&self, name: &str) -> Option<bool> {
        match self.get(name)? {
            Value::Bool(on) => Some(*on),
            _ => None,
        }
    }

    /// Returns whether a property is a name.
    ///
    /// # Arguments
    ///
    /// * `property` - The property.
    /// * `name` - The name, compared without regard to case.
    ///
    /// # Returns
    ///
    /// `true` if it is that name.
    pub(super) fn is(&self, property: &str, name: &str) -> bool {
        matches!(self.get(property), Some(Value::Name(n)) if n.eq_ignore_ascii_case(name))
    }

    /// Returns whether it is of a type.
    ///
    /// # Arguments
    ///
    /// * `classes` - The types, compared without regard to case.
    ///
    /// # Returns
    ///
    /// `true` if it is of one of them.
    pub(super) fn is_a(&self, classes: &[&str]) -> bool {
        classes.iter().any(|c| c.eq_ignore_ascii_case(&self.class))
    }
}

/// What may still be read, since a small file can ask for much.
#[derive(Debug)]
pub(super) struct Limits {
    /// The components.
    components: usize,
    /// The values.
    values: usize,
}

impl Default for Limits {
    /// Creates the limits of one file.
    ///
    /// # Returns
    ///
    /// The limits.
    fn default() -> Self {
        Self {
            components: MAX_WIDGETS,
            values: MAX_VALUES,
        }
    }
}

impl Limits {
    /// Counts a component.
    ///
    /// # Arguments
    ///
    /// * `depth` - How deep it is; `0` for the form.
    ///
    /// # Returns
    ///
    /// `Ok(())` if there may be one more, that deep.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when there are too many, or it is too deep.
    pub(super) fn component(&mut self, depth: usize) -> Result<(), ImportError> {
        if depth > MAX_DEPTH {
            return Err(ImportError(format!(
                "its components are inside each other more than {MAX_DEPTH} deep"
            )));
        }

        self.components = self.components.checked_sub(1).ok_or_else(|| {
            ImportError(format!("the form has more than {MAX_WIDGETS} components"))
        })?;
        Ok(())
    }

    /// Counts a value.
    ///
    /// # Arguments
    ///
    /// * `depth` - How many lists and collections it is in.
    ///
    /// # Returns
    ///
    /// `Ok(())` if there may be one more, that deep.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when there are too many, or it is too deep.
    pub(super) fn value(&mut self, depth: usize) -> Result<(), ImportError> {
        if depth > MAX_DEPTH {
            return Err(ImportError(format!(
                "its values are inside each other more than {MAX_DEPTH} deep"
            )));
        }

        self.values = self
            .values
            .checked_sub(1)
            .ok_or_else(|| ImportError(format!("the form has more than {MAX_VALUES} values")))?;
        Ok(())
    }
}

/// Reads a form file, saved as text or binary.
///
/// # Arguments
///
/// * `bytes` - The file.
///
/// # Returns
///
/// The form.
///
/// # Errors
///
/// An [`ImportError`] when it is no form, is damaged, or is too large.
pub(super) fn parse(bytes: &[u8]) -> Result<Component, ImportError> {
    let stream = unwrap_resource(bytes);

    if let Some(rest) = stream.strip_prefix(b"TPF0") {
        let mut reader = Reader {
            bytes: rest,
            limits: Limits::default(),
        };

        return reader.component(0)?.ok_or_else(no_form);
    }

    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);

    if bytes.contains(&0) {
        return Err(no_form());
    }

    text::parse(&decode(bytes))
}

/// Says that a file is no form.
///
/// # Returns
///
/// The error.
pub(super) fn no_form() -> ImportError {
    ImportError("it is not a Delphi or Lazarus form".to_string())
}

/// Takes a stream out of the Windows resource it may be in.
///
/// # Arguments
///
/// * `bytes` - The file.
///
/// # Returns
///
/// The stream; the whole file when it is in none.
fn unwrap_resource(bytes: &[u8]) -> &[u8] {
    // The type `10` as a number, a name that ends in a zero byte, flags, and the size.
    let inside = || {
        let rest = bytes.strip_prefix(&[0xFF, 10, 0])?;
        let end = rest.iter().take(256).position(|b| *b == 0)?;

        rest.get(end + 7..)
    };

    inside().unwrap_or(bytes)
}

/// Reads a binary stream.
struct Reader<'a> {
    /// What is left of it.
    bytes: &'a [u8],
    /// What may still be read.
    limits: Limits,
}

impl<'a> Reader<'a> {
    /// Takes bytes.
    ///
    /// # Arguments
    ///
    /// * `count` - How many.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the file ends before.
    fn take(&mut self, count: usize) -> Result<&'a [u8], ImportError> {
        let (taken, rest) = self
            .bytes
            .split_at_checked(count)
            .ok_or_else(|| ImportError("it is damaged: it ends too early".to_string()))?;

        self.bytes = rest;
        Ok(taken)
    }

    /// Takes a fixed number of bytes.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// The errors of [`take`](Self::take).
    fn array<const N: usize>(&mut self) -> Result<[u8; N], ImportError> {
        let mut out = [0; N];

        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    /// Takes the four bytes of a length, and as many bytes as it says.
    ///
    /// # Arguments
    ///
    /// * `unit` - The bytes each of what it counts has.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// The errors of [`take`](Self::take).
    fn long(&mut self, unit: usize) -> Result<&'a [u8], ImportError> {
        let length = u32::from_le_bytes(self.array()?) as usize;

        self.take(length.saturating_mul(unit))
    }

    /// Takes a short text: its length in a byte, then its bytes.
    ///
    /// # Returns
    ///
    /// The text.
    ///
    /// # Errors
    ///
    /// The errors of [`take`](Self::take).
    fn short(&mut self) -> Result<String, ImportError> {
        let [length] = self.array()?;

        self.take(usize::from(length)).map(decode)
    }

    /// Reads a component, and what is inside it.
    ///
    /// # Arguments
    ///
    /// * `depth` - How deep it is.
    ///
    /// # Returns
    ///
    /// The component; `None` for the zero byte that ends a list of them.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is damaged or too large.
    fn component(&mut self, depth: usize) -> Result<Option<Component>, ImportError> {
        let mut inherited = false;

        // A byte no length of a type's name has: flags, and maybe a position.
        if let Some(flags) = self.bytes.first().filter(|b| **b & 0xF0 == 0xF0) {
            self.take(1)?;
            inherited = flags & 1 != 0;

            if flags & 2 != 0 {
                self.value(0)?;
            }
        }

        let class = self.short()?;

        if class.is_empty() {
            return Ok(None);
        }

        self.limits.component(depth)?;

        let mut component = Component {
            class,
            name: self.short()?,
            inherited,
            properties: self.properties(0)?,
            children: Vec::new(),
        };

        while let Some(child) = self.component(depth + 1)? {
            component.children.push(child);
        }

        Ok(Some(component))
    }

    /// Reads properties, up to the zero byte that ends them.
    ///
    /// # Arguments
    ///
    /// * `depth` - How many lists and collections they are in.
    ///
    /// # Returns
    ///
    /// The properties.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when they are damaged or too many.
    fn properties(&mut self, depth: usize) -> Result<Vec<(String, Value)>, ImportError> {
        let mut out = Vec::new();

        loop {
            let name = self.short()?;

            if name.is_empty() {
                return Ok(out);
            }

            out.push((name, self.value(depth)?));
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
    /// An [`ImportError`] when it is damaged, of an unknown kind, or one too many.
    fn value(&mut self, depth: usize) -> Result<Value, ImportError> {
        let [kind] = self.array()?;

        self.value_of(kind, depth)
    }

    /// Reads the data of a value.
    ///
    /// # Arguments
    ///
    /// * `kind` - Its kind.
    /// * `depth` - How many lists and collections it is in.
    ///
    /// # Returns
    ///
    /// The value.
    ///
    /// # Errors
    ///
    /// The errors of [`value`](Self::value).
    fn value_of(&mut self, kind: u8, depth: usize) -> Result<Value, ImportError> {
        self.limits.value(depth)?;

        Ok(match kind {
            0 | 13 => Value::Nil,
            1 => {
                let mut items = Vec::new();

                loop {
                    match self.array()? {
                        [0] => break Value::List(items),
                        [kind] => items.push(self.value_of(kind, depth + 1)?),
                    }
                }
            }
            2 => Value::Int(i8::from_le_bytes(self.array()?).into()),
            3 => Value::Int(i16::from_le_bytes(self.array()?).into()),
            4 => Value::Int(i32::from_le_bytes(self.array()?).into()),
            5 => Value::Float(extended(self.array()?)),
            6 => Value::Text(self.short()?),
            7 => Value::Name(self.short()?),
            8 => Value::Bool(false),
            9 => Value::Bool(true),
            10 => Value::Binary(self.long(1)?.to_vec()),
            11 => {
                let mut names = Vec::new();

                loop {
                    let name = self.short()?;

                    if name.is_empty() {
                        break Value::Set(names);
                    }

                    self.limits.value(depth)?;
                    names.push(name);
                }
            }
            12 | 20 => Value::Text(decode(self.long(1)?)),
            14 => self.items(depth)?,
            15 => Value::Float(f32::from_le_bytes(self.array()?).into()),
            16 => Value::Float(i64::from_le_bytes(self.array()?) as f64 / 10_000.0),
            17 | 21 | 23 => Value::Float(f64::from_le_bytes(self.array()?)),
            18 => {
                let units: Vec<u16> = self
                    .long(2)?
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|unit| u16::from_le_bytes(*unit))
                    .collect();

                Value::Text(String::from_utf16_lossy(&units))
            }
            19 | 22 => Value::Int(i64::from_le_bytes(self.array()?)),
            kind => {
                return Err(ImportError(format!(
                    "it is damaged: there is no value of the kind {kind}"
                )));
            }
        })
    }

    /// Reads the items of a collection.
    ///
    /// # Arguments
    ///
    /// * `depth` - How many lists and collections it is in.
    ///
    /// # Returns
    ///
    /// The collection.
    ///
    /// # Errors
    ///
    /// The errors of [`value`](Self::value).
    fn items(&mut self, depth: usize) -> Result<Value, ImportError> {
        let mut items = Vec::new();

        loop {
            match self.array()? {
                [0] => return Ok(Value::Items(items)),
                [1] => {
                    self.limits.value(depth + 1)?;
                    items.push(self.properties(depth + 1)?);
                }
                // The item's number.
                [kind] => {
                    self.value_of(kind, depth + 1)?;
                }
            }
        }
    }
}

/// Reads a number of 80 bits.
///
/// # Arguments
///
/// * `bytes` - 64 bits of the number, then 15 of its power of two and its sign.
///
/// # Returns
///
/// The nearest number; infinity for one that is too large.
fn extended(bytes: [u8; 10]) -> f64 {
    let [a, b, c, d, e, f, g, h, low, high] = bytes;
    let whole = u64::from_le_bytes([a, b, c, d, e, f, g, h]) as f64;
    let head = u16::from_le_bytes([low, high]);
    let power = i32::from(head & 0x7FFF) - 16_383 - 63;
    // In two steps, since the power alone may be too small for a number that is not.
    let half = power / 2;
    let size = whole * 2f64.powi(half) * 2f64.powi(power - half);

    if whole == 0.0 {
        0.0
    } else if head & 0x8000 == 0 {
        size
    } else {
        -size
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Writes a form as the binary stream a program is built with.
    ///
    /// # Arguments
    ///
    /// * `component` - The form.
    ///
    /// # Returns
    ///
    /// The file.
    pub(in crate::import::delphi) fn binary(component: &Component) -> Vec<u8> {
        let mut out = b"TPF0".to_vec();

        write_component(&mut out, component);
        out
    }

    /// Writes a short text.
    fn write_short(out: &mut Vec<u8>, text: &str) {
        out.push(text.len().try_into().unwrap());
        out.extend(text.as_bytes());
    }

    /// Writes a component.
    fn write_component(out: &mut Vec<u8>, component: &Component) {
        if component.inherited {
            out.push(0xF1);
        }

        write_short(out, &component.class);
        write_short(out, &component.name);
        write_properties(out, &component.properties);

        for child in &component.children {
            write_component(out, child);
        }

        out.push(0);
    }

    /// Writes properties.
    fn write_properties(out: &mut Vec<u8>, properties: &[(String, Value)]) {
        for (name, value) in properties {
            write_short(out, name);
            write_value(out, value);
        }

        out.push(0);
    }

    /// Writes a number of 80 bits.
    fn write_extended(out: &mut Vec<u8>, number: f64) {
        let bits = number.abs().to_bits();
        let sign = if number < 0.0 { 0x8000 } else { 0 };
        let (whole, head) = if number == 0.0 {
            (0, 0)
        } else if number.is_infinite() {
            // Larger than any number of 64 bits.
            (1 << 63, 16_383 + 3_000)
        } else {
            let power = (bits >> 52) as u16;

            ((bits << 11) | (1 << 63), power + 16_383 - 1_023)
        };

        out.extend(whole.to_le_bytes());
        out.extend((head | sign).to_le_bytes());
    }

    /// Writes a value.
    fn write_value(out: &mut Vec<u8>, value: &Value) {
        match value {
            Value::Int(n) => {
                if let Ok(n) = i8::try_from(*n) {
                    out.push(2);
                    out.extend(n.to_le_bytes());
                } else if let Ok(n) = i16::try_from(*n) {
                    out.push(3);
                    out.extend(n.to_le_bytes());
                } else if let Ok(n) = i32::try_from(*n) {
                    out.push(4);
                    out.extend(n.to_le_bytes());
                } else {
                    out.push(19);
                    out.extend(n.to_le_bytes());
                }
            }
            Value::Float(n) => {
                out.push(5);
                write_extended(out, *n);
            }
            Value::Bool(on) => out.push(if *on { 9 } else { 8 }),
            Value::Text(text) if text.is_ascii() && text.len() < 256 => {
                out.push(6);
                write_short(out, text);
            }
            Value::Text(text) => {
                let units: Vec<u16> = text.encode_utf16().collect();

                out.push(18);
                out.extend((units.len() as u32).to_le_bytes());
                out.extend(units.iter().flat_map(|u| u.to_le_bytes()));
            }
            Value::Name(name) => {
                out.push(7);
                write_short(out, name);
            }
            Value::Set(names) => {
                out.push(11);
                names.iter().for_each(|name| write_short(out, name));
                out.push(0);
            }
            Value::List(values) => {
                out.push(1);
                values.iter().for_each(|value| write_value(out, value));
                out.push(0);
            }
            Value::Items(items) => {
                out.push(14);

                for item in items {
                    out.push(1);
                    write_properties(out, item);
                }

                out.push(0);
            }
            Value::Binary(bytes) => {
                out.push(10);
                out.extend((bytes.len() as u32).to_le_bytes());
                out.extend(bytes);
            }
            Value::Nil => out.push(13),
        }
    }

    /// Reads one value of a stream.
    fn value(bytes: &[u8]) -> Result<Value, ImportError> {
        Reader {
            bytes,
            limits: Limits::default(),
        }
        .value(0)
    }

    #[test]
    fn every_kind_of_value_is_read() {
        for (bytes, expected) in [
            (&b"\0"[..], Value::Nil),
            (b"\x01\x02\x05\x02\x06\0", {
                Value::List(vec![Value::Int(5), Value::Int(6)])
            }),
            (b"\x02\xFF", Value::Int(-1)),
            (b"\x03\0\x01", Value::Int(256)),
            (b"\x04\0\0\x01\0", Value::Int(65_536)),
            (b"\x05\0\0\0\0\0\0\0\xC0\0\xC0", Value::Float(-3.0)),
            (b"\x06\x02Hi", Value::Text("Hi".to_string())),
            (b"\x07\x05clRed", Value::Name("clRed".to_string())),
            (b"\x08", Value::Bool(false)),
            (b"\x09", Value::Bool(true)),
            (b"\x0A\x02\0\0\0\x01\x02", Value::Binary(vec![1, 2])),
            (b"\x0B\x01a\x01b\0", {
                Value::Set(vec!["a".to_string(), "b".to_string()])
            }),
            (b"\x0C\x04\0\0\0Caf\xE9", Value::Text("Café".to_string())),
            (b"\x0D", Value::Nil),
            (b"\x0E\x02\x07\x01\x01A\x09\0\0", {
                Value::Items(vec![vec![("A".to_string(), Value::Bool(true))]])
            }),
            (b"\x0F\0\0\xC0\x3F", Value::Float(1.5)),
            (b"\x10\x10\x27\0\0\0\0\0\0", Value::Float(1.0)),
            (b"\x11\0\0\0\0\0\0\xF0\x3F", Value::Float(1.0)),
            (b"\x12\x01\0\0\0\xAC\x20", Value::Text("€".to_string())),
            (b"\x13\0\0\0\0\x01\0\0\0", Value::Int(1 << 32)),
            (b"\x14\x02\0\0\0\xC3\xA9", Value::Text("é".to_string())),
            (b"\x15\0\0\0\0\0\0\0\x40", Value::Float(2.0)),
            (b"\x16\x01\0\0\0\0\0\0\0", Value::Int(1)),
            (b"\x17\0\0\0\0\0\0\0\x40", Value::Float(2.0)),
        ] {
            assert_eq!(value(bytes), Ok(expected), "{bytes:?}");
        }

        assert!(value(b"\x18").is_err());
        assert!(value(b"\x0A\xFF\xFF\xFF\xFF").is_err());
        assert!(value(b"\x12\xFF\xFF\xFF\xFF").is_err());
        assert!(value(&[1; 1000]).unwrap_err().0.contains("32 deep"));
    }

    #[test]
    fn a_stream_may_be_in_a_resource_and_have_flags() {
        let stream = b"TPF0\xF1\x06TForm1\x05Form1\0\xF2\x02\x03\x07TButton\x02Go\0\0\0";
        let form = parse(stream).unwrap();

        assert!(form.inherited);
        assert_eq!(
            (form.class.as_str(), form.name.as_str()),
            ("TForm1", "Form1")
        );
        assert_eq!(form.children[0].name, "Go");
        assert!(!form.children[0].inherited);

        let resource = [&b"\xFF\x0A\0TFORM1\0\x30\x10\x40\0\0\0"[..], stream].concat();

        assert_eq!(parse(&resource), Ok(form));
    }
}
