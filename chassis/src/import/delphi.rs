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

//! # Delphi and Lazarus forms
//!
//! Reads the forms of Delphi (`.dfm`) and Lazarus (`.lfm`), saved as text or as the binary
//! stream a program is built with.
//!
//! ```text
//! object Form1: TForm1
//!   ClientHeight = 200
//!   ClientWidth = 300
//!   object SaveButton: TButton
//!     Left = 8
//!     Top = 8
//!     Anchors = [akTop, akRight]
//!     Caption = '&Save'
//!     OnClick = SaveClick
//!   end
//! end
//! ```
//!
//! ```mermaid
//! flowchart LR
//!     dfm[".dfm or .lfm"] -->|"stream, text"| components[Components]
//!     pas[".pas beside it"] -->|pascal| methods[Methods]
//!     components --> converter[Converter]
//!     methods --> converter
//!     converter -->|align| model[ImportedForm]
//! ```
//!
//! * **`Align` and `Anchors`** become layouts and anchors (`align`).
//! * **A handler**, `OnClick = SaveClick`, is a method of the form that any event can name.  It
//!   becomes the function `save_click`, with its Pascal in a comment when the `.pas` file is
//!   beside the form, and each event's handler calls it.
//! * **An action** gives the controls and menu items that name it what they do not say
//!   themselves, and its name.
//! * **A page control** becomes a tab view with only its tabs, and a panel for each page.
//! * **A menu, dialog, timer, or data source** is nothing to see.  Menus become menu resources;
//!   the others go into the notes, and their handlers into the form's events.
//! * **A line of text** gets the height it needs, and the free space beside it, as Pushrod's text
//!   is larger.

use std::collections::HashMap;
use std::sync::Arc;

use pushrod::layout::Anchors;

use super::captions::{access_key, decode, fit_height, widen};
use super::matching::{EventMatch, PropertyMatch, Table, identifier, row, rows};
use super::model::{
    ImportedEvent, ImportedForm, ImportedMenu, ImportedProperty, ImportedValue, ImportedWidget,
};
use super::pictures::{Decoder, Picture};
use super::{Beside, ImportError, MAX_WIDGETS, Reader};

mod align;
mod controls;
mod pascal;
mod stream;
mod text;

use align::{Align, Item};
use stream::{Component, Value, find};

/// The dots per inch forms are drawn for in Pushrod.
const DOTS: f64 = 96.0;

/// The most events the components may handle together.
const MAX_EVENTS: usize = 20_000;

/// The farthest position and largest size read, in pixels: far more than a form keeps, and small
/// enough to add up.
const FARTHEST: f64 = 1e6;

/// The height of a line of text in Pushrod, in pixels.
const LINE: f64 = 20.0;

/// The height of a field with a line of text, in pixels.
const FIELD: f64 = 24.0;

/// The height of the tabs of a tab view, in pixels.
const TABS: i64 = 24;

/// The width of the border around the pages of a page control, in pixels.
const PAGE_BORDER: i64 = 4;

/// The widget types with a line of text and no more room than it needs, with the least height of
/// each.
const LINES: [(&str, f64); 5] = [
    ("pushrod.text", LINE),
    ("pushrod.check_box", LINE),
    ("pushrod.radio_button", LINE),
    ("pushrod.text_field", FIELD),
    ("pushrod.spin_box", FIELD),
];

/// The widget types whose text is widened into the free space beside them, with the pixels each
/// needs beside its text.
const WIDENED: [(&str, i64); 3] = [
    ("pushrod.text", 4),
    ("pushrod.check_box", 26),
    ("pushrod.radio_button", 26),
];

/// The controls that are drawn on what they are in, behind every control with a window.
const LIGHT: [&str; 8] = [
    "TLabel",
    "TDBText",
    "TImage",
    "TDBImage",
    "TBevel",
    "TShape",
    "TSpeedButton",
    "TPaintBox",
];

/// The types of components that are nothing to see even when they have a width and a height.
const UNSEEN: [&str; 4] = [
    "TImageList",
    "TVirtualImageList",
    "TImageCollection",
    "TActionList",
];

/// Properties that say nothing about how a form looks or works here: what the form designer
/// notes for itself, and what follows from another property.
const IGNORED: [&str; 32] = [
    "ActivePage",
    "BevelEdges",
    "DesignSize",
    "DesignTimePPI",
    "DoubleBuffered",
    "ExplicitHeight",
    "ExplicitLeft",
    "ExplicitTop",
    "ExplicitWidth",
    "FocusControl",
    "HelpContext",
    "ItemHeight",
    "LCLVersion",
    "NumGlyphs",
    "OldCreateOrder",
    "PageIndex",
    "ParentBackground",
    "ParentBiDiMode",
    "ParentColor",
    "ParentCtl3D",
    "ParentCustomHint",
    "ParentDoubleBuffered",
    "ParentFont",
    "ParentShowHint",
    "PixelsPerInch",
    "Scaled",
    "ShowHint",
    "TabIndex",
    "TabOrder",
    "TextHeight",
    "TextWidth",
    "UseDockManager",
];

/// The properties of a button.
const BUTTON: &[PropertyMatch] = rows!["Caption" => "text" Text];

/// The properties of a button with a picture.
const PICTURE_BUTTON: &[PropertyMatch] =
    rows!["Caption" => "text" Text, "Glyph.Data" => "image" Image];

/// The properties of a label.
const LABEL: &[PropertyMatch] = rows![
    "Caption" => "text" Text,
    "Mnemonic" => "mnemonic" Bool,
    "Color" => "color" Color,
    "Font.Color" => "font_color" Color,
];

/// The properties of a field with text.
const EDIT: &[PropertyMatch] = rows![
    "Text" => "text" Text,
    "Lines.Strings" => "text" Text,
    "Color" => "color" Color,
];

/// The properties of a field with a number.
const SPIN: &[PropertyMatch] = rows![
    "MinValue" => "min" Number,
    "MaxValue" => "max" Number,
    "Increment" => "step" Number,
    "Value" => "value" Number,
    "DecimalPlaces" => "decimals" Whole,
];

