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

//! # The form file format
//!
//! [`FormFile`] is the in-memory form of a form file: a table of forms, a table of objects (the
//! widgets, linked into trees by object number), an image pool, and a symbol table.  Strings are
//! plain `String`s here; the writer builds the string pool and the reader resolves it, so the
//! pool is only a detail of the bytes.
//!
//! The byte layout is specified in `docs/FORM_FORMAT.md`.  In short, everything is little-endian,
//! the header holds the magic `PRSC`, the version, and the offset and size of each section, and
//! each object's properties are a block of tag-length-value entries so a reader skips tags it
//! does not know and old readers keep working when new properties are added.
//!
//! Reading never panics: every offset, length, and object number is checked, and a damaged file
//! is a [`FormError`].
//!
//! ```
//! use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
//!
//! let mut file = FormFile::new();
//! let mut button = ObjectRecord::new("pushrod.button");
//! button.properties.push(Property::named("text", FormValue::Text("OK".to_string())));
//! let root = file.add_object(None, button);
//! file.add_form("Sample", root);
//!
//! let bytes = file.to_bytes().unwrap();
//! assert_eq!(&bytes[0..4], b"PRSC");
//! assert_eq!(FormFile::from_bytes(&bytes).unwrap(), file);
//! ```

use super::resources::{Resources, read_form_ids, write_form_ids};
use crate::color::Color;
use std::cell::Cell;
use std::collections::HashMap;
use std::fmt;

/// The four bytes every form file starts with.
pub const MAGIC: [u8; 4] = *b"PRSC";

/// The format version this library writes and the newest it reads.
pub const FORMAT_VERSION: u16 = 1;

/// The object number that means "no object" (no parent, no child, no sibling).
pub const NO_OBJECT: u32 = u32::MAX;

/// The most memory, in bytes, that [`FormFile::from_bytes`] spends on what one file *refers to*
/// rather than holds: 64 MiB.
///
/// A file stores each string once, in its string pool, and each property block once, but any
/// number of objects, forms, symbols, and properties may refer to the same string or block.  The
/// reader copies a string each time something names it and decodes a block each time an object
/// points at it, so a small file could otherwise ask for gigabytes.  Every such copy (the string's
/// bytes, and the size of each decoded property) counts against this limit, and a file that goes
/// over it is rejected with [`FormError::TooLarge`].
///
/// Everything else the reader builds is at most a small multiple of the file's own size: entry
/// counts are checked against the bytes that remain, and image and resource data are copied once.
pub const MAX_DECODED_SIZE: usize = 64 * 1024 * 1024;

/// The property-block offset that means "this object has no properties".
const NO_PROPERTIES: u32 = u32::MAX;

/// The size of the header in bytes when the file has no resources.
const HEADER_LEN: usize = 56;

/// The size of the header in bytes when the file has a resource section.
const HEADER_LEN_RESOURCES: usize = 64;

/// The size of one object record in bytes.
const OBJECT_LEN: usize = 48;

/// The property tags defined by version 1.  Tags are `u16`; readers skip any other tag.
mod tag {
    /// A property stored by name: name (string index), value kind, value.
    pub const NAMED: u16 = 1;
    /// The layout a container applies to its children.
    pub const LAYOUT: u16 = 2;
    /// The layout parameters of a child inside its parent's layout.
    pub const CHILD_LAYOUT: u16 = 3;
    /// One validator of a field (see `form::validation`).
    pub const VALIDATOR: u16 = 4;
    /// The validation settings of a form, on its root object.
    pub const VALIDATION_SETTINGS: u16 = 5;
}

/// The value kinds of a named property.
mod kind {
    /// A true or false value: one byte.
    pub const BOOL: u8 = 0;
    /// A whole number: `i64`.
    pub const INT: u8 = 1;
    /// A number with a fractional part: `f64`.
    pub const FLOAT: u8 = 2;
    /// Text: a string index.
    pub const TEXT: u8 = 3;
    /// A color: red, green, blue, alpha bytes.
    pub const COLOR: u8 = 4;
    /// An image: an index into the image pool.
    pub const IMAGE: u8 = 5;
    /// A string resource: the `u32` ID of an entry in the resource section's string table.
    pub const STRING: u8 = 6;
    /// An image resource: the `u32` ID of an entry in the resource section's image table.
    pub const IMAGE_RESOURCE: u8 = 7;
    /// An icon resource: the `u32` ID of an entry in the resource section's icon table.
    pub const ICON_RESOURCE: u8 = 8;
}

/// A failure reading or writing a form file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormError {
    /// The bytes do not start with the `PRSC` magic.
    BadMagic,
    /// The file is a newer version than this library reads.
    UnsupportedVersion {
        /// The version the file declares.
        version: u16,
    },
    /// The file ends before something it declares.
    Truncated {
        /// What was being read.
        what: &'static str,
    },
    /// The file is internally inconsistent (a bad index, a cycle, a broken link, bad UTF-8).
    Invalid {
        /// What is wrong.
        message: String,
    },
    /// A value is too large for the format (more than `u32::MAX` entries or bytes), or a file
    /// being read would need more than [`MAX_DECODED_SIZE`] bytes of decoded strings and
    /// properties.
    TooLarge {
        /// What was too large.
        what: &'static str,
    },
}

impl FormError {
    /// Builds a [`FormError::Invalid`].
    ///
    /// # Arguments
    ///
    /// * `message` - What is wrong.
    ///
    /// # Returns
    ///
    /// The error.
    pub(super) fn invalid(message: impl Into<String>) -> Self {
        FormError::Invalid {
            message: message.into(),
        }
    }
}

impl fmt::Display for FormError {
    /// Writes a one-line, human-readable description of the error.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormError::BadMagic => write!(f, "not a form file (missing PRSC magic)"),
            FormError::UnsupportedVersion { version } => write!(
                f,
                "form file version {version} is newer than the supported version {FORMAT_VERSION}"
            ),
            FormError::Truncated { what } => {
                write!(f, "form file is truncated while reading {what}")
            }
            FormError::Invalid { message } => write!(f, "invalid form file: {message}"),
            FormError::TooLarge { what } => {
                write!(f, "{what} is too large for the form file format")
            }
        }
    }
}

