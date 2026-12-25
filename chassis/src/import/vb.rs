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

//! # Visual Basic forms
//!
//! Reads the forms of Visual Basic 3 to 6: `.frm` files, saved as text.
//!
//! ```text
//! VERSION 5.00
//! Begin VB.Form Form1
//!    ClientHeight    =   3000
//!    Begin VB.CommandButton Command1
//!       Caption         =   "&OK"
//!       Left            =   120
//!    End
//! End
//! Attribute VB_Name = "Form1"
//! Private Sub Command1_Click()
//! End Sub
//! ```
//!
//! The controls are read as `blocks` first, then turned into the model.
//!
//! * **Positions and sizes** are in twips, 15 to a pixel, whatever the `ScaleMode` of the form or
//!   picture box is.  Only the ends of a `Line` are in its units.
//! * **A line of text** gets a least height, which goes into the changes when its control was
//!   lower.
//! * **A longer text** than its control is wide gets the free space to its right, for the same
//!   reason.  What is still cut off goes into the changes, since a label on a form is one line.
//! * **Order**: the file lists the front control first; labels and pictures are behind
//!   every other control.
//! * **Pictures, long texts, and lists** are in a `.frx` file beside the form (`frx`).  One that
//!   is missing goes into the notes.
//! * **A control array** gives numbered widgets, `Digit(0)` and `Digit(1)`, whose events share a
//!   handler.
//! * **An event procedure** is a `Sub` named after a control and an event (`procedures`).
//! * **A control of another maker** has a type with its library's name, `MSComctlLib.Slider`, and
//!   so has no match in [`TABLE`].

use std::collections::HashMap;
use std::sync::Arc;

use super::matching::{Table, row, rows};
use super::model::{
    ImportedEvent, ImportedForm, ImportedMenu, ImportedProperty, ImportedValue, ImportedWidget,
};
use super::pictures::{Decoder, Picture};
use super::{Beside, ImportError, MAX_BESIDE_BYTES, Reader};

mod blocks;
mod frx;
mod procedures;

use blocks::{Block, Raw, decode, parse};

/// Twips in a pixel, at the 96 dots per inch the forms were drawn for.
const TWIPS: f64 = 15.0;

/// Twips in a hundredth of a millimeter, the unit of the sizes other makers' controls store.
const EXTENT: f64 = 1440.0 / 2540.0;

/// The most events the controls may handle together: each control of an array counts.
const MAX_EVENTS: usize = 20_000;

/// The longest procedure name checked against the controls; Visual Basic allows 255 characters.
const MAX_NAME: usize = 255;

/// The most `.frx` files one form reads; Visual Basic writes one.
const MAX_FRX: usize = 4;

/// The largest value of a scroll bar that gives none.
const SCROLL_MAX: f64 = 32_767.0;

/// The farthest position and largest size read, in pixels: far more than a form keeps, and small
/// enough to add up.
const FARTHEST: f64 = 1e9;

/// The controls with a line of text and no more room than it needs, with the least height of each in
/// pixels: Pushrod's text is larger than Visual Basic's, and would be cut off in a lower one.
const LINES: [(&str, f64); 6] = [
    ("Label", 20.0),
    ("CheckBox", 20.0),
    ("OptionButton", 20.0),
    ("TextBox", 24.0),
    ("ComboBox", 24.0),
    ("DriveListBox", 24.0),
];

/// The controls whose text is widened into the free space beside them, with the pixels each needs
/// beside its text.
const WIDENED: [(&str, i64); 3] = [("Label", 4), ("CheckBox", 26), ("OptionButton", 26)];

/// The controls Visual Basic draws on the form itself, behind every control with a window.
const LIGHT: [&str; 4] = ["Label", "Image", "Line", "Shape"];