/// The properties of a check box or radio button.
const CHECK: &[PropertyMatch] = rows![
    "Caption" => "text" Text,
    "Checked" => "checked" Bool,
    "Color" => "color" Color,
];

/// The properties of a group box.
const GROUP: &[PropertyMatch] = rows!["Caption" => "title" Text, "Color" => "color" Color];

/// The properties of a list.
const LIST: &[PropertyMatch] = rows![
    "Items.Strings" => "items" Text,
    "MultiSelect" => "selection_mode" Text,
    "Color" => "color" Color,
];

/// The properties of a table.
const GRID: &[PropertyMatch] = rows!["Columns" => "columns" Text, "Color" => "color" Color];

/// The properties of a slider.
const SLIDER: &[PropertyMatch] = rows![
    "Min" => "min" Number,
    "Max" => "max" Number,
    "SmallChange" => "step" Number,
    "LineSize" => "step" Number,
    "Position" => "value" Number,
    "Vertical" => "vertical" Bool,
];

/// The properties of a panel with a border.
const FRAME: &[PropertyMatch] = rows![
    "BorderWidth" => "border_width" Whole,
    "Pen.Width" => "border_width" Whole,
    "Pen.Color" => "border_color" Color,
    "Brush.Color" => "color" Color,
    "Color" => "color" Color,
];

/// The properties of a panel, or of anything with only a color.
const PLAIN: &[PropertyMatch] = rows!["Color" => "color" Color];

/// The events of a button.
const CLICK: &[EventMatch] = rows!["OnClick" => "Clicked"];

/// The events of a check box or radio button.
const TOGGLE: &[EventMatch] = rows!["OnClick" => "Toggled", "OnChange" => "Toggled"];

/// The events of a field with text.
const EDITED: &[EventMatch] = rows![
    "OnChange" => "TextChanged",
    "OnSelect" => "TextChanged",
    "OnEditingDone" => "EditingFinished",
];

/// The events of a list.
const CHOSEN: &[EventMatch] = rows![
    "OnClick" => "SelectionChanged",
    "OnSelectItem" => "SelectionChanged",
    "OnSelectionChange" => "SelectionChanged",
    "OnSelectCell" => "SelectionChanged",
    "OnDblClick" => "Activated",
];

/// The events of a tree, where `OnChange` is its selection's.
const NODE: &[EventMatch] = rows![
    "OnChange" => "SelectionChanged",
    "OnClick" => "SelectionChanged",
    "OnDblClick" => "Activated",
];

/// The events of a slider or a field with a number.
const MOVED: &[EventMatch] = rows!["OnChange" => "ValueChanged", "OnScroll" => "ValueChanged"];

/// The events of the tabs.
const TURNED: &[EventMatch] = rows!["OnChange" => "SelectionChanged"];

/// No events.
const NONE: &[EventMatch] = &[];

/// What the names of Delphi and Lazarus become in Pushrod.  The types with something in
/// parentheses, `Row`, `Space`, `Pages`, and the `Mnemonic` and `Vertical` properties are the
/// reader's own.
pub static TABLE: Table = Table {
    widgets: &[
        row("TButton", "pushrod.button", BUTTON, CLICK),
        row("TBitBtn", "pushrod.button", BUTTON, CLICK),
        row("TSpeedButton", "pushrod.button", BUTTON, CLICK),
        row("TToolButton", "pushrod.button", BUTTON, CLICK),
        row("TToggleBox", "pushrod.button", BUTTON, CLICK),
        row(
            "TBitBtn (picture)",
            "pushrod.image_button",
            PICTURE_BUTTON,
            CLICK,
        ),
        row(
            "TSpeedButton (picture)",
            "pushrod.image_button",
            PICTURE_BUTTON,
            CLICK,
        ),
        row(
            "TToolButton (separator)",
            "pushrod.separator",
            rows!["Vertical" => "vertical" Bool],
            NONE,
        ),
        row("TLabel", "pushrod.text", LABEL, NONE),
        row("TStaticText", "pushrod.text", LABEL, NONE),
        row("TDBText", "pushrod.text", LABEL, NONE),
        row("TEdit", "pushrod.text_field", EDIT, EDITED),
        row("TLabeledEdit", "pushrod.text_field", EDIT, EDITED),
        row("TMaskEdit", "pushrod.text_field", EDIT, EDITED),
        row("TButtonedEdit", "pushrod.text_field", EDIT, EDITED),
        row("TMemo", "pushrod.text_field", EDIT, EDITED),
        row("TRichEdit", "pushrod.text_field", EDIT, EDITED),
        row("TComboBox", "pushrod.text_field", EDIT, EDITED),
        row("TComboBoxEx", "pushrod.text_field", EDIT, EDITED),
        row("TDateTimePicker", "pushrod.text_field", EDIT, EDITED),
        row("TDateEdit", "pushrod.text_field", EDIT, EDITED),
        row("TFileNameEdit", "pushrod.text_field", EDIT, EDITED),
        row("TDirectoryEdit", "pushrod.text_field", EDIT, EDITED),
        row("TDBEdit", "pushrod.text_field", EDIT, EDITED),
        row("TDBMemo", "pushrod.text_field", EDIT, EDITED),
        row("TDBComboBox", "pushrod.text_field", EDIT, EDITED),
        row("TDBLookupComboBox", "pushrod.text_field", EDIT, EDITED),
        row("TSpinEdit", "pushrod.spin_box", SPIN, MOVED),
        row("TFloatSpinEdit", "pushrod.spin_box", SPIN, MOVED),
        row("TEdit (up-down)", "pushrod.spin_box", SPIN, MOVED),
        row("TCheckBox", "pushrod.check_box", CHECK, TOGGLE),
        row("TDBCheckBox", "pushrod.check_box", CHECK, TOGGLE),
        row("TRadioButton", "pushrod.radio_button", CHECK, TOGGLE),
        row("TGroupBox", "pushrod.group_box", GROUP, NONE),
        row("TRadioGroup", "pushrod.group_box", GROUP, NONE),
        row("TDBRadioGroup", "pushrod.group_box", GROUP, NONE),
        row("TCheckGroup", "pushrod.group_box", GROUP, NONE),
        row("TListBox", "pushrod.list_view", LIST, CHOSEN),
        row("TCheckListBox", "pushrod.list_view", LIST, CHOSEN),
        row("TDBListBox", "pushrod.list_view", LIST, CHOSEN),
        row("TListView", "pushrod.list_view", LIST, CHOSEN),
        row("TTreeView", "pushrod.list_view", LIST, NODE),
        row("TListView (columns)", "pushrod.table_view", GRID, CHOSEN),
        row("TStringGrid", "pushrod.table_view", GRID, CHOSEN),
        row("TDrawGrid", "pushrod.table_view", GRID, CHOSEN),
        row("TDBGrid", "pushrod.table_view", GRID, CHOSEN),
        row("TScrollBar", "pushrod.slider", SLIDER, MOVED),
        row("TTrackBar", "pushrod.slider", SLIDER, MOVED),
        row(
            "TProgressBar",
            "pushrod.progress_bar",
            rows!["Max" => "max" Number, "Position" => "value" Number],
            NONE,
        ),
        row("TPanel", "pushrod.panel", PLAIN, NONE),
        row("TPanel (border)", "pushrod.frame", FRAME, NONE),
        row("TPanel (caption)", "pushrod.boxed_label", BUTTON, NONE),
        row("TScrollBox", "pushrod.frame", PLAIN, NONE),
        row("TFlowPanel", "pushrod.frame", PLAIN, NONE),
        row("TGridPanel", "pushrod.frame", PLAIN, NONE),
        row("TToolBar", "pushrod.panel", PLAIN, NONE),
        row("TCoolBar", "pushrod.panel", PLAIN, NONE),
        row("TControlBar", "pushrod.panel", PLAIN, NONE),
        row("TSplitter", "pushrod.panel", PLAIN, NONE),
        row("TStatusBar", "pushrod.boxed_label", BUTTON, NONE),
        row("TBevel", "pushrod.frame", NOTHING, NONE),
        row(
            "TBevel (line)",
            "pushrod.separator",
            rows!["Vertical" => "vertical" Bool],
            NONE,
        ),
        row("TShape", "pushrod.frame", FRAME, NONE),
        row(
            "TImage",
            "pushrod.image",
            rows!["Picture.Data" => "path" Image],
            NONE,
        ),
        row("Pages", "pushrod.panel", NOTHING, NONE),
        row("TPageControl", "pushrod.tab_view", TITLES, TURNED),
        row("TTabControl", "pushrod.tab_view", TITLES, TURNED),
        row("TTabSheet", "pushrod.panel", PLAIN, NONE),
        row("Row", "pushrod.panel", NOTHING, NONE),
        row("Space", "pushrod.panel", NOTHING, NONE),
    ],
    form: PLAIN,
    properties: rows![
        "Enabled" => "enabled" Bool,
        "Visible" => "hidden" Not,
        "Hint" => "tooltip" Text,
        "Action" => "action" Text,
    ],
    events: rows![
        "OnEnter" => "FocusGained",
        "OnExit" => "FocusLost",
        "OnKeyDown" => "KeyPressed",
        "OnKeyPress" => "KeyPressed",
    ],
};