impl std::error::Error for FormError {}

/// A typed value of a named property.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum FormValue {
    /// A true or false value.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number with a fractional part.
    Float(f64),
    /// Text.
    Text(String),
    /// A color.
    Color(Color),
    /// An image, by its number in the image pool.
    Image(u32),
    /// A string resource, by its ID in the resource section's string table.  The loader gives
    /// the widget the string's text, so the text can change without changing the form.
    String(u32),
    /// An image resource, by its ID in the resource section's image table.  The loader gives the
    /// widget a key that draws the image's bytes, so replacing the image's file changes every
    /// widget that shows it.
    ImageResource(u32),
    /// An icon resource, by its ID in the resource section's icon table.  The loader gives the
    /// widget the icon's image, selected-state image, and caption.
    IconResource(u32),
}

/// The layout a container applies to its children: a layout kind and its parameters.
///
/// The kind codes are defined in `docs/FORM_FORMAT.md`; the format stores them without
/// interpreting them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct LayoutSpec {
    /// The layout kind code (`0` is none).
    pub kind: u8,
    /// The kind's parameters (spacing, columns, and so on).
    pub params: Vec<i32>,
}

impl LayoutSpec {
    /// Builds a layout spec.  Fields added in a later 1.x release take their defaults.
    ///
    /// # Arguments
    ///
    /// * `kind` - The layout kind code (`0` is none), as defined in `docs/FORM_FORMAT.md`.
    /// * `params` - The kind's parameters (spacing, columns, and so on).
    ///
    /// # Returns
    ///
    /// The layout spec.
    pub fn new(kind: u8, params: Vec<i32>) -> Self {
        Self { kind, params }
    }
}

/// A child's parameters inside its parent's layout.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ChildLayout {
    /// The share of spare space the child takes (`0` takes none).
    pub stretch: u16,
    /// The horizontal alignment code.
    pub horizontal: u8,
    /// The vertical alignment code.
    pub vertical: u8,
    /// The margins: left, top, right, bottom.
    pub margins: [u32; 4],
    /// The grid cell: column, row, column span, row span.
    pub cell: [u16; 4],
}

/// One entry of an object's property block.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Property {
    /// A property stored by name, such as `text` or `value`.
    Named {
        /// The property name.
        name: String,
        /// The value.
        value: FormValue,
    },
    /// The layout this container applies to its children.
    Layout(LayoutSpec),
    /// This child's layout parameters.
    ChildLayout(ChildLayout),
    /// One validator of this field (see [`crate::form::validation`]).
    Validator(ValidatorRecord),
    /// The validation settings of the form whose root this object is.
    ValidationSettings(ValidationSettingsRecord),
}

/// A field's validator as stored in a form file (property tag 4).  Which parameters are used
/// depends on `kind`; see [`Validator::to_record`](crate::form::validation::Validator::to_record).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ValidatorRecord {
    /// The kind: `0` required, `1` length, `2` pattern, `3` range, `4` matches, `5` custom.
    pub kind: u8,
    /// The field's own timing code (`0` on leave, `1` on change, `2` on submit), or
    /// [`ValidatorRecord::FORM_WHEN`] to follow the form.
    pub when: u8,
    /// The message: [`FormValue::Text`] or a [`FormValue::String`] resource.
    pub message: FormValue,
    /// The summary's own message, if any: [`FormValue::Text`] or [`FormValue::String`].
    pub summary: Option<FormValue>,
    /// The smallest length or value.
    pub min: f64,
    /// The largest length or value.
    pub max: f64,
    /// The pattern, or a custom check's name.
    pub text: String,
    /// The object number of the field a matches check compares with, or [`NO_OBJECT`].
    pub object: u32,
}

impl ValidatorRecord {
    /// The timing code that means "follow the form's timing".
    pub const FORM_WHEN: u8 = 255;
}

/// A form's validation settings as stored in a form file (property tag 5, on the form's root).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ValidationSettingsRecord {
    /// When fields are checked by default: `0` on leave, `1` on change, `2` on submit.
    pub when: u8,
    /// Whether the default button is disabled while the form shows an error.
    pub disable_default_when_invalid: bool,
}

impl Property {
    /// Builds a named property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The property.
    pub fn named(name: &str, value: FormValue) -> Self {
        Property::Named {
            name: name.to_string(),
            value,
        }
    }
}

/// One widget in the object table.  Its number is its index in [`FormFile::objects`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ObjectRecord {
    /// The registered type name, such as `pushrod.button`.
    pub type_name: String,
    /// The parent's object number, or [`NO_OBJECT`] for a root.
    pub parent: u32,
    /// The first child's object number, or [`NO_OBJECT`].
    pub first_child: u32,
    /// The next sibling's object number, or [`NO_OBJECT`].
    pub next_sibling: u32,
    /// The left edge, relative to the parent.
    pub x: i32,
    /// The top edge, relative to the parent.
    pub y: i32,
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
    /// The behavior flags.
    pub behavior: u32,
    /// The state flags.
    pub state: u32,
    /// The anchors (which edges follow the parent).
    pub anchors: u32,
    /// The properties, in order.
    pub properties: Vec<Property>,
}

impl ObjectRecord {
    /// Creates an object with no links, no size, and no properties.
    ///
    /// # Arguments
    ///
    /// * `type_name` - The registered type name.
    ///
    /// # Returns
    ///
    /// The record.
    pub fn new(type_name: &str) -> Self {
        ObjectRecord {
            type_name: type_name.to_string(),
            parent: NO_OBJECT,
            first_child: NO_OBJECT,
            next_sibling: NO_OBJECT,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            behavior: 0,
            state: 0,
            anchors: 0,
            properties: Vec::new(),
        }
    }
}

/// The number of a widget inside a form: its object number in the form file.  Generated ID
/// constants (see [`codegen`](super::codegen)) have this type, so a callback attaches by number
/// and a renamed or removed widget breaks the build instead of attaching to the wrong widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormIndex(pub u32);