/// What Visual Basic's names become in Pushrod.  `CommandButton (picture)`, `Picture`, and the
/// `Vertical` property are the reader's own.
pub static TABLE: Table = Table {
    widgets: &[
        row(
            "CommandButton",
            "pushrod.button",
            rows!["Caption" => "text" Text],
            rows!["Click" => "Clicked"],
        ),
        row(
            "CommandButton (picture)",
            "pushrod.image_button",
            rows!["Caption" => "text" Text, "Picture" => "image" Image],
            rows!["Click" => "Clicked"],
        ),
        row(
            "CheckBox",
            "pushrod.check_box",
            rows![
                "Caption" => "text" Text,
                "Value" => "checked" Bool,
                "BackColor" => "color" Color,
            ],
            rows!["Click" => "Toggled"],
        ),
        row(
            "OptionButton",
            "pushrod.radio_button",
            rows![
                "Caption" => "text" Text,
                "Value" => "checked" Bool,
                "BackColor" => "color" Color,
            ],
            rows!["Click" => "Toggled"],
        ),
        row(
            "Label",
            "pushrod.text",
            rows![
                "Caption" => "text" Text,
                "UseMnemonic" => "mnemonic" Bool,
                "BackColor" => "color" Color,
                "ForeColor" => "font_color" Color,
            ],
            rows![],
        ),
        row(
            "TextBox",
            "pushrod.text_field",
            rows!["Text" => "text" Text, "BackColor" => "color" Color],
            rows!["Change" => "TextChanged", "Validate" => "EditingFinished"],
        ),
        row(
            "ComboBox",
            "pushrod.text_field",
            rows!["Text" => "text" Text, "BackColor" => "color" Color],
            rows!["Change" => "TextChanged", "Click" => "TextChanged"],
        ),
        row(
            "DriveListBox",
            "pushrod.text_field",
            rows![],
            rows!["Change" => "TextChanged"],
        ),
        row(
            "ListBox",
            "pushrod.list_view",
            rows![
                "List" => "items" Text,
                "MultiSelect" => "selection_mode" Text,
                "BackColor" => "color" Color,
            ],
            rows!["Click" => "SelectionChanged", "DblClick" => "Activated"],
        ),
        row(
            "DirListBox",
            "pushrod.list_view",
            rows![],
            rows!["Click" => "SelectionChanged", "Change" => "Activated"],
        ),
        row(
            "FileListBox",
            "pushrod.list_view",
            rows![],
            rows!["Click" => "SelectionChanged", "DblClick" => "Activated"],
        ),
        row(
            "HScrollBar",
            "pushrod.slider",
            rows![
                "Min" => "min" Number,
                "Max" => "max" Number,
                "SmallChange" => "step" Number,
                "Value" => "value" Number,
            ],
            rows!["Change" => "ValueChanged", "Scroll" => "ValueChanged"],
        ),
        row(
            "VScrollBar",
            "pushrod.slider",
            rows![
                "Min" => "min" Number,
                "Max" => "max" Number,
                "SmallChange" => "step" Number,
                "Value" => "value" Number,
                "Vertical" => "vertical" Bool,
            ],
            rows!["Change" => "ValueChanged", "Scroll" => "ValueChanged"],
        ),
        row(
            "Frame",
            "pushrod.group_box",
            rows!["Caption" => "title" Text, "BackColor" => "color" Color],
            rows![],
        ),
        row(
            "PictureBox",
            "pushrod.frame",
            rows!["BorderStyle" => "border_width" Whole, "BackColor" => "color" Color],
            rows![],
        ),
        row(
            "Image",
            "pushrod.image",
            rows!["Picture" => "path" Image],
            rows![],
        ),
        row(
            "Picture",
            "pushrod.image",
            rows!["Picture" => "path" Image],
            rows![],
        ),
        row(
            "Line",
            "pushrod.separator",
            rows!["Vertical" => "vertical" Bool, "BorderColor" => "line_color" Color],
            rows![],
        ),
        row(
            "Shape",
            "pushrod.frame",
            rows![
                "BorderWidth" => "border_width" Whole,
                "BorderColor" => "border_color" Color,
                "BackColor" => "color" Color,
            ],
            rows![],
        ),
    ],
    form: rows!["BackColor" => "color" Color],
    properties: rows![
        "Enabled" => "enabled" Bool,
        "Visible" => "hidden" Not,
        "ToolTipText" => "tooltip" Text,
    ],
    events: rows![
        "GotFocus" => "FocusGained",
        "LostFocus" => "FocusLost",
        "KeyDown" => "KeyPressed",
        "KeyPress" => "KeyPressed",
    ],
};

/// The reader of Visual Basic forms.
#[derive(Debug, Clone, Copy, Default)]
pub struct VisualBasic;

impl Reader for VisualBasic {
    /// Returns the format's name.
    ///
    /// # Returns
    ///
    /// `Visual Basic form`.
    fn name(&self) -> &'static str {
        "Visual Basic form"
    }

    /// Returns how the names of Visual Basic's forms end.
    ///
    /// # Returns
    ///
    /// `.frm`.
    fn extensions(&self) -> &'static [&'static str] {
        &[".frm"]
    }

    /// Returns what Visual Basic's names become in Pushrod.
    ///
    /// # Returns
    ///
    /// [`TABLE`].
    fn table(&self) -> &'static Table {
        &TABLE
    }

    /// Reads a form as if no `.frx` file were beside it.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The `.frm` file.
    ///
    /// # Returns
    ///
    /// Its one form.
    ///
    /// # Errors
    ///
    /// The errors of [`read_with`](Self::read_with).
    fn read(&self, bytes: &[u8]) -> Result<Vec<ImportedForm>, ImportError> {
        self.read_with(bytes, &|_| Err("it is not beside the form".to_string()))
    }

    /// Reads a form, with the pictures, long texts, and lists of its `.frx` file.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The `.frm` file.
    /// * `beside` - Returns the `.frx` file.
    ///
    /// # Returns
    ///
    /// Its one form.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is in the binary format of early versions, is not a Visual
    /// Basic form, is damaged, or is too large.
    fn read_with(
        &self,
        bytes: &[u8],
        beside: &Beside<'_>,
    ) -> Result<Vec<ImportedForm>, ImportError> {
        if bytes
            .iter()
            .any(|b| *b < b' ' && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C | 0x1A))
        {
            return Err(ImportError(
                "it is in the binary format of early versions; open it in Visual Basic, save it \
                 with Save As Text chosen, then import it again"
                    .to_string(),
            ));
        }

        let text = decode(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes));
        let (form, code, notes) = parse(&text)?;
        let mut converter = Converter::new(beside, code, notes);

        converter.form(form).map(|form| vec![form])
    }
}

/// How the units a form or control sets for what is drawn inside it become pixels.
#[derive(Debug, Clone, Copy)]
struct Scale {
    /// The pixels in a unit across.
    x: f64,
    /// The pixels in a unit down.
    y: f64,
    /// The position of the left edge, in units.
    left: f64,
    /// The position of the top edge, in units.
    top: f64,
    /// The width of the border the positions start inside of, in pixels.
    border: f64,
}