/// The properties of tabs.
const TITLES: &[PropertyMatch] = rows!["Tabs.Strings" => "pages" Text];

/// No properties.
const NOTHING: &[PropertyMatch] = &[];

/// The reader of Delphi and Lazarus forms.
#[derive(Debug, Clone, Copy, Default)]
pub struct Delphi;

impl Reader for Delphi {
    /// Returns the format's name.
    ///
    /// # Returns
    ///
    /// `Delphi or Lazarus form`.
    fn name(&self) -> &'static str {
        "Delphi or Lazarus form"
    }

    /// Returns how the names of the forms end.
    ///
    /// # Returns
    ///
    /// `.dfm` and `.lfm`.
    fn extensions(&self) -> &'static [&'static str] {
        &[".dfm", ".lfm"]
    }

    /// Returns what the names of Delphi and Lazarus become in Pushrod.
    ///
    /// # Returns
    ///
    /// [`TABLE`].
    fn table(&self) -> &'static Table {
        &TABLE
    }

    /// Reads a form as if no `.pas` file were beside it.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The `.dfm` or `.lfm` file.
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

    /// Reads a form, with the code of its handlers from its `.pas` file.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The `.dfm` or `.lfm` file.
    /// * `beside` - Returns the file with the form's name and the ending `.pas` or `.pp`.
    ///
    /// # Returns
    ///
    /// Its one form.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is no Delphi or Lazarus form, is damaged, or is too large.
    fn read_with(
        &self,
        bytes: &[u8],
        beside: &Beside<'_>,
    ) -> Result<Vec<ImportedForm>, ImportError> {
        let mut form = stream::parse(bytes)?;
        let unit = beside(".pas").or_else(|why| beside(".pp").map_err(|_| why));
        let mut notes = Vec::new();
        let source = match unit {
            Ok(unit) => decode(unit.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&unit)),
            Err(why) => {
                notes.push(format!("the code of its events is in its .pas file: {why}"));
                String::new()
            }
        };
        let methods = pascal::methods(&source, &form.class);
        let mut converter = Converter {
            methods,
            actions: HashMap::new(),
            decoder: Decoder::default(),
            events: 0,
            choices: 0,
            lazarus: form.get("LCLVersion").is_some(),
            changes: Vec::new(),
            notes,
            form_events: Vec::new(),
            menus: Vec::new(),
        };

        converter.scale(&mut form);
        converter.form(form).map(|form| vec![form])
    }
}

/// Turns the components of a file into the model.
struct Converter<'a> {
    /// The methods of the form's class, by name in lowercase.
    methods: HashMap<String, &'a str>,
    /// The actions, by name in lowercase.
    actions: HashMap<String, Component>,
    /// Decodes the pictures.
    decoder: Decoder,
    /// The events given to the components so far.
    events: usize,
    /// The buttons made for the choices of groups so far.
    choices: usize,
    /// Whether the form is of Lazarus.
    lazarus: bool,
    /// What is not as it was.
    changes: Vec<String>,
    /// What has no place in the model.
    notes: Vec<String>,
    /// The events of components that are no widgets.
    form_events: Vec<ImportedEvent>,
    /// The menus of the components converted so far.
    menus: Vec<ImportedMenu>,
}