impl From<FormIndex> for u32 {
    /// Converts an index to its object number.
    ///
    /// # Arguments
    ///
    /// * `index` - The index.
    ///
    /// # Returns
    ///
    /// The object number.
    fn from(index: FormIndex) -> u32 {
        index.0
    }
}

/// One entry of the form table.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FormEntry {
    /// The form's name.
    pub name: String,
    /// The object number of the form's root.
    pub root: u32,
    /// The form's stable ID, from 1.  It is assigned once by [`FormFile::add_form`] and never
    /// reused or renumbered, so removing or reordering forms leaves every other form's ID alone.
    pub id: u32,
}

/// One entry of the image pool.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageEntry {
    /// The image's name.
    pub name: String,
    /// The encoded image bytes (for example a PNG file), stored untouched.
    pub data: Vec<u8>,
}

/// What a [`Symbol`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SymbolKind {
    /// The name of an object number (an ID constant).
    Id,
    /// The name of an action a program binds to.
    Action,
}

/// One entry of the symbol table: a stable number and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Symbol {
    /// What the symbol names.
    pub kind: SymbolKind,
    /// The number: an object number for [`SymbolKind::Id`], an action number otherwise.
    pub id: u32,
    /// The name, such as `OK_BUTTON` or `save`.
    pub name: String,
}

/// A whole form file in memory.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct FormFile {
    /// The forms: a name and the root object of each.
    pub forms: Vec<FormEntry>,
    /// The object table; an object's number is its index.
    pub objects: Vec<ObjectRecord>,
    /// The image pool; an image's number is its index.
    pub images: Vec<ImageEntry>,
    /// The symbol table.
    pub symbols: Vec<Symbol>,
    /// The resource tables: strings, images, icons, files, menus, and alerts.
    pub resources: Resources,
    /// The lowest ID the next form may take, kept only when a removed form's ID would otherwise
    /// be given out again; `0` when it is one past the largest ID in use.  See
    /// [`FormFile::next_form_id`].
    form_id_floor: u32,
}

impl FormFile {
    /// Creates an empty form file.
    ///
    /// # Returns
    ///
    /// The empty file.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a copy of the file in a language: the string table holds each string's
    /// translation into that language where there is one ([`Resources::localized`]).  Load a
    /// form from the copy to show it in the language, for example the one chosen at startup.
    ///
    /// # Arguments
    ///
    /// * `language` - The language's tag, such as `fr`; a language with no translation gives an
    ///   unchanged copy.
    ///
    /// # Returns
    ///
    /// The localized copy.
    ///
    /// ```
    /// use pushrod::form::{FormFile, Translation};
    ///
    /// let mut file = FormFile::new();
    /// let ok = file.resources.strings.add("OK", "OK".to_string()).unwrap();
    /// let mut german = Translation::new("de");
    ///
    /// german.strings.insert(ok, "Gut".to_string());
    /// file.resources.translations.push(german);
    ///
    /// let de = file.localized("de");
    /// assert_eq!(de.resources.strings.get(ok).unwrap().value, "Gut");
    /// ```
    pub fn localized(&self, language: &str) -> FormFile {
        let mut copy = self.clone();

        copy.resources = self.resources.localized(language);
        copy
    }

    /// Adds an object, linking it as the last child of `parent`.
    ///
    /// # Arguments
    ///
    /// * `parent` - The parent's object number, or `None` for a root.  A number that is not an
    ///   object leaves the record unlinked; [`FormFile::validate`] reports it.
    /// * `record` - The object.  Its `parent`, `first_child`, and `next_sibling` are replaced.
    ///
    /// # Returns
    ///
    /// The new object's number.
    pub fn add_object(&mut self, parent: Option<u32>, mut record: ObjectRecord) -> u32 {
        let number = self.objects.len() as u32;
        record.first_child = NO_OBJECT;
        record.next_sibling = NO_OBJECT;
        record.parent = parent.unwrap_or(NO_OBJECT);
        let last = parent.and_then(|p| self.children(p).last().copied());
        self.objects.push(record);
        if let Some(parent) = parent {
            if let Some(last) = last {
                self.objects[last as usize].next_sibling = number;
            } else if let Some(p) = self.objects.get_mut(parent as usize) {
                p.first_child = number;
            }
        }
        number
    }

    /// Adds a form to the end of the form table under the next unused ID.
    ///
    /// # Arguments
    ///
    /// * `name` - The form's name.
    /// * `root` - The object number of the form's root.
    ///
    /// # Returns
    ///
    /// The new form's ID.
    pub fn add_form(&mut self, name: &str, root: u32) -> u32 {
        let id = self.next_form_id();

        self.forms.push(FormEntry {
            name: name.to_string(),
            root,
            id,
        });
        self.normalize_form_ids();
        id
    }

    /// Returns the ID the next form added will take: one past the largest ID ever given out, so
    /// a removed form's ID is never reused.
    ///
    /// # Returns
    ///
    /// The ID, at least 1.
    pub fn next_form_id(&self) -> u32 {
        let largest = self.forms.iter().map(|f| f.id).max().unwrap_or(0);

        self.form_id_floor.max(largest.saturating_add(1)).max(1)
    }

    /// Removes a form from the form table.  Its objects stay in the object table, so no object
    /// number changes, and its ID is retired: no later form takes it.
    ///
    /// # Arguments
    ///
    /// * `name` - The form's name.
    ///
    /// # Returns
    ///
    /// The removed entry, or `None` if no form has that name.
    pub fn remove_form(&mut self, name: &str) -> Option<FormEntry> {
        let index = self.forms.iter().position(|f| f.name == name)?;
        let next = self.next_form_id();
        let entry = self.forms.remove(index);

        self.form_id_floor = next;
        self.normalize_form_ids();
        Some(entry)
    }

    /// Returns a form by its ID.
    ///
    /// # Arguments
    ///
    /// * `id` - The form's ID.
    ///
    /// # Returns
    ///
    /// The entry, or `None` if no form has that ID.
    pub fn form_by_id(&self, id: u32) -> Option<&FormEntry> {
        self.forms.iter().find(|f| f.id == id)
    }