impl Scale {
    /// Takes the scale of what is inside a form or control.
    ///
    /// # Arguments
    ///
    /// * `block` - The form or control.
    /// * `size` - Its width and height inside, in pixels.
    /// * `border` - The width of its border, in pixels.
    ///
    /// # Returns
    ///
    /// The scale; twips when it has none.
    fn take(block: &mut Block, size: (f64, f64), border: f64) -> Self {
        let mode = block.number("ScaleMode").unwrap_or(1.0);
        let [left, top, width, height] =
            ["ScaleLeft", "ScaleTop", "ScaleWidth", "ScaleHeight"].map(|name| block.number(name));
        let per = |size: f64, units: Option<f64>| match units {
            Some(units) if units != 0.0 && size > 0.0 => size / units,
            _ => 1.0 / TWIPS,
        };
        // Twips in a unit: points, pixels, characters, inches, millimeters, and centimeters.
        let (x, y) = match mode as i64 {
            0 => (per(size.0, width), per(size.1, height)),
            2 => (20.0 / TWIPS, 20.0 / TWIPS),
            3 => (1.0, 1.0),
            4 => (120.0 / TWIPS, 240.0 / TWIPS),
            5 => (1440.0 / TWIPS, 1440.0 / TWIPS),
            6 => (1440.0 / 25.4 / TWIPS, 1440.0 / 25.4 / TWIPS),
            7 => (1440.0 / 2.54 / TWIPS, 1440.0 / 2.54 / TWIPS),
            _ => (1.0 / TWIPS, 1.0 / TWIPS),
        };

        Self {
            x,
            y,
            left: left.unwrap_or(0.0),
            top: top.unwrap_or(0.0),
            border,
        }
    }

    /// Turns a position across into pixels.
    ///
    /// # Arguments
    ///
    /// * `x` - The position, in units.
    ///
    /// # Returns
    ///
    /// The pixels from the left edge.
    fn across(&self, x: f64) -> f64 {
        (x - self.left) * self.x + self.border
    }

    /// Turns a position down into pixels.
    ///
    /// # Arguments
    ///
    /// * `y` - The position, in units.
    ///
    /// # Returns
    ///
    /// The pixels from the top edge.
    fn down(&self, y: f64) -> f64 {
        (y - self.top) * self.y + self.border
    }
}

/// Turns the access key of a caption, the letter after a `&`, into Pushrod's `_`.
///
/// # Arguments
///
/// * `caption` - The caption.
///
/// # Returns
///
/// The caption for a widget that shows access keys, and whether it has one.
fn access_key(caption: &str) -> (String, bool) {
    let mut out = String::new();
    let mut found = false;
    let mut chars = caption.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '_' => out.push_str("__"),
            '&' if chars.peek() == Some(&'&') => {
                chars.next();
                out.push('&');
            }
            '&' if !found && chars.peek().is_some_and(|c| c.is_alphanumeric()) => {
                found = true;
                out.push('_');
            }
            '&' => {}
            c => out.push(c),
        }
    }

    (out, found)
}

/// Turns a menu's shortcut into the text a menu shows.
///
/// # Arguments
///
/// * `shortcut` - The shortcut as the file has it, such as `^O` or `+{F5}`.
///
/// # Returns
///
/// The text, such as `Ctrl+O` or `Shift+F5`.
fn shortcut(shortcut: &str) -> String {
    let key = shortcut.trim_start_matches(['^', '+', '%']);
    let held = &shortcut[..shortcut.len() - key.len()];
    let key = key.trim_matches(['{', '}']);
    let key = match key {
        "DEL" | "DELETE" => "Delete",
        "INSERT" => "Insert",
        "BKSP" | "BACKSPACE" => "Backspace",
        key => key,
    };

    [('^', "Ctrl+"), ('+', "Shift+"), ('%', "Alt+")]
        .iter()
        .filter(|(mark, _)| held.contains(*mark))
        .map(|(_, name)| *name)
        .chain([key])
        .collect()
}

/// Turns the blocks of a file into the model.
struct Converter<'a> {
    /// Returns a file beside the form.
    beside: &'a Beside<'a>,
    /// The `.frx` files read, or why each could not be.
    files: HashMap<String, Result<Vec<u8>, String>>,
    /// Decodes the pictures.
    decoder: Decoder,
    /// The pictures decoded, by file and offset: `None` for a record that holds none.
    pictures: HashMap<(String, usize), Result<Option<Picture>, String>>,
    /// The bytes of text that may still be read from `.frx` files, since many properties can name
    /// the same record.
    text_left: usize,
    /// The event procedures, by the control's name in lowercase: each event's name, with the
    /// procedure's name and code.
    procedures: HashMap<String, Vec<(String, String, String)>>,
    /// The code that belongs to no control.
    rest: String,
    /// The procedures, until the controls' names are known.
    unsorted: Vec<procedures::Procedure>,
    /// The events given to the controls so far.
    events: usize,
    /// What is not as it was.
    changes: Vec<String>,
    /// What has no place in the model.
    notes: Vec<String>,
    /// The events of controls that are no widgets.
    form_events: Vec<ImportedEvent>,
}

impl<'a> Converter<'a> {
    /// Creates a converter for one file.
    ///
    /// # Arguments
    ///
    /// * `beside` - Returns a file beside the form.
    /// * `code` - The form's code.
    /// * `notes` - The notes so far.
    ///
    /// # Returns
    ///
    /// The converter.
    fn new(beside: &'a Beside<'a>, code: &str, notes: Vec<String>) -> Self {
        // The lines every form has, which say nothing about this one.
        let code: String = code
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("Attribute VB_"))
            .collect();
        let (unsorted, rest) = procedures::split(&code);