/// Returns the Pushrod type a component becomes.
///
/// # Arguments
///
/// * `class` - The component's type.
///
/// # Returns
///
/// The type; `None` when it has no match.
fn type_of(class: &str) -> Option<&'static str> {
    TABLE
        .widgets
        .iter()
        .find(|m| m.from.eq_ignore_ascii_case(class))
        .map(|m| m.to)
}

/// Returns the color Delphi means by a name or a number.
///
/// # Arguments
///
/// * `value` - The property's value.
///
/// # Returns
///
/// The color; `None` for one that is the user's to choose in the system, or none at all.
fn color(value: &Value) -> Option<ImportedValue> {
    let bgr = match value {
        Value::Int(n) => u32::try_from(*n).ok().filter(|n| *n <= 0xFF_FFFF)?,
        Value::Name(name) => match name.to_ascii_lowercase().as_str() {
            "clblack" => 0,
            "clmaroon" => 0x80,
            "clgreen" => 0x8000,
            "clolive" => 0x8080,
            "clnavy" => 0x80_0000,
            "clpurple" => 0x80_0080,
            "clteal" => 0x80_8000,
            "clgray" | "cldkgray" => 0x80_8080,
            "clsilver" | "clltgray" => 0xC0_C0C0,
            "clred" => 0xFF,
            "cllime" => 0xFF00,
            "clyellow" => 0xFFFF,
            "clblue" => 0xFF_0000,
            "clfuchsia" => 0xFF_00FF,
            "claqua" => 0xFF_FF00,
            "clwhite" => 0xFF_FFFF,
            "clmoneygreen" => 0xC0_DCC0,
            "clskyblue" => 0xF0_CAA6,
            "clcream" => 0xF0_FBFF,
            "clmedgray" => 0xA4_A0A0,
            _ => return None,
        },
        _ => return None,
    };
    let [red, green, blue, _] = bgr.to_le_bytes();

    Some(ImportedValue::Color(red, green, blue))
}

/// Returns whether a color is the one a control has anyway, so the theme's does as well.
///
/// # Arguments
///
/// * `value` - The property's value.
///
/// # Returns
///
/// `true` for the colors of a window and its text.
fn is_usual_color(value: &Value) -> bool {
    matches!(value, Value::Name(name) if [
        "clBtnFace", "clBtnText", "clWindow", "clWindowText", "clDefault", "clNone",
    ]
    .iter()
    .any(|usual| usual.eq_ignore_ascii_case(name)))
}