    /// Forgets the floor when it adds nothing: when the next ID is one past the largest in use
    /// anyway.  Keeps two files with the same forms and the same next ID equal.
    fn normalize_form_ids(&mut self) {
        let largest = self.forms.iter().map(|f| f.id).max().unwrap_or(0);

        if self.form_id_floor <= largest.saturating_add(1) {
            self.form_id_floor = 0;
        }
    }

    /// Returns whether the form IDs are what a file without a form ID table means: 1, 2, 3, ...
    /// in table order, with nothing retired.
    ///
    /// # Returns
    ///
    /// `true` when the form ID table need not be written.
    fn form_ids_are_positional(&self) -> bool {
        self.form_id_floor == 0
            && self
                .forms
                .iter()
                .zip(1u32..)
                .all(|(form, position)| form.id == position)
    }

    /// Adds an image to the pool.
    ///
    /// # Arguments
    ///
    /// * `name` - The image's name.
    /// * `data` - The encoded image bytes.
    ///
    /// # Returns
    ///
    /// The image's number in the pool.
    pub fn add_image(&mut self, name: &str, data: Vec<u8>) -> u32 {
        self.images.push(ImageEntry {
            name: name.to_string(),
            data,
        });
        (self.images.len() - 1) as u32
    }

    /// Adds a symbol.
    ///
    /// # Arguments
    ///
    /// * `kind` - What the symbol names.
    /// * `id` - The number.
    /// * `name` - The name.
    pub fn add_symbol(&mut self, kind: SymbolKind, id: u32, name: &str) {
        self.symbols.push(Symbol {
            kind,
            id,
            name: name.to_string(),
        });
    }

    /// Returns the form with a name.
    ///
    /// # Arguments
    ///
    /// * `name` - The form's name.
    ///
    /// # Returns
    ///
    /// The entry, or `None`.
    pub fn form(&self, name: &str) -> Option<&FormEntry> {
        self.forms.iter().find(|f| f.name == name)
    }

    /// Returns the object numbers of an object's children, in order.
    ///
    /// # Arguments
    ///
    /// * `number` - The parent's object number.
    ///
    /// # Returns
    ///
    /// The children (empty for a leaf, an unknown number, or a damaged chain).
    pub fn children(&self, number: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut next = self
            .objects
            .get(number as usize)
            .map_or(NO_OBJECT, |o| o.first_child);
        while next != NO_OBJECT && out.len() <= self.objects.len() {
            out.push(next);
            next = self
                .objects
                .get(next as usize)
                .map_or(NO_OBJECT, |o| o.next_sibling);
        }
        out
    }

    /// Returns the object number of a symbol name.
    ///
    /// # Arguments
    ///
    /// * `name` - The symbol name.
    ///
    /// # Returns
    ///
    /// The number of the first [`SymbolKind::Id`] symbol with the name, or `None`.
    pub fn id_of(&self, name: &str) -> Option<u32> {
        self.symbols
            .iter()
            .find(|s| s.kind == SymbolKind::Id && s.name == name)
            .map(|s| s.id)
    }

    /// Checks that the file is consistent: every number is in range, every link agrees with its
    /// parent, no object is reached twice, every image reference exists, and the resources are
    /// consistent ([`Resources::validate`]).
    ///
    /// # Returns
    ///
    /// `Ok(())` when the file is consistent.
    ///
    /// # Errors
    ///
    /// [`FormError::Invalid`] naming the first problem.
    pub fn validate(&self) -> Result<(), FormError> {
        let count = self.objects.len();
        let in_range = |n: u32| n == NO_OBJECT || (n as usize) < count;
        for (i, o) in self.objects.iter().enumerate() {
            if !in_range(o.parent) || !in_range(o.first_child) || !in_range(o.next_sibling) {
                return Err(FormError::invalid(format!(
                    "object {i} links to a missing object"
                )));
            }
            for p in &o.properties {
                if let Property::Named {
                    value: FormValue::Image(n),
                    ..
                } = p
                    && (*n as usize) >= self.images.len()
                {
                    return Err(FormError::invalid(format!(
                        "object {i} uses missing image {n}"
                    )));
                }
                if let Property::Named {
                    value: FormValue::String(id),
                    ..
                } = p
                    && self.resources.strings.get(*id).is_none()
                {
                    return Err(FormError::invalid(format!(
                        "object {i} uses missing string {id}"
                    )));
                }
                if let Property::Named {
                    value: FormValue::ImageResource(id),
                    ..
                } = p
                    && self.resources.images.get(*id).is_none()
                {
                    return Err(FormError::invalid(format!(
                        "object {i} uses missing image resource {id}"
                    )));
                }
                if let Property::Named {
                    value: FormValue::IconResource(id),
                    ..
                } = p
                    && self.resources.icons.get(*id).is_none()
                {
                    return Err(FormError::invalid(format!(
                        "object {i} uses missing icon {id}"
                    )));
                }
            }
        }
        // Walk every child chain: each child must name its parent and be reached once.
        let mut seen = vec![false; count];
        for (i, o) in self.objects.iter().enumerate() {
            let mut next = o.first_child;
            while next != NO_OBJECT {
                let n = next as usize;
                if seen[n] {
                    return Err(FormError::invalid(format!(
                        "object {n} is linked more than once"
                    )));
                }
                seen[n] = true;
                if self.objects[n].parent != i as u32 {
                    return Err(FormError::invalid(format!(
                        "object {n} is a child of {i} but names parent {}",
                        self.objects[n].parent
                    )));
                }
                next = self.objects[n].next_sibling;
            }
        }
        for (i, o) in self.objects.iter().enumerate() {
            if o.parent == NO_OBJECT {
                if seen[i] {
                    return Err(FormError::invalid(format!(
                        "root object {i} is also a child"
                    )));
                }
            } else if !seen[i] {
                return Err(FormError::invalid(format!(
                    "object {i} is not in its parent's child list"
                )));
            }
        }
        // Every object must reach a root: walk up with a bound to catch parent cycles.
        for i in 0..count {
            let mut at = i;
            let mut steps = 0;
            while self.objects[at].parent != NO_OBJECT {
                at = self.objects[at].parent as usize;
                steps += 1;
                if steps > count {
                    return Err(FormError::invalid(format!(
                        "object {i} is in a parent cycle"
                    )));
                }
            }
        }
        let mut form_ids = std::collections::HashSet::new();
        for f in &self.forms {
            if (f.root as usize) >= count {
                return Err(FormError::invalid(format!(
                    "form \"{}\" has missing root {}",
                    f.name, f.root
                )));
            }
            if f.id == 0 || !form_ids.insert(f.id) {
                return Err(FormError::invalid(format!(
                    "form \"{}\" has a zero or repeated ID {}",
                    f.name, f.id
                )));
            }
        }
        self.resources.validate()
    }