        Self {
            beside,
            files: HashMap::new(),
            decoder: Decoder::default(),
            pictures: HashMap::new(),
            text_left: MAX_BESIDE_BYTES as usize,
            procedures: HashMap::new(),
            rest,
            unsorted,
            events: 0,
            changes: Vec::new(),
            notes,
            form_events: Vec::new(),
        }
    }

    /// Gives each event procedure to its control, and the others to the rest of the code.
    ///
    /// # Arguments
    ///
    /// * `form` - The form.
    fn sort_procedures(&mut self, form: &Block) {
        let mut names: HashMap<String, Vec<(String, String, String)>> = HashMap::new();
        let mut blocks: Vec<&Block> = form.children.iter().collect();

        names.insert("form".to_string(), Vec::new());
        names.insert("mdiform".to_string(), Vec::new());

        while let Some(block) = blocks.pop() {
            names.insert(block.name.to_lowercase(), Vec::new());
            blocks.extend(&block.children);
        }

        for procedure in std::mem::take(&mut self.unsorted) {
            let name = &procedure.name;
            // The longest control name that fits: `A_B_Click` is of `A_B` when there is one.
            let split = name
                .rmatch_indices('_')
                .filter(|(at, _)| procedure.sub && name.len() <= MAX_NAME && at + 1 < name.len())
                .map(|(at, _)| (name[..at].to_lowercase(), &name[at + 1..]))
                .find(|(control, _)| names.contains_key(control));
            let events = split
                .and_then(|(control, event)| Some((names.get_mut(&control)?, event)))
                .filter(|(events, event)| !events.iter().any(|e| e.0.eq_ignore_ascii_case(event)));

            match events {
                Some((events, event)) => {
                    events.push((event.to_string(), procedure.name.clone(), procedure.code));
                }
                None => {
                    if !self.rest.is_empty() {
                        self.rest.push('\n');
                    }

                    self.rest.push_str(&procedure.code);
                }
            }
        }

        self.procedures = names;
    }

    /// Returns the events a control handles.  The first control of an array gets their code.
    ///
    /// # Arguments
    ///
    /// * `name` - The control's name.
    /// * `index` - Its number in a control array.
    ///
    /// # Returns
    ///
    /// The events.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the controls handle more than [`MAX_EVENTS`].
    fn events(
        &mut self,
        name: &str,
        index: Option<usize>,
    ) -> Result<Vec<ImportedEvent>, ImportError> {
        let Some(procedures) = self.procedures.get_mut(&name.to_lowercase()) else {
            return Ok(Vec::new());
        };

        self.events += procedures.len();

        if self.events > MAX_EVENTS {
            return Err(ImportError(format!(
                "its controls handle more than {MAX_EVENTS} events"
            )));
        }

        Ok(procedures
            .iter_mut()
            .map(|(event, handler, code)| ImportedEvent {
                name: event.clone(),
                handler: handler.clone(),
                code: std::mem::take(code),
                index,
                always: true,
            })
            .collect())
    }

    /// Returns a `.frx` file, reading it the first time.
    ///
    /// # Arguments
    ///
    /// * `name` - The file's name.
    ///
    /// # Returns
    ///
    /// Its bytes.
    ///
    /// # Errors
    ///
    /// Why it could not be read.
    fn file(&mut self, name: &str) -> Result<&[u8], String> {
        if !self.files.contains_key(name) {
            if self.files.len() == MAX_FRX {
                return Err("the form uses too many files".to_string());
            }

            let read = if name.to_ascii_lowercase().ends_with(".frx") {
                (self.beside)(name)
            } else {
                Err("it is not a .frx file".to_string())
            };

            self.files.insert(name.to_string(), read);
        }

        match self.files.get(name) {
            Some(Ok(bytes)) => Ok(bytes),
            Some(Err(why)) => Err(why.clone()),
            None => Err("it was not read".to_string()),
        }
    }

    /// Reads a text or a list from a `.frx` file.
    ///
    /// # Arguments
    ///
    /// * `property` - The property it is for, which says how it is stored.
    /// * `file` - The file.
    /// * `at` - Where the record starts.
    /// * `long` - Whether it is marked as a long text.
    ///
    /// # Returns
    ///
    /// The text, a list's with one item on each line.
    ///
    /// # Errors
    ///
    /// Why it could not be read.
    fn text(
        &mut self,
        property: &str,
        file: &str,
        at: usize,
        long: bool,
    ) -> Result<String, String> {
        let before = self.text_left;
        // What is read counts even when it is refused: a form can name a bad record many times.
        let mut left = before;
        let bytes = self.file(file)?;
        let is = |name: &str| property.eq_ignore_ascii_case(name);
        let text = if is("List") || is("ItemData") {
            frx::list(bytes, at, &mut left).map(|items| {
                items
                    .into_iter()
                    .map(|item| decode(item).replace(['\r', '\n'], " "))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
        } else {
            frx::text(bytes, at, long)
                .filter(|text| {
                    let rest = left.checked_sub(text.len());

                    left = rest.unwrap_or(left);
                    rest.is_some()
                })
                .map(|text| decode(text).replace("\r\n", "\n"))
        };
        // Decoded, a text can be longer than it was in the file.
        let text = text.filter(|text| text.len() <= before);

        self.text_left = left.min(before - text.as_ref().map_or(0, String::len));
        text.ok_or_else(|| format!("there is no such text at {at:04X}"))
    }

    /// Reads a picture from a `.frx` file, the first time it is asked for.
    ///
    /// # Arguments
    ///
    /// * `file` - The file.
    /// * `at` - Where the record starts.
    ///
    /// # Returns
    ///
    /// The picture; `None` when the record says there is none.
    ///
    /// # Errors
    ///
    /// Why it could not be read.
    fn picture(&mut self, file: &str, at: usize) -> Result<Option<Picture>, String> {
        let key = (file.to_string(), at);

        if let Some(picture) = self.pictures.get(&key) {
            return picture.clone();
        }

        let bytes = match self.file(file) {
            Ok(bytes) => frx::picture(bytes, at)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| format!("there is no picture at {at:04X}")),
            Err(why) => Err(why),
        };
        let picture = bytes.and_then(|bytes| {
            if bytes.is_empty() {
                Ok(None)
            } else {
                self.decoder.decode(&bytes).map(Some)
            }
        });

        self.pictures.insert(key, picture.clone());
        picture
    }

    /// Takes the picture a control shows.
    ///
    /// # Arguments
    ///
    /// * `block` - The control, or the form.
    /// * `owner` - Its name, for the notes.
    ///
    /// # Returns
    ///
    /// The picture; `None` when it has none, or it could not be read, which goes into the notes.
    fn take_picture(&mut self, block: &mut Block, owner: &str) -> Option<Picture> {
        let at = block.properties.iter().position(|(name, value)| {
            name.eq_ignore_ascii_case("Picture") && matches!(value, Raw::Record { .. })
        })?;
        let (_, Raw::Record { file, at, .. }) = block.properties.remove(at) else {
            return None;
        };

        self.picture(&file, at).unwrap_or_else(|why| {
            self.notes
                .push(format!("{owner}: its Picture is in {file}: {why}"));
            None
        })
    }

    /// Turns the properties that are left into the model's.
    ///
    /// # Arguments
    ///
    /// * `block` - The form, control, or menu.
    /// * `owner` - Its name, for the notes.
    ///
    /// # Returns
    ///
    /// The properties.  A record of a `.frx` file that cannot be one goes into the notes.
    fn properties(&mut self, block: &mut Block, owner: &str) -> Vec<ImportedProperty> {
        let mut out = Vec::new();

        for (name, value) in std::mem::take(&mut block.properties) {
            let value = match value {
                Raw::Value(value) => value,
                Raw::Record { file, at, long } => {
                    let known = ["Caption", "Text", "ToolTipText", "Tag", "List", "ItemData"]
                        .iter()
                        .any(|n| n.eq_ignore_ascii_case(&name));

                    if !long && !known {
                        self.notes.push(format!(
                            "{owner}: its {name} is binary data in {file}, which no widget here shows"
                        ));
                        continue;
                    }

                    match self.text(&name, &file, at, long) {
                        Ok(text) => ImportedValue::Text(text),
                        Err(why) => {
                            self.notes
                                .push(format!("{owner}: its {name} is in {file}: {why}"));
                            continue;
                        }
                    }
                }
            };

            out.push(ImportedProperty { name, value });
        }

        out
    }

    /// Converts the form.
    ///
    /// # Arguments
    ///
    /// * `block` - The form.
    ///
    /// # Returns
    ///
    /// The form.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when its controls handle too many events.
    fn form(&mut self, mut block: Block) -> Result<ImportedForm, ImportError> {
        self.sort_procedures(&block);

        // The size inside its borders is always in twips.
        let [client_w, client_h, outer_w, outer_h] =
            ["ClientWidth", "ClientHeight", "Width", "Height"].map(|name| block.number(name));
        let width = client_w.or(outer_w).unwrap_or(0.0) / TWIPS;
        let height = client_h.or(outer_h).unwrap_or(0.0) / TWIPS;
        let scale = Scale::take(&mut block, (width, height), 0.0);
        let owner = "the form".to_string();
        let picture = self.take_picture(&mut block, &owner);
        let (menus, controls): (Vec<Block>, Vec<Block>) = std::mem::take(&mut block.children)
            .into_iter()
            .partition(|child| child.class.eq_ignore_ascii_case("Menu"));
        let mut widgets = self.widgets(controls, scale, width.round() as i64)?;

        if let Some(picture) = picture {
            widgets.insert(0, picture_widget(&block.name, &picture, 0));
        }

        let menus = menus
            .into_iter()
            .map(|menu| self.menu(menu, true))
            .collect::<Result<Vec<_>, _>>()?;
        let properties = self.properties(&mut block, &owner);
        let mut events = self.events("Form", None)?;

        events.extend(self.events("MDIForm", None)?);
        events.append(&mut self.form_events);

        Ok(ImportedForm {
            name: block.name,
            width: width.round() as i64,
            height: height.round() as i64,
            properties,
            events,
            widgets,
            menus,
            code: std::mem::take(&mut self.rest),
            changes: std::mem::take(&mut self.changes),
            notes: std::mem::take(&mut self.notes),
        })
    }

    /// Converts the controls of a form or control.
    ///
    /// # Arguments
    ///
    /// * `blocks` - The controls, front to back.
    /// * `scale` - The scale of what holds them.
    /// * `width` - The width of what holds them, in pixels.
    ///
    /// # Returns
    ///
    /// The widgets, back to front.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when they handle too many events.
    fn widgets(
        &mut self,
        blocks: Vec<Block>,
        scale: Scale,
        width: i64,
    ) -> Result<Vec<ImportedWidget>, ImportError> {
        let (light, windowed): (Vec<Block>, Vec<Block>) = blocks.into_iter().rev().partition(|b| {
            LIGHT
                .iter()
                .any(|class| class.eq_ignore_ascii_case(&b.class))
        });
        let mut widgets = Vec::new();

        for block in light.into_iter().chain(windowed) {
            widgets.extend(self.widget(block, scale)?);
        }

        self.widen(&mut widgets, width);
        Ok(widgets)
    }

    /// Gives texts that are longer than their control the free space to its right.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The widgets of one form or control.
    /// * `width` - The width of what holds them, in pixels.
    fn widen(&mut self, widgets: &mut [ImportedWidget], width: i64) {
        for at in 0..widgets.len() {
            let widget = &widgets[at];
            let Some((_, beside)) = WIDENED
                .iter()
                .find(|(class, _)| class.eq_ignore_ascii_case(&widget.class))
            else {
                continue;
            };
            let Some(text) = widget.properties.iter().find_map(|p| match &p.value {
                ImportedValue::Text(text) if p.name.eq_ignore_ascii_case("Caption") => Some(text),
                _ => None,
            }) else {
                continue;
            };
            let needed = text_width(text) + beside;
            let (old, right) = (widget.width, widget.x + widget.width);

            // A check box with room for only its box has a caption nobody was to see.
            if old <= 0 || needed <= old || old < *beside {
                continue;
            }

            let limit = widgets
                .iter()
                .filter(|w| {
                    w.x > widget.x && w.y < widget.y + widget.height && w.y + w.height > widget.y
                })
                .map(|w| w.x)
                .fold(width, i64::min)
                .max(right);
            let new = needed.min(limit - widget.x);
            let name = widget.name.clone();

            if new > old {
                self.changes.push(format!(
                    "{name}: its width of {old} is now {new}, which its text needs"
                ));
                widgets[at].width = new;
            }

            if new < needed {
                self.changes.push(format!(
                    "{name}: its text may be cut off, since it is one line here and there is no \
                     room beside it"
                ));
            }
        }
    }

    /// Converts a control and what is inside it.
    ///
    /// # Arguments
    ///
    /// * `block` - The control.
    /// * `scale` - The scale of what holds it.
    ///
    /// # Returns
    ///
    /// The widget; `None` for a timer, which is nothing to see.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it handles too many events.
    fn widget(
        &mut self,
        mut block: Block,
        scale: Scale,
    ) -> Result<Option<ImportedWidget>, ImportError> {
        let index = block
            .number("Index")
            .filter(|n| (0.0..=32_767.0).contains(n))
            .map(|n| n as usize);
        let name = numbered(&block.name, index);
        let events = self.events(&block.name, index)?;
        let is = |class: &str| block.class.eq_ignore_ascii_case(class);

        if is("Timer") {
            for position in ["Left", "Top"] {
                block.take(position);
            }

            let properties: Vec<String> = self
                .properties(&mut block, &name)
                .into_iter()
                .map(|p| format!("{} = {}", p.name, p.value))
                .collect();

            self.notes.push(format!(
                "{name}: a Timer is nothing to see, so it is not on the form ({})",
                properties.join(", ")
            ));
            self.form_events.extend(events);
            return Ok(None);
        }

        let (is_line, is_shape, is_picture_box) = (is("Line"), is("Shape"), is("PictureBox"));
        let mut bounds = if is_line {
            line(&mut block, scale)
        } else {
            let [left, top] = ["Left", "Top"].map(|n| block.number(n).unwrap_or(0.0));
            // A control that cannot be seen when the program runs has only its icon's size.
            let [width, height] =
                [("Width", "_ExtentX"), ("Height", "_ExtentY")].map(|(name, icon)| {
                    match (block.number(name), block.number(icon)) {
                        (Some(size), _) => size,
                        (None, Some(size)) => size * EXTENT,
                        (None, None) => 0.0,
                    }
                });

            [
                left / TWIPS + scale.border,
                top / TWIPS + scale.border,
                width / TWIPS,
                height / TWIPS,
            ]
        };

        // The middle of the text stays where it was.
        let least = LINES
            .iter()
            .find(|(class, _)| block.class.eq_ignore_ascii_case(class));

        if let Some((_, least)) = least
            && bounds[3] > 0.0
            && bounds[3] < *least
        {
            self.changes.push(format!(
                "{name}: its height of {} is now {least}, which its text needs",
                bounds[3].round()
            ));
            bounds[1] -= ((least - bounds[3]) / 2.0).floor();
            bounds[3] = *least;
        }

        if is_shape {
            shape(&mut block);
        }

        self.fit_properties(&mut block, &name);

        // What is inside a picture box starts inside its border.
        let border = if is_picture_box && !block.is("BorderStyle", &ImportedValue::Number(0.0)) {
            1.0
        } else {
            0.0
        };
        let inside = (bounds[2] - 2.0 * border, bounds[3] - 2.0 * border);
        let inner = Scale::take(&mut block, inside, border);
        let children = std::mem::take(&mut block.children);
        let mut children = self.widgets(children, inner, bounds[2].round() as i64)?;
        let shows = ["Image", "CommandButton", "PictureBox"]
            .iter()
            .any(|class| block.class.eq_ignore_ascii_case(class));
        let picture = if shows {
            self.take_picture(&mut block, &name)
        } else {
            None
        };

        if let Some(picture) = picture {
            if is_picture_box {
                children.insert(0, picture_widget(&name, &picture, border as i64));
            } else {
                if block.class.eq_ignore_ascii_case("CommandButton") {
                    block.class = "CommandButton (picture)".to_string();
                } else if bounds[2] <= 0.0 || bounds[3] <= 0.0 {
                    bounds[2] = f64::from(picture.width);
                    bounds[3] = f64::from(picture.height);
                }

                block.set("Picture", ImportedValue::Picture(picture.png));
            }
        }

        let [x, y, width, height] = bounds.map(|n| n.round().clamp(-FARTHEST, FARTHEST) as i64);

        Ok(Some(ImportedWidget {
            properties: self.properties(&mut block, &name),
            class: block.class,
            name,
            x,
            y,
            width,
            height,
            events,
            children,
        }))
    }

    /// Changes a control's properties to what Pushrod's widgets take.
    ///
    /// # Arguments
    ///
    /// * `block` - The control.
    /// * `name` - Its name, for the notes.
    fn fit_properties(&mut self, block: &mut Block, name: &str) {
        let is = |class: &str| block.class.eq_ignore_ascii_case(class);
        let caption = block.properties.iter().position(|(n, value)| {
            n.eq_ignore_ascii_case("Caption")
                && matches!(
                    value,
                    Raw::Value(ImportedValue::Text(_)) | Raw::Record { .. }
                )
        });

        if is("ListBox") {
            // Any other value would not be a selection mode.
            let mode = block.take("MultiSelect");
            let mode = match mode {
                Some(ImportedValue::Number(0.0)) => Some("single"),
                Some(ImportedValue::Number(1.0)) => Some("multiple"),
                Some(ImportedValue::Number(2.0)) => Some("range"),
                Some(other) => {
                    self.notes.push(format!(
                        "{name}: MultiSelect = {other} is no kind of selection"
                    ));
                    None
                }
                None => None,
            };

            if let Some(mode) = mode {
                block.set("MultiSelect", ImportedValue::Text(mode.to_string()));
            }
        } else if is("HScrollBar") || is("VScrollBar") {
            let vertical = is("VScrollBar");

            if !block
                .properties
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case("Max"))
            {
                block.set("Max", ImportedValue::Number(SCROLL_MAX));
            }

            if vertical {
                block.set("Vertical", ImportedValue::Bool(true));
            }
        } else if is("Label") && block.is("BackStyle", &ImportedValue::Number(0.0)) {
            // A clear label does not show its background.
            if let Some(color) = block.take("BackColor") {
                self.notes.push(format!(
                    "{name}: BackColor = {color}, which its clear background hides"
                ));
            }
        }

        let (is_label, is_frame) = (
            block.class.eq_ignore_ascii_case("Label"),
            block.class.eq_ignore_ascii_case("Frame"),
        );
        let has_key = is_label
            || is_frame
            || ["CommandButton", "CheckBox", "OptionButton"]
                .iter()
                .any(|class| block.class.eq_ignore_ascii_case(class));
        let Some(at) = caption.filter(|_| has_key) else {
            return;
        };
        // The properties before the caption may have moved.
        let at = block
            .properties
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case("Caption"))
            .unwrap_or(at);
        let text = match &block.properties[at].1 {
            Raw::Value(ImportedValue::Text(text)) => text.clone(),
            Raw::Record { file, at, long } => {
                let (file, at, long) = (file.clone(), *at, *long);

                match self.text("Caption", &file, at, long) {
                    Ok(text) => text,
                    // `properties` says why.
                    Err(_) => return,
                }
            }
            Raw::Value(_) => return,
        };
        let literal = is_label && block.is("UseMnemonic", &ImportedValue::Bool(false));
        let (marked, key) = access_key(&text);
        let caption = if literal {
            text
        } else if is_frame || (is_label && !key) {
            if key {
                self.notes.push(format!(
                    "{name}: the access key of {text:?}, since a group box has none"
                ));
            }

            pushrod::paint::parse_mnemonic(&marked).0
        } else {
            marked
        };

        block.properties[at].1 = Raw::Value(ImportedValue::Text(caption));

        if is_label && key && !literal {
            block.set("UseMnemonic", ImportedValue::Bool(true));
        }
    }

    /// Converts a menu and its items.
    ///
    /// # Arguments
    ///
    /// * `block` - The menu.
    /// * `top` - Whether it is one of the form's menus, not an item.
    ///
    /// # Returns
    ///
    /// The menu.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the menus handle too many events.
    fn menu(&mut self, mut block: Block, top: bool) -> Result<ImportedMenu, ImportError> {
        let index = block
            .number("Index")
            .filter(|n| (0.0..=32_767.0).contains(n))
            .map(|n| n as usize);
        let name = numbered(&block.name, index);
        let events = self.events(&block.name, index)?;
        let items = std::mem::take(&mut block.children)
            .into_iter()
            .map(|item| self.menu(item, false))
            .collect::<Result<Vec<_>, _>>()?;
        let caption = match block.take("Caption") {
            Some(ImportedValue::Text(text)) => text,
            _ => String::new(),
        };
        let is_on = |value: Option<ImportedValue>| match value {
            Some(ImportedValue::Bool(on)) => Some(on),
            Some(ImportedValue::Number(n)) => Some(n != 0.0),
            _ => None,
        };
        // A menu opened by a right-click is a hidden one of the menu bar.
        let hidden = block.is("Visible", &ImportedValue::Bool(false));
        let context = top && hidden && !items.is_empty();

        if context {
            block.take("Visible");
        }

        Ok(ImportedMenu {
            separator: caption == "-" && items.is_empty(),
            label: access_key(&caption).0,
            shortcut: match block.take("Shortcut") {
                Some(ImportedValue::Text(text)) => shortcut(&text),
                _ => String::new(),
            },
            disabled: is_on(block.take("Enabled")) == Some(false),
            checked: is_on(block.take("Checked")) == Some(true),
            properties: self.properties(&mut block, &name),
            context,
            name,
            events,
            items,
        })
    }
}