/// Writes a list as text.
///
/// # Arguments
///
/// * `values` - The list.
///
/// # Returns
///
/// One line for each value.
fn lines(values: &[Value]) -> String {
    values
        .iter()
        .map(|value| match value {
            Value::Text(text) => text.replace(['\r', '\n'], " "),
            Value::Name(name) => name.clone(),
            Value::Int(n) => n.to_string(),
            Value::Float(n) => n.to_string(),
            Value::Bool(on) => on.to_string(),
            _ => "…".to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Turns a menu's shortcut into the text a menu shows.
///
/// # Arguments
///
/// * `shortcut` - The key's number, with bits for the keys held with it.
///
/// # Returns
///
/// The text, such as `Ctrl+O`; `None` for a key with no name here.
fn shortcut(shortcut: i64) -> Option<String> {
    let key = shortcut & 0x1FFF;
    let name = match key {
        0x08 => "Backspace".to_string(),
        0x09 => "Tab".to_string(),
        0x0D => "Return".to_string(),
        0x1B => "Escape".to_string(),
        0x20 => "Space".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        0x23 => "End".to_string(),
        0x24 => "Home".to_string(),
        0x25 => "Left".to_string(),
        0x26 => "Up".to_string(),
        0x27 => "Right".to_string(),
        0x28 => "Down".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x30..=0x39 | 0x41..=0x5A => char::from(key as u8).to_string(),
        0x70..=0x7B => format!("F{}", key - 0x6F),
        _ => return None,
    };

    Some(
        [(0x4000, "Ctrl+"), (0x2000, "Shift+"), (0x8000, "Alt+")]
            .iter()
            .filter(|(bit, _)| shortcut & bit != 0)
            .map(|(_, name)| *name)
            .chain([name.as_str()])
            .collect(),
    )
}

impl Converter<'_> {
    /// Notes something that is not as it was.
    ///
    /// # Arguments
    ///
    /// * `owner` - The component's name.
    /// * `what` - What it is.
    fn changed(&mut self, owner: &str, what: &str) {
        self.changes.push(format!("{owner}: {what}"));
    }

    /// Notes something with no place in the model.
    ///
    /// # Arguments
    ///
    /// * `owner` - The component's name.
    /// * `what` - What it is.
    fn note(&mut self, owner: &str, what: &str) {
        self.notes.push(format!("{owner}: {what}"));
    }

    /// Brings a form drawn for another number of dots per inch to the usual one.
    ///
    /// # Arguments
    ///
    /// * `form` - The form.
    fn scale(&mut self, form: &mut Component) {
        let dots = form
            .number("DesignTimePPI")
            .or_else(|| form.number("PixelsPerInch"))
            .filter(|dots| (48.0..=960.0).contains(dots))
            .unwrap_or(DOTS);

        if dots == DOTS || form.flag("Scaled") == Some(false) {
            return;
        }

        let mut inside = vec![&mut *form];

        while let Some(component) = inside.pop() {
            for (name, value) in &mut component.properties {
                let last = name.rsplit('.').next().unwrap_or(name);
                let scaled = [
                    "Left",
                    "Top",
                    "Width",
                    "Height",
                    "ClientWidth",
                    "ClientHeight",
                    "ButtonWidth",
                    "ButtonHeight",
                ]
                .iter()
                .any(|n| n.eq_ignore_ascii_case(last));

                if let (true, Value::Int(n)) = (scaled, &*value) {
                    *value = Value::Int((*n as f64 * DOTS / dots).round() as i64);
                }
            }

            inside.extend(&mut component.children);
        }

        self.changes.push(format!(
            "it was drawn for {dots} dots per inch, and is now the size it has at {DOTS}"
        ));
    }

    /// Takes the events of a component.
    ///
    /// # Arguments
    ///
    /// * `component` - The component.
    ///
    /// # Returns
    ///
    /// The events.  The first one that names a method gets its code.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the components handle more than [`MAX_EVENTS`].
    fn take_events(
        &mut self,
        component: &mut Component,
    ) -> Result<Vec<ImportedEvent>, ImportError> {
        let mut events = Vec::new();

        component.properties.retain(|(name, value)| {
            let is_event = |last: &str| {
                last.len() > 2 && last.starts_with("On") && last.as_bytes()[2].is_ascii_uppercase()
            };

            match value {
                Value::Name(handler) if name.rsplit('.').next().is_some_and(is_event) => {
                    events.push((name.clone(), handler.clone()));
                    false
                }
                _ => true,
            }
        });
        self.count_events(events.len())?;

        Ok(events
            .into_iter()
            .map(|(name, handler)| ImportedEvent {
                name,
                code: self
                    .methods
                    .remove(&handler.to_lowercase())
                    .unwrap_or_default()
                    .to_string(),
                handler,
                named: true,
                ..ImportedEvent::default()
            })
            .collect())
    }

    /// Counts events against the most a form may have.
    ///
    /// # Arguments
    ///
    /// * `more` - How many there are to add.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the components handle more than [`MAX_EVENTS`].
    fn count_events(&mut self, more: usize) -> Result<(), ImportError> {
        self.events = self.events.saturating_add(more);

        if self.events > MAX_EVENTS {
            return Err(ImportError(format!(
                "its components handle more than {MAX_EVENTS} events"
            )));
        }

        Ok(())
    }

    /// Counts the choices of a group, and the events each gets, before they are made.
    ///
    /// # Arguments
    ///
    /// * `group` - The group.
    /// * `events` - How many events the group has.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the groups have more than [`MAX_WIDGETS`] choices, or the
    /// components handle more than [`MAX_EVENTS`] events.
    fn count_choices(&mut self, group: &Component, events: usize) -> Result<(), ImportError> {
        let Some(Value::List(items)) = group.get("Items.Strings") else {
            return Ok(());
        };

        self.choices = self.choices.saturating_add(items.len());

        if self.choices > MAX_WIDGETS {
            return Err(ImportError(format!(
                "the form has more than {MAX_WIDGETS} widgets"
            )));
        }

        // The group's own are counted.
        self.count_events(events.saturating_mul(items.len().saturating_sub(1)))
    }

    /// Puts the parts of a font together, so that it is one line of the report.
    ///
    /// # Arguments
    ///
    /// * `component` - The component.
    fn join_font(component: &mut Component) {
        let mut parts = Vec::new();

        for name in ["Name", "Height", "Size", "Style"] {
            match component.take(&format!("Font.{name}")) {
                Some(Value::Text(text) | Value::Name(text)) => parts.push(text),
                Some(Value::Int(n)) => {
                    parts.push(format!("{} {}", name.to_lowercase(), n.unsigned_abs()));
                }
                Some(Value::Set(names)) => parts.extend(names),
                _ => {}
            }
        }

        for name in ["Charset", "Pitch", "Quality", "CharSet", "Orientation"] {
            component.take(&format!("Font.{name}"));
        }

        if !parts.is_empty() {
            component.set("Font", Value::Text(parts.join(", ")));
        }
    }

    /// Turns the properties that are left into the model's.
    ///
    /// # Arguments
    ///
    /// * `component` - The component.
    /// * `owner` - Its name, for the notes.
    ///
    /// # Returns
    ///
    /// The properties.  Binary data goes into the notes.
    fn properties(&mut self, component: &mut Component, owner: &str) -> Vec<ImportedProperty> {
        Self::join_font(component);

        let mut out = Vec::new();

        for (name, value) in std::mem::take(&mut component.properties) {
            let last = name.rsplit('.').next().unwrap_or(&name);
            let is_color = last.to_ascii_lowercase().ends_with("color");

            if IGNORED.iter().any(|n| n.eq_ignore_ascii_case(&name))
                || is_color && is_usual_color(&value)
            {
                continue;
            }

            let color = if is_color { color(&value) } else { None };
            let value = match (color, value) {
                (Some(color), _) => color,
                (None, Value::Int(n)) => ImportedValue::Number(n as f64),
                (None, Value::Float(n)) => ImportedValue::Number(n),
                (None, Value::Bool(on)) => ImportedValue::Bool(on),
                (None, Value::Text(text)) => ImportedValue::Text(text.replace("\r\n", "\n")),
                (None, Value::Name(name)) => ImportedValue::Text(name),
                (None, Value::Set(names)) => ImportedValue::Text(names.join(", ")),
                (None, Value::List(values)) => ImportedValue::Text(lines(&values)),
                (None, Value::Items(items)) => {
                    ImportedValue::Text(format!("{} items", items.len()))
                }
                (None, Value::Binary(_)) => {
                    self.note(
                        owner,
                        &format!("its {name} is binary data, which no widget here shows"),
                    );
                    continue;
                }
                (None, Value::Nil) => continue,
            };

            out.push(ImportedProperty { name, value });
        }

        out
    }

    /// Takes a picture.
    ///
    /// # Arguments
    ///
    /// * `component` - The component.
    /// * `property` - The property with the picture.
    ///
    /// # Returns
    ///
    /// The picture; `None` when it has none, or it cannot be read, which goes into the notes.
    fn take_picture(&mut self, component: &mut Component, property: &str) -> Option<Picture> {
        let Value::Binary(bytes) = component.take(property)? else {
            return None;
        };

        picture_file(&bytes)
            .and_then(|file| self.decoder.decode(file))
            .map_err(|why| self.note(&component.name, &format!("its {property}: {why}")))
            .ok()
    }

    /// Converts the form.
    ///
    /// # Arguments
    ///
    /// * `form` - The form.
    ///
    /// # Returns
    ///
    /// The form.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when its components handle too many events.
    fn form(&mut self, mut form: Component) -> Result<ImportedForm, ImportError> {
        if form.inherited {
            self.notes.push(
                "it inherits from another form, which is not read: only what this one adds or \
                 changes is here"
                    .to_string(),
            );
        }

        self.take_actions(&mut form.children)?;

        let mut events = self.take_events(&mut form)?;
        let (width, height) = form_size(&form);
        let menu = match form.take("Menu") {
            Some(Value::Name(name)) => name,
            _ => String::new(),
        };

        for name in [
            "Left",
            "Top",
            "Width",
            "Height",
            "ClientWidth",
            "ClientHeight",
            "Font.Color",
        ] {
            form.take(name);
        }

        let children = std::mem::take(&mut form.children);
        let items = self.items(children, &form.name, (width, height))?;
        let (widgets, layout) = align::arrange(&form.name, items, (width, height));
        let properties = self.properties(&mut form, "the form");

        events.append(&mut self.form_events);

        Ok(ImportedForm {
            menus: self.bar(&menu),
            name: form.name,
            width,
            height,
            properties,
            events,
            widgets,
            layout,
            resources: Vec::new(),
            code: String::new(),
            changes: std::mem::take(&mut self.changes),
            notes: std::mem::take(&mut self.notes),
        })
    }

    /// Settles which menu is the form's menu bar.
    ///
    /// # Arguments
    ///
    /// * `menu` - The name of the form's menu; empty when it names none.
    ///
    /// # Returns
    ///
    /// The menus of the menu bar, and the context menus.
    fn bar(&mut self, menu: &str) -> Vec<ImportedMenu> {
        let menus = std::mem::take(&mut self.menus);
        let named = menus.iter().position(|m| m.name.eq_ignore_ascii_case(menu));
        let bar = named.or_else(|| menus.iter().position(|m| !m.context));
        let mut out = Vec::new();

        for (at, mut menu) in menus.into_iter().enumerate() {
            if Some(at) == bar {
                self.changes.extend(
                    menu.properties
                        .drain(..)
                        .map(|p| format!("{}: {} = {} is left out", menu.name, p.name, p.value)),
                );
                out.append(&mut menu.items);
            } else {
                menu.context = true;
                out.push(menu);
            }
        }

        out
    }

    /// Takes the actions out of the lists they are in, and their events.
    ///
    /// # Arguments
    ///
    /// * `components` - The components of the form.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when they handle too many events.
    fn take_actions(&mut self, components: &mut [Component]) -> Result<(), ImportError> {
        for list in components {
            if !list.is_a(&["TActionList", "TActionManager"]) {
                continue;
            }

            for mut action in std::mem::take(&mut list.children) {
                let name = action.name.clone();
                let events = self.take_events(&mut action)?;

                self.form_events
                    .extend(events.into_iter().map(|event| ImportedEvent {
                        name: format!("{} of the action {name}", event.name),
                        ..event
                    }));
                self.changed(
                    &name,
                    &format!(
                        "an action; the program registers {:?}, and what runs it is linked by that \
                         name",
                        identifier(&name, "action")
                    ),
                );
                self.actions.insert(name.to_lowercase(), action);
            }
        }

        Ok(())
    }

    /// Gives a control or menu item what its action says and it does not.
    ///
    /// # Arguments
    ///
    /// * `component` - The control or menu item.
    fn apply_action(&self, component: &mut Component) {
        let Some(Value::Name(name)) = component.take("Action") else {
            return;
        };

        if let Some(action) = self.actions.get(&name.to_lowercase()) {
            for property in [
                "Caption", "Hint", "Enabled", "Visible", "Checked", "ShortCut",
            ] {
                if let (None, Some(value)) = (component.get(property), action.get(property)) {
                    component.set(property, value.clone());
                }
            }
        }

        component.set("Action", Value::Text(identifier(&name, "action")));
    }

    /// Converts a menu or a menu item, and what it opens.
    ///
    /// # Arguments
    ///
    /// * `component` - The menu.
    ///
    /// # Returns
    ///
    /// The menu.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when the menus handle too many events.
    fn menu(&mut self, mut component: Component) -> Result<ImportedMenu, ImportError> {
        let name = component.name.clone();
        let events = self.take_events(&mut component)?;

        self.apply_action(&mut component);

        let items = std::mem::take(&mut component.children)
            .into_iter()
            .map(|item| self.menu(item))
            .collect::<Result<Vec<_>, _>>()?;
        let caption = match component.take("Caption") {
            Some(Value::Text(text)) => text,
            _ => String::new(),
        };
        let action = match component.take("Action") {
            Some(Value::Text(action)) => action,
            _ => String::new(),
        };
        let keys = match component.get("ShortCut") {
            Some(Value::Int(keys)) => shortcut(*keys),
            _ => None,
        };

        if keys.is_some() {
            component.take("ShortCut");
        }

        let is_menu = component.is_a(&["TMainMenu", "TPopupMenu"]);

        if is_menu {
            component.take("Left");
            component.take("Top");
        }

        let [disabled, checked] = [("Enabled", false), ("Checked", true)].map(
            |(name, on)| matches!(component.take(name), Some(Value::Bool(value)) if value == on),
        );

        Ok(ImportedMenu {
            separator: caption == "-" && items.is_empty(),
            context: component.is_a(&["TPopupMenu"]),
            label: access_key(if is_menu { &name } else { &caption }).0,
            action,
            shortcut: keys.unwrap_or_default(),
            disabled,
            checked,
            properties: self.properties(&mut component, &name),
            name,
            events,
            items,
        })
    }

    /// Notes a component that is nothing to see.
    ///
    /// # Arguments
    ///
    /// * `component` - The component.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it and what is in it handle too many events.
    fn unseen(&mut self, mut component: Component) -> Result<(), ImportError> {
        let name = component.name.clone();
        let mut inside = std::mem::take(&mut component.children);
        let count = inside.len();

        for position in ["Left", "Top"] {
            component.take(position);
        }

        let events = self.take_events(&mut component)?;

        self.add_events_of(&name, events);

        while let Some(mut child) = inside.pop() {
            let events = self.take_events(&mut child)?;

            self.add_events_of(&child.name.clone(), events);
            inside.append(&mut child.children);
        }

        let mut parts: Vec<String> = self
            .properties(&mut component, &name)
            .into_iter()
            .map(|p| format!("{} = {}", p.name, p.value))
            .collect();

        if count > 0 {
            parts.push(format!("with {count} components in it"));
        }

        let parts = if parts.is_empty() {
            String::new()
        } else {
            format!(" ({})", parts.join(", "))
        };

        self.note(
            &name,
            &format!(
                "a {} is nothing to see, so it is not on the form{parts}",
                component.class
            ),
        );
        Ok(())
    }

    /// Gives the form the events of a component that is no widget.
    ///
    /// # Arguments
    ///
    /// * `name` - The component's name.
    /// * `events` - Its events.
    fn add_events_of(&mut self, name: &str, events: Vec<ImportedEvent>) {
        self.form_events
            .extend(events.into_iter().map(|event| ImportedEvent {
                name: format!("{} of {name}", event.name),
                ..event
            }));
    }

    /// Converts the components in a form or container.
    ///
    /// # Arguments
    ///
    /// * `components` - The components, in the file's order.
    /// * `parent` - The name of what holds them.
    /// * `size` - The width and height of what holds them, in pixels.
    ///
    /// # Returns
    ///
    /// The widgets, back to front.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when they handle too many events.
    fn items(
        &mut self,
        components: Vec<Component>,
        parent: &str,
        size: (i64, i64),
    ) -> Result<Vec<Item>, ImportError> {
        let mut seen = Vec::new();

        for component in components {
            if component.is_a(&["TMainMenu", "TPopupMenu"]) {
                let menu = self.menu(component)?;

                self.menus.push(menu);
            } else if component.is_a(&UNSEEN)
                || type_of(&component.class).is_none()
                    && (component.get("Width").is_none() || component.get("Height").is_none())
            {
                self.unseen(component)?;
            } else {
                seen.push(component);
            }
        }

        controls::join_up_downs(&mut seen);

        let anchors: Vec<Anchors> = (0..seen.len())
            .map(|at| self.anchors(&seen, at, parent))
            .collect();
        let mut behind = Vec::new();
        let mut windowed = Vec::new();

        for (component, anchors) in seen.into_iter().zip(anchors) {
            let light = component.is_a(&LIGHT);
            let order = component.number("TabOrder").unwrap_or(-1.0) as i64;

            for item in self.control(component, anchors)? {
                // The label beside a field is one too.
                if light || item.measured {
                    behind.push(item);
                } else {
                    windowed.push((order, item));
                }
            }
        }

        // The keyboard goes from one to the next in the order they are in here; the file's order
        // matters only where one is in front of another.
        if !controls::overlap(windowed.iter().map(|(_, item)| &item.widget)) {
            windowed.sort_by_key(|(order, _)| *order);
        }

        let mut items: Vec<Item> = behind
            .into_iter()
            .chain(windowed.into_iter().map(|(_, item)| item))
            .collect();
        let mut widgets: Vec<ImportedWidget> = items
            .iter_mut()
            .map(|item| std::mem::take(&mut item.widget))
            .collect();

        controls::lift_labels(&mut widgets);
        self.changes.extend(widen(&mut widgets, size.0, &|widget| {
            let to = type_of(&widget.class)?;

            WIDENED
                .iter()
                .find(|(name, _)| *name == to)
                .map(|(_, beside)| *beside)
        }));

        for (item, widget) in items.iter_mut().zip(widgets) {
            item.widget = widget;
        }

        Ok(items)
    }

    /// Works out which edges a control follows when what it is in is resized.
    ///
    /// # Arguments
    ///
    /// * `siblings` - The controls in the same container.
    /// * `at` - The control's index.
    /// * `parent` - The container's name.
    ///
    /// # Returns
    ///
    /// The edges; none when it stays.
    fn anchors(&mut self, siblings: &[Component], at: usize, parent: &str) -> Anchors {
        let component = &siblings[at];

        if component
            .get("Align")
            .is_some_and(|_| !component.is("Align", "alNone"))
        {
            return Anchors::empty();
        }

        let mut out = Anchors::empty();

        for (near, far, flags, way) in [
            ("Left", "Right", (Anchors::LEFT, Anchors::RIGHT), "width"),
            ("Top", "Bottom", (Anchors::TOP, Anchors::BOTTOM), "height"),
        ] {
            let sides = [near, far];
            let moves = [near, far].map(|side| follows(siblings, at, parent, sides, side, 0));
            let free = sides.iter().all(|side| !is_anchored(component, side));

            match moves {
                _ if free && !self.lazarus => self.changed(
                    &component.name,
                    &format!(
                        "it is anchored to no edge of its {way}, so it stayed in the middle when \
                         that changed; here it stays where it is"
                    ),
                ),
                [false, false] => {}
                [false, true] => out |= flags.0 | flags.1,
                [true, true] => out |= flags.1,
                [true, false] => self.changed(
                    &component.name,
                    &format!(
                        "its anchors made it smaller when the {way} grew; here it stays as it is"
                    ),
                ),
            }
        }

        out
    }
}

/// Returns whether a control is anchored to an edge.
///
/// # Arguments
///
/// * `component` - The control.
/// * `side` - The edge, such as `Left`.
///
/// # Returns
///
/// `true` if it is; a control that does not say is anchored to the left and top.
fn is_anchored(component: &Component, side: &str) -> bool {
    match component.get("Anchors") {
        Some(Value::Set(names)) => names.iter().any(|n| {
            n.get(..2)
                .is_some_and(|start| start.eq_ignore_ascii_case("ak"))
                && n[2..].eq_ignore_ascii_case(side)
        }),
        _ => side == "Left" || side == "Top",
    }
}

/// Returns whether an edge of a control moves as much as the far edge of what holds it.
///
/// # Arguments
///
/// * `siblings` - The controls in the same container.
/// * `at` - The control's index.
/// * `parent` - The container's name.
/// * `sides` - The near and the far edge, such as `Left` and `Right`.
/// * `side` - The edge asked for.
/// * `depth` - How many controls hang on this one.
///
/// # Returns
///
/// `true` if it moves; `false` if it stays.
fn follows(
    siblings: &[Component],
    at: usize,
    parent: &str,
    sides: [&'static str; 2],
    side: &'static str,
    depth: usize,
) -> bool {
    /// The longest chain of controls anchored to each other that is followed.
    const MAX_CHAIN: usize = 64;

    let component = &siblings[at];
    let other = if side == sides[0] { sides[1] } else { sides[0] };
    let side = if is_anchored(component, side) {
        side
    } else if is_anchored(component, other) {
        // The other edge pulls this one along.
        other
    } else {
        return false;
    };
    let to = match component.get(&format!("AnchorSide{side}.Control")) {
        Some(Value::Name(name)) if depth < MAX_CHAIN => name,
        _ => return side == sides[1],
    };
    // Lazarus says "bottom" for the far edge of both ways.
    let far = component.is(&format!("AnchorSide{side}.Side"), "asrBottom")
        || component.is(&format!("AnchorSide{side}.Side"), "asrRight");
    let sibling = siblings
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(to))
        .filter(|_| !to.eq_ignore_ascii_case(parent));

    match sibling {
        Some(sibling) => {
            let edge = if far { sides[1] } else { sides[0] };

            follows(siblings, sibling, parent, sides, edge, depth + 1)
        }
        None => far,
    }
}

/// Returns the size of a form inside its borders.
///
/// # Arguments
///
/// * `form` - The form.
///
/// # Returns
///
/// The width and height, in pixels; `0` for one it does not give.
fn form_size(form: &Component) -> (i64, i64) {
    let design = |at: usize| match form.get("DesignSize") {
        Some(Value::List(size)) => match size.get(at) {
            Some(Value::Int(n)) if *n > 0 => Some(*n as f64),
            _ => None,
        },
        _ => None,
    };
    // What is aligned reaches the edges.
    let aligned = |start: &str, length: &str, across: [&str; 3]| {
        form.children
            .iter()
            .filter(|c| across.iter().any(|a| c.is("Align", a)))
            .filter_map(|c| Some(c.number(start).unwrap_or(0.0) + c.number(length)?))
            .reduce(f64::max)
    };
    let width = form
        .number("ClientWidth")
        .or_else(|| design(0))
        .or_else(|| aligned("Left", "Width", ["alTop", "alBottom", "alClient"]))
        // The borders of a window that can be resized.
        .or_else(|| form.number("Width").map(|w| w - 16.0));
    let height = form
        .number("ClientHeight")
        .or_else(|| design(1))
        .or_else(|| aligned("Top", "Height", ["alLeft", "alRight", "alClient"]))
        .or_else(|| form.number("Height").map(|h| h - 39.0));
    let pixels = |n: Option<f64>| n.unwrap_or(0.0).clamp(0.0, FARTHEST).round() as i64;

    (pixels(width), pixels(height))
}

/// Finds the picture file in a picture property, after the name of its type and its size.
///
/// # Arguments
///
/// * `bytes` - The property's data.
///
/// # Returns
///
/// The picture file.
///
/// # Errors
///
/// Why there is none.
fn picture_file(bytes: &[u8]) -> Result<&[u8], String> {
    /// How the files of the types start that are read.
    const STARTS: [&[u8]; 7] = [
        b"BM",
        b"GIF8",
        b"\xFF\xD8",
        b"\x89PNG",
        b"\0\0\x01\0",
        b"\xD7\xCD\xC6\x9A",
        b"\x01\0\0\0",
    ];

    let is_file = |bytes: &&[u8]| STARTS.iter().any(|start| bytes.starts_with(start));
    let after_name = bytes
        .first()
        .and_then(|length| bytes.get(1 + usize::from(*length)..));

    // The size comes first in some, and the name of the type, such as `TBitmap`, in others.
    [
        Some(bytes),
        bytes.get(4..),
        after_name,
        after_name.and_then(|rest| rest.get(4..)),
    ]
    .into_iter()
    .flatten()
    .find(is_file)
    .ok_or_else(|| "it is in a format Chassis does not read".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_have_names() {
        for (keys, name) in [
            (0x4000 + 0x4F, Some("Ctrl+O")),
            (0x4000 + 0x2000 + 0x74, Some("Ctrl+Shift+F5")),
            (0x8000 + 0x08, Some("Alt+Backspace")),
            (0x2E, Some("Delete")),
            (0xFF, None),
            (0, None),
        ] {
            assert_eq!(shortcut(keys).as_deref(), name, "{keys:X}");
        }
    }

    #[test]
    fn a_color_is_blue_green_and_red() {
        let red = Some(ImportedValue::Color(255, 0, 0));

        assert_eq!(color(&Value::Int(0xFF)), red);
        assert_eq!(color(&Value::Name("clRed".to_string())), red);
        assert_eq!(color(&Value::Name("clHighlight".to_string())), None);
        assert_eq!(color(&Value::Int(-16_777_211)), None);
    }

    /// Acceptance: the sample forms are the same saved as text and as binary.
    #[test]
    fn text_and_binary_files_give_the_same_form() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/chassis/import/delphi");
        let mut read = 0;

        // storage-check: allow (the sample forms are files of the repository, not a project)
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();

            if super::super::reader_for(&path).is_none() {
                continue;
            }

            // storage-check: allow (the sample forms are files of the repository, not a project)
            let bytes = std::fs::read(&path).unwrap();
            let component = stream::parse(&bytes).unwrap();
            let binary = stream::tests::binary(&component);

            assert!(binary.starts_with(b"TPF0"), "{name}");
            assert_eq!(stream::parse(&binary), Ok(component), "{name}");
            assert_eq!(Delphi.read(&binary), Delphi.read(&bytes), "{name}");
            read += 1;
        }

        assert!(read >= 5, "{read}");
    }
}