    /// Writes the file as bytes in the current format version.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// [`FormError::Invalid`] when the file is inconsistent ([`FormFile::validate`]), and
    /// [`FormError::TooLarge`] when it exceeds the format's limits.
    pub fn to_bytes(&self) -> Result<Vec<u8>, FormError> {
        self.validate()?;
        let mut pool = StringPool::default();

        // Property blocks first, so the object table can hold their offsets.
        let mut props = Vec::new();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for o in &self.objects {
            if o.properties.is_empty() {
                offsets.push(NO_PROPERTIES);
                continue;
            }
            offsets.push(to_u32(props.len(), "property section")?);
            let mut block = Vec::new();
            for p in &o.properties {
                write_property(&mut block, p, &mut pool)?;
            }
            put_u32(&mut props, to_u32(block.len(), "property block")?);
            props.extend_from_slice(&block);
        }

        let mut forms = Vec::new();
        put_u32(&mut forms, to_u32(self.forms.len(), "form table")?);
        for f in &self.forms {
            put_u32(&mut forms, pool.add(&f.name)?);
            put_u32(&mut forms, f.root);
        }

        let mut objects = Vec::new();
        put_u32(&mut objects, to_u32(self.objects.len(), "object table")?);
        for (o, offset) in self.objects.iter().zip(&offsets) {
            put_u32(&mut objects, pool.add(&o.type_name)?);
            put_u32(&mut objects, o.parent);
            put_u32(&mut objects, o.first_child);
            put_u32(&mut objects, o.next_sibling);
            put_i32(&mut objects, o.x);
            put_i32(&mut objects, o.y);
            put_u32(&mut objects, o.width);
            put_u32(&mut objects, o.height);
            put_u32(&mut objects, o.behavior);
            put_u32(&mut objects, o.state);
            put_u32(&mut objects, o.anchors);
            put_u32(&mut objects, *offset);
        }

        let mut images = Vec::new();
        put_u32(&mut images, to_u32(self.images.len(), "image pool")?);
        for img in &self.images {
            put_u32(&mut images, pool.add(&img.name)?);
            put_u32(&mut images, to_u32(img.data.len(), "image")?);
            images.extend_from_slice(&img.data);
        }

        let mut symbols = Vec::new();
        put_u32(&mut symbols, to_u32(self.symbols.len(), "symbol table")?);
        for s in &self.symbols {
            symbols.push(match s.kind {
                SymbolKind::Id => 0,
                SymbolKind::Action => 1,
            });
            put_u32(&mut symbols, s.id);
            put_u32(&mut symbols, pool.add(&s.name)?);
        }

        let strings = pool.into_bytes()?;
        let mut resources = self.resources.to_section()?;
        let positional = self.form_ids_are_positional();

        // Form IDs that are not simply 1, 2, 3, ... ride in the resource section as one more
        // table, which older readers skip.
        if !positional {
            let ids: Vec<u32> = self.forms.iter().map(|f| f.id).collect();

            write_form_ids(&mut resources, self.next_form_id(), &ids)?;
        }

        let mut sections = vec![&forms, &objects, &props, &strings, &images, &symbols];
        // The resource section needs a longer header; a file without resources keeps the short
        // one, so it is byte-for-byte what a reader without resource support expects.
        let header_len = if self.resources.is_empty() && positional {
            HEADER_LEN
        } else {
            sections.push(&resources);
            HEADER_LEN_RESOURCES
        };
        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&(header_len as u16).to_le_bytes());
        let mut offset = header_len;
        for s in &sections {
            put_u32(&mut out, to_u32(offset, "file")?);
            put_u32(&mut out, to_u32(s.len(), "section")?);
            offset += s.len();
        }
        to_u32(offset, "file")?;
        for s in &sections {
            out.extend_from_slice(s);
        }
        Ok(out)
    }

    /// Reads a form file.
    ///
    /// Property tags and value kinds this version does not define are skipped, so a file written
    /// by a newer library with extra properties still loads.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file's bytes.
    ///
    /// # Returns
    ///
    /// The file.
    ///
    /// # Errors
    ///
    /// A [`FormError`] describing why the bytes are not a valid form file: a wrong magic, a newer
    /// version, a truncated section, or an inconsistent table.  [`FormError::TooLarge`] when the
    /// strings and properties the file refers to would take more than [`MAX_DECODED_SIZE`] bytes
    /// to decode.  Nothing panics on malformed input.
    pub fn from_bytes(bytes: &[u8]) -> Result<FormFile, FormError> {
        if bytes.len() < 4 || bytes[0..4] != MAGIC {
            return Err(FormError::BadMagic);
        }
        let mut head = Reader::new(bytes, "header");
        head.skip(4)?;
        let version = head.u16()?;
        if version > FORMAT_VERSION {
            return Err(FormError::UnsupportedVersion { version });
        }
        let header_len = head.u16()? as usize;
        if header_len < HEADER_LEN {
            return Err(FormError::invalid("header is too short"));
        }
        let mut section = |what: &'static str| -> Result<&[u8], FormError> {
            let offset = head.u32()? as usize;
            let length = head.u32()? as usize;
            let end = offset
                .checked_add(length)
                .ok_or(FormError::Truncated { what })?;
            bytes.get(offset..end).ok_or(FormError::Truncated { what })
        };
        let forms = section("form table")?;
        let objects = section("object table")?;
        let props = section("property section")?;
        let strings = section("string pool")?;
        let images = section("image pool")?;
        let symbols = section("symbol table")?;
        // A header long enough for it names the resource section; a shorter one has none.
        let resources = if header_len >= HEADER_LEN_RESOURCES {
            section("resource section")?
        } else {
            &[]
        };

        let pool = read_strings(strings)?;
        let mut file = FormFile::new();

        let mut r = Reader::new(forms, "form table");
        for _ in 0..r.count(8)? {
            let name = pool.get(r.u32()?)?;
            file.forms.push(FormEntry {
                name,
                root: r.u32()?,
                id: to_u32(file.forms.len() + 1, "form table")?,
            });
        }

        let mut r = Reader::new(objects, "object table");
        for _ in 0..r.count(OBJECT_LEN)? {
            let type_name = pool.get(r.u32()?)?;
            let mut o = ObjectRecord::new(&type_name);
            o.parent = r.u32()?;
            o.first_child = r.u32()?;
            o.next_sibling = r.u32()?;
            o.x = r.i32()?;
            o.y = r.i32()?;
            o.width = r.u32()?;
            o.height = r.u32()?;
            o.behavior = r.u32()?;
            o.state = r.u32()?;
            o.anchors = r.u32()?;
            let offset = r.u32()?;
            if offset != NO_PROPERTIES {
                o.properties = read_property_block(props, offset as usize, &pool)?;
            }
            file.objects.push(o);
        }

        let mut r = Reader::new(images, "image pool");
        for _ in 0..r.count(8)? {
            let name = pool.get(r.u32()?)?;
            let len = r.u32()? as usize;
            file.images.push(ImageEntry {
                name,
                data: r.take(len)?.to_vec(),
            });
        }

        let mut r = Reader::new(symbols, "symbol table");
        for _ in 0..r.count(9)? {
            let kind = match r.u8()? {
                0 => SymbolKind::Id,
                1 => SymbolKind::Action,
                other => return Err(FormError::invalid(format!("unknown symbol kind {other}"))),
            };
            let id = r.u32()?;
            let name = pool.get(r.u32()?)?;
            file.symbols.push(Symbol { kind, id, name });
        }

        file.resources = Resources::from_section(resources)?;

        // Without a form ID table, the forms are numbered 1, 2, 3, ... as written.
        if let Some((next, ids)) = read_form_ids(resources)? {
            if ids.len() != file.forms.len() {
                return Err(FormError::invalid(format!(
                    "the form ID table has {} IDs for {} forms",
                    ids.len(),
                    file.forms.len()
                )));
            }
            if ids.iter().any(|&id| id >= next) {
                return Err(FormError::invalid(
                    "a form ID is at or above the next form ID",
                ));
            }
            for (form, id) in file.forms.iter_mut().zip(ids) {
                form.id = id;
            }
            file.form_id_floor = next;
            file.normalize_form_ids();
        }

        file.validate()?;
        Ok(file)
    }
}