/// Estimates the width of a text in Pushrod's default font.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The width in pixels, a little more than it takes.
fn text_width(text: &str) -> i64 {
    let tenths: i64 = text
        .chars()
        .map(|c| match c {
            ' ' | 'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => 40,
            'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' | '"' => 55,
            'm' | 'M' | 'W' | '@' | '%' => 130,
            'w' => 110,
            c if c.is_ascii_uppercase() => 95,
            c if c.is_ascii() => 80,
            _ => 100,
        })
        .sum();

    (tenths + 9) / 10
}

/// Names a control, with its number in a control array.
///
/// # Arguments
///
/// * `name` - The control's name.
/// * `index` - The number.
///
/// # Returns
///
/// The name, such as `Digit(0)`.
fn numbered(name: &str, index: Option<usize>) -> String {
    index.map_or_else(|| name.to_string(), |index| format!("{name}({index})"))
}

/// Makes the widget that shows the picture of a form or picture box, at its own size.
///
/// # Arguments
///
/// * `owner` - The form's or picture box's name.
/// * `picture` - The picture.
/// * `at` - The distance from the upper left-hand corner, in pixels.
///
/// # Returns
///
/// The widget.
fn picture_widget(owner: &str, picture: &Picture, at: i64) -> ImportedWidget {
    ImportedWidget {
        class: "Picture".to_string(),
        name: format!("{owner}_Picture"),
        x: at,
        y: at,
        width: i64::from(picture.width),
        height: i64::from(picture.height),
        properties: vec![ImportedProperty {
            name: "Picture".to_string(),
            value: ImportedValue::Picture(Arc::clone(&picture.png)),
        }],
        ..ImportedWidget::default()
    }
}