/// Converts a length to `u32`, or reports the format limit.
///
/// # Arguments
///
/// * `n` - The length.
/// * `what` - What the length measures, for the error.
///
/// # Returns
///
/// The length as `u32`.
///
/// # Errors
///
/// [`FormError::TooLarge`] when `n` does not fit.
pub(super) fn to_u32(n: usize, what: &'static str) -> Result<u32, FormError> {
    u32::try_from(n).map_err(|_| FormError::TooLarge { what })
}

/// Appends a little-endian `u32`.
///
/// # Arguments
///
/// * `out` - The bytes to append to.
/// * `v` - The value.
pub(super) fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Appends a little-endian `i32`.
fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// The string pool the writer builds: each distinct string is stored once.
#[derive(Default)]
struct StringPool {
    strings: Vec<String>,
    index: HashMap<String, u32>,
}

impl StringPool {
    /// Adds a string (or finds it) and returns its number.
    fn add(&mut self, s: &str) -> Result<u32, FormError> {
        if let Some(n) = self.index.get(s) {
            return Ok(*n);
        }
        let n = to_u32(self.strings.len(), "string pool")?;
        self.strings.push(s.to_string());
        self.index.insert(s.to_string(), n);
        Ok(n)
    }

    /// Encodes the pool: a count, then each string as a length and UTF-8 bytes.
    fn into_bytes(self) -> Result<Vec<u8>, FormError> {
        let mut out = Vec::new();
        put_u32(&mut out, to_u32(self.strings.len(), "string pool")?);
        for s in &self.strings {
            put_u32(&mut out, to_u32(s.len(), "string")?);
            out.extend_from_slice(s.as_bytes());
        }
        Ok(out)
    }
}

/// The strings a reader decoded, and what is left of the file's [`MAX_DECODED_SIZE`] budget.
struct ReadPool {
    strings: Vec<String>,
    budget: Cell<usize>,
}

impl ReadPool {
    /// Returns a copy of string `n`, charging its length to the budget.
    ///
    /// # Errors
    ///
    /// [`FormError::Invalid`] when the number is out of range, and [`FormError::TooLarge`] when
    /// the copy would go over the budget.
    fn get(&self, n: u32) -> Result<String, FormError> {
        let s = self
            .strings
            .get(n as usize)
            .ok_or_else(|| FormError::invalid(format!("string {n} does not exist")))?;

        self.spend(s.len())?;
        Ok(s.clone())
    }

    /// Charges `n` bytes of decoded data to the budget.
    ///
    /// # Errors
    ///
    /// [`FormError::TooLarge`] when fewer than `n` bytes are left.
    fn spend(&self, n: usize) -> Result<(), FormError> {
        let left = self
            .budget
            .get()
            .checked_sub(n)
            .ok_or(FormError::TooLarge {
                what: "the decoded form (strings and properties)",
            })?;

        self.budget.set(left);
        Ok(())
    }
}