/// Takes the ends of a line control.  One that is neither level nor upright has no match: its type
/// says so.
///
/// # Arguments
///
/// * `block` - The line.
/// * `scale` - The scale of what holds it.
///
/// # Returns
///
/// Its left and top edges, width, and height, in pixels.
fn line(block: &mut Block, scale: Scale) -> [f64; 4] {
    let [x1, x2, y1, y2] = ["X1", "X2", "Y1", "Y2"].map(|name| block.number(name).unwrap_or(0.0));
    let (x1, x2) = (scale.across(x1).round(), scale.across(x2).round());
    let (y1, y2) = (scale.down(y1).round(), scale.down(y2).round());
    let (width, height) = ((x2 - x1).abs(), (y2 - y1).abs());

    if width > 0.0 && height > 0.0 {
        block.class = "Line (diagonal)".to_string();
    } else if height > 0.0 {
        block.set("Vertical", ImportedValue::Bool(true));
    }

    [x1.min(x2), y1.min(y2), width.max(1.0), height.max(1.0)]
}

/// Settles the type of a shape control: only a rectangle or a square has a match.
///
/// # Arguments
///
/// * `block` - The shape.
fn shape(block: &mut Block) {
    let kind = match block.number("Shape").unwrap_or(0.0) as i64 {
        0 | 1 => return,
        2 => "oval",
        3 => "circle",
        4 => "rounded rectangle",
        5 => "rounded square",
        _ => "unknown",
    };

    block.class = format!("Shape ({kind})");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_and_shortcuts_become_pushrods() {
        assert_eq!(access_key("E&xit"), ("E_xit".to_string(), true));
        assert_eq!(access_key("A && B_c"), ("A & B__c".to_string(), false));
        assert_eq!(access_key("&& &x&y&"), ("& _xy".to_string(), true));
        assert_eq!(shortcut("^O"), "Ctrl+O");
        assert_eq!(shortcut("+^{F5}"), "Ctrl+Shift+F5");
        assert_eq!(shortcut("{DEL}"), "Delete");
        assert_eq!(shortcut(""), "");
    }

    /// A form can name one record on every line, so a refused one must not be free to read again.
    #[test]
    fn refused_texts_use_up_the_limit() {
        // A list of two items, then a text that is longer once decoded.
        let file = b"\x02\0\x03\0\x03\0one\x04\0four\x03\xF6\xF6\xF6".to_vec();
        let text_at = file.len() - 4;
        let beside = |_: &str| Ok(file[..].to_vec());
        let mut converter = Converter::new(&beside, "", Vec::new());

        converter.text_left = 14;
        assert_eq!(
            converter.text("Text", "a.frx", text_at, false),
            Ok("ööö".to_string())
        );
        assert_eq!(converter.text_left, 8);
        assert!(converter.text("List", "a.frx", 0, false).is_err());
        assert_eq!(converter.text_left, 4);
        assert!(converter.text("Text", "a.frx", text_at, false).is_err());
        assert_eq!(converter.text_left, 1);
        assert!(converter.text("List", "a.frx", 0, false).is_err());
        assert_eq!(converter.text_left, 1);
    }

    #[test]
    fn text_widths_are_whole_pixels() {
        assert_eq!(text_width(""), 0);
        assert_eq!(text_width("il"), 8);
        assert_eq!(text_width("Wait"), 31);
    }
}