/// Decodes the string pool section, with a fresh [`MAX_DECODED_SIZE`] budget.
fn read_strings(bytes: &[u8]) -> Result<ReadPool, FormError> {
    let mut r = Reader::new(bytes, "string pool");
    let count = r.count(4)?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let len = r.u32()? as usize;
        let text = std::str::from_utf8(r.take(len)?)
            .map_err(|_| FormError::invalid("a string is not valid UTF-8"))?;
        out.push(text.to_string());
    }
    Ok(ReadPool {
        strings: out,
        budget: Cell::new(MAX_DECODED_SIZE),
    })
}

/// Appends one property as a tag-length-value entry.
fn write_property(out: &mut Vec<u8>, p: &Property, pool: &mut StringPool) -> Result<(), FormError> {
    let mut body = Vec::new();
    let tag = match p {
        Property::Named { name, value } => {
            put_u32(&mut body, pool.add(name)?);
            match value {
                FormValue::Bool(b) => {
                    body.push(kind::BOOL);
                    body.push(u8::from(*b));
                }
                FormValue::Int(i) => {
                    body.push(kind::INT);
                    body.extend_from_slice(&i.to_le_bytes());
                }
                FormValue::Float(f) => {
                    body.push(kind::FLOAT);
                    body.extend_from_slice(&f.to_le_bytes());
                }
                FormValue::Text(t) => {
                    body.push(kind::TEXT);
                    put_u32(&mut body, pool.add(t)?);
                }
                FormValue::Color(c) => {
                    body.push(kind::COLOR);
                    body.extend_from_slice(&[c.r, c.g, c.b, c.a]);
                }
                FormValue::Image(n) => {
                    body.push(kind::IMAGE);
                    put_u32(&mut body, *n);
                }
                FormValue::String(id) => {
                    body.push(kind::STRING);
                    put_u32(&mut body, *id);
                }
                FormValue::ImageResource(id) => {
                    body.push(kind::IMAGE_RESOURCE);
                    put_u32(&mut body, *id);
                }
                FormValue::IconResource(id) => {
                    body.push(kind::ICON_RESOURCE);
                    put_u32(&mut body, *id);
                }
            }
            tag::NAMED
        }
        Property::Layout(l) => {
            body.push(l.kind);
            put_u32(&mut body, to_u32(l.params.len(), "layout parameters")?);
            for v in &l.params {
                put_i32(&mut body, *v);
            }
            tag::LAYOUT
        }
        Property::ChildLayout(c) => {
            body.extend_from_slice(&c.stretch.to_le_bytes());
            body.push(c.horizontal);
            body.push(c.vertical);
            for m in c.margins {
                put_u32(&mut body, m);
            }
            for v in c.cell {
                body.extend_from_slice(&v.to_le_bytes());
            }
            tag::CHILD_LAYOUT
        }
        Property::Validator(v) => {
            body.push(v.kind);
            body.push(v.when);
            write_message(&mut body, &v.message, pool)?;
            match &v.summary {
                Some(summary) => write_message(&mut body, summary, pool)?,
                None => {
                    body.push(NO_MESSAGE);
                    put_u32(&mut body, 0);
                }
            }
            body.extend_from_slice(&v.min.to_le_bytes());
            body.extend_from_slice(&v.max.to_le_bytes());
            put_u32(&mut body, pool.add(&v.text)?);
            put_u32(&mut body, v.object);
            tag::VALIDATOR
        }
        Property::ValidationSettings(v) => {
            body.push(v.when);
            body.push(u8::from(v.disable_default_when_invalid));
            tag::VALIDATION_SETTINGS
        }
    };
    out.extend_from_slice(&tag.to_le_bytes());
    put_u32(out, to_u32(body.len(), "property")?);
    out.extend_from_slice(&body);
    Ok(())
}

/// Reads the property block at `offset` in the property section.
fn read_property_block(
    section: &[u8],
    offset: usize,
    pool: &ReadPool,
) -> Result<Vec<Property>, FormError> {
    let tail = section.get(offset..).ok_or(FormError::Truncated {
        what: "property block",
    })?;
    let mut r = Reader::new(tail, "property block");
    let len = r.u32()? as usize;
    let mut r = Reader::new(r.take(len)?, "property block");
    let mut out = Vec::new();
    while !r.is_empty() {
        let tag = r.u16()?;
        let len = r.u32()? as usize;
        let mut body = Reader::new(r.take(len)?, "property");
        // Many objects may point at one block, so each decoded property counts.
        pool.spend(std::mem::size_of::<Property>())?;
        let property = match tag {
            tag::NAMED => read_named(&mut body, pool)?,
            tag::LAYOUT => {
                let kind = body.u8()?;
                let count = body.count(4)?;
                let mut params = Vec::with_capacity(count);
                for _ in 0..count {
                    params.push(body.i32()?);
                }
                Some(Property::Layout(LayoutSpec { kind, params }))
            }
            tag::CHILD_LAYOUT => {
                let stretch = body.u16()?;
                let horizontal = body.u8()?;
                let vertical = body.u8()?;
                let margins = [body.u32()?, body.u32()?, body.u32()?, body.u32()?];
                let cell = [body.u16()?, body.u16()?, body.u16()?, body.u16()?];
                Some(Property::ChildLayout(ChildLayout {
                    stretch,
                    horizontal,
                    vertical,
                    margins,
                    cell,
                }))
            }
            tag::VALIDATOR => {
                let kind = body.u8()?;
                let when = body.u8()?;
                let message = read_message(&mut body, pool)?;
                let summary = read_message(&mut body, pool)?;
                let min = f64::from_le_bytes(body.array()?);
                let max = f64::from_le_bytes(body.array()?);
                let text = pool.get(body.u32()?)?;
                let object = body.u32()?;
                // A validator whose message kind this version does not know is skipped.
                message.map(|message| {
                    Property::Validator(ValidatorRecord {
                        kind,
                        when,
                        message,
                        summary,
                        min,
                        max,
                        text,
                        object,
                    })
                })
            }
            tag::VALIDATION_SETTINGS => {
                let when = body.u8()?;
                let disable_default_when_invalid = body.u8()? != 0;
                Some(Property::ValidationSettings(ValidationSettingsRecord {
                    when,
                    disable_default_when_invalid,
                }))
            }
            _ => None, // An unknown tag: its length was consumed, so it is skipped.
        };
        out.extend(property);
    }
    Ok(out)
}

/// The message kind of a validator with no summary message of its own.
const NO_MESSAGE: u8 = 255;

/// Appends a validator message: a value kind ([`kind::TEXT`] or [`kind::STRING`]) and a `u32`.
///
/// # Errors
///
/// [`FormError::Invalid`] for any other kind of value, and [`FormError::TooLarge`] when the
/// string pool is full.
fn write_message(
    body: &mut Vec<u8>,
    value: &FormValue,
    pool: &mut StringPool,
) -> Result<(), FormError> {
    match value {
        FormValue::Text(text) => {
            body.push(kind::TEXT);
            put_u32(body, pool.add(text)?);
        }
        FormValue::String(id) => {
            body.push(kind::STRING);
            put_u32(body, *id);
        }
        _ => {
            return Err(FormError::invalid(
                "a validator message must be text or a string resource",
            ));
        }
    }
    Ok(())
}

/// Reads a validator message; `None` for [`NO_MESSAGE`] or a kind this version does not define.
///
/// # Errors
///
/// [`FormError::Truncated`] when the bytes run out, and the string pool's errors.
fn read_message(body: &mut Reader<'_>, pool: &ReadPool) -> Result<Option<FormValue>, FormError> {
    let kind = body.u8()?;
    let value = body.u32()?;
    Ok(match kind {
        kind::TEXT => Some(FormValue::Text(pool.get(value)?)),
        kind::STRING => Some(FormValue::String(value)),
        _ => None,
    })
}

/// Reads a named property; `None` when its value kind is not defined in this version.
fn read_named(body: &mut Reader<'_>, pool: &ReadPool) -> Result<Option<Property>, FormError> {
    let name = pool.get(body.u32()?)?;
    let value = match body.u8()? {
        kind::BOOL => FormValue::Bool(body.u8()? != 0),
        kind::INT => FormValue::Int(i64::from_le_bytes(body.array()?)),
        kind::FLOAT => FormValue::Float(f64::from_le_bytes(body.array()?)),
        kind::TEXT => FormValue::Text(pool.get(body.u32()?)?),
        kind::COLOR => {
            let [r, g, b, a] = body.array()?;
            FormValue::Color(Color { r, g, b, a })
        }
        kind::IMAGE => FormValue::Image(body.u32()?),
        kind::STRING => FormValue::String(body.u32()?),
        kind::IMAGE_RESOURCE => FormValue::ImageResource(body.u32()?),
        kind::ICON_RESOURCE => FormValue::IconResource(body.u32()?),
        _ => return Ok(None),
    };
    Ok(Some(Property::Named { name, value }))
}

/// A bounds-checked cursor over bytes.
pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    what: &'static str,
}

impl<'a> Reader<'a> {
    /// Creates a reader.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The bytes to read.
    /// * `what` - What the bytes are, for errors.
    ///
    /// # Returns
    ///
    /// The reader, positioned at the start.
    pub(super) fn new(bytes: &'a [u8], what: &'static str) -> Self {
        Reader { bytes, at: 0, what }
    }

    /// Whether every byte has been read.
    ///
    /// # Returns
    ///
    /// `true` when nothing remains.
    pub(super) fn is_empty(&self) -> bool {
        self.at >= self.bytes.len()
    }

    /// Takes the next `n` bytes.
    ///
    /// # Arguments
    ///
    /// * `n` - The number of bytes.
    ///
    /// # Returns
    ///
    /// The bytes.
    ///
    /// # Errors
    ///
    /// [`FormError::Truncated`] when fewer than `n` remain.
    pub(super) fn take(&mut self, n: usize) -> Result<&'a [u8], FormError> {
        let end = self
            .at
            .checked_add(n)
            .ok_or(FormError::Truncated { what: self.what })?;
        let out = self
            .bytes
            .get(self.at..end)
            .ok_or(FormError::Truncated { what: self.what })?;
        self.at = end;
        Ok(out)
    }

    /// Skips `n` bytes.
    fn skip(&mut self, n: usize) -> Result<(), FormError> {
        self.take(n).map(|_| ())
    }

    /// Takes the next `N` bytes as an array.
    fn array<const N: usize>(&mut self) -> Result<[u8; N], FormError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    /// Reads one byte.
    ///
    /// # Returns
    ///
    /// The byte.
    ///
    /// # Errors
    ///
    /// [`FormError::Truncated`] when none remains.
    pub(super) fn u8(&mut self) -> Result<u8, FormError> {
        Ok(self.array::<1>()?[0])
    }

    /// Reads a little-endian `u16`.
    ///
    /// # Returns
    ///
    /// The value.
    ///
    /// # Errors
    ///
    /// [`FormError::Truncated`] when too few bytes remain.
    pub(super) fn u16(&mut self) -> Result<u16, FormError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    /// Reads a little-endian `u32`.
    ///
    /// # Returns
    ///
    /// The value.
    ///
    /// # Errors
    ///
    /// [`FormError::Truncated`] when too few bytes remain.
    pub(super) fn u32(&mut self) -> Result<u32, FormError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    /// Reads a little-endian `i32`.
    fn i32(&mut self) -> Result<i32, FormError> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    /// Reads an entry count and checks the rest of the data could hold that many entries of at
    /// least `min_size` bytes, so a lying count cannot force a huge allocation.
    ///
    /// # Arguments
    ///
    /// * `min_size` - The smallest size of one entry in bytes.
    ///
    /// # Returns
    ///
    /// The count.
    ///
    /// # Errors
    ///
    /// [`FormError::Truncated`] when the data cannot hold that many entries.
    pub(super) fn count(&mut self, min_size: usize) -> Result<usize, FormError> {
        let n = self.u32()? as usize;
        let remaining = self.bytes.len() - self.at;
        if n.checked_mul(min_size).is_none_or(|need| need > remaining) {
            return Err(FormError::Truncated { what: self.what });
        }
        Ok(n)
    }
}
