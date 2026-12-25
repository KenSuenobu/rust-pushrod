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

//! # The model every reader fills in
//!
//! A reader turns a file into [`ImportedForm`]s: widgets, properties, and events, all under the
//! names the original tool gave them.  A reader never names a Pushrod type here; the reader's
//! [table](super::matching) does the matching.  What a reader could not put into the model goes
//! into [`ImportedForm::notes`], so the report still lists it.

use std::sync::Arc;

use pushrod::layout::Anchors;
use pushrod::widget::Behavior;

/// A property's value as read from a file.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportedValue {
    /// Text; a list has one item per line.
    Text(String),
    /// A number.
    Number(f64),
    /// A true or false value.
    Bool(bool),
    /// A color: red, green, and blue.
    Color(u8, u8, u8),
    /// A picture, as a PNG file.  Widgets that share one picture share its bytes.
    Picture(Arc<[u8]>),
    /// An icon: its picture and mask, as PNG files, and its caption.
    Icon {
        /// The picture, clear where the mask is.
        image: Arc<[u8]>,
        /// The mask.
        mask: Arc<[u8]>,
        /// The text under it.
        caption: String,
    },
}

impl std::fmt::Display for ImportedValue {
    /// Writes the value as the report shows it: text in quotes, on one line, and cut short when
    /// it is long.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        /// The most characters of a text shown.
        const SHOWN: usize = 60;

        match self {
            ImportedValue::Text(text) => {
                let short: String = text.chars().take(SHOWN).collect();
                let more = if short.len() < text.len() { "…" } else { "" };

                write!(f, "{short:?}{more}")
            }
            ImportedValue::Number(number) => write!(f, "{number}"),
            ImportedValue::Bool(value) => write!(f, "{value}"),
            ImportedValue::Color(r, g, b) => write!(f, "#{r:02X}{g:02X}{b:02X}"),
            ImportedValue::Picture(_) => f.write_str("a picture"),
            ImportedValue::Icon { .. } => f.write_str("an icon"),
        }
    }
}

/// One property of a widget or a form.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedProperty {
    /// The original name, such as `Caption`.
    pub name: String,
    /// The value.
    pub value: ImportedValue,
}

/// One event of a widget or a form that the original program handles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportedEvent {
    /// The original event's name, such as `Click`.
    pub name: String,
    /// The original handler's name, such as `SaveClick`; empty when it has none of its own.
    pub handler: String,
    /// The original handler's source, which becomes a comment; empty when it is not known.
    pub code: String,
    /// The widget's number when several share the handler, as in a control array: the handler
    /// becomes one function that gets the number, and each widget's own calls it.  Only one of
    /// the events needs the code.
    pub index: Option<usize>,
    /// Whether the original handler is a procedure that any event can name, as in Delphi: it
    /// becomes one function, and the handler of each event that names it calls it.
    pub named: bool,
    /// Whether the event gets a function even when no Pushrod event calls it, so that every
    /// original handler has a place to be written.
    pub always: bool,
}

/// How a widget or a form arranges what is inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportedLayout {
    /// From top to bottom.
    Column,
    /// From left to right.
    Row,
}

/// The place of a widget in the layout of what it is in.  It fills that place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportedSlot {
    /// Whether it takes the space the others leave.
    pub stretch: bool,
    /// The space around it, in pixels: left, top, right, and bottom.
    pub margins: [u32; 4],
}

/// One widget as read from a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportedWidget {
    /// The original type, such as `CommandButton`.
    pub class: String,
    /// The original name, such as `Command1`; may be empty.
    pub name: String,
    /// The left edge, in pixels, relative to the widget or form it is in.
    pub x: i64,
    /// The top edge, in pixels, relative to the widget or form it is in.
    pub y: i64,
    /// The width, in pixels; `0` when the file gives none.
    pub width: i64,
    /// The height, in pixels; `0` when the file gives none.
    pub height: i64,
    /// The properties, other than the position and size.
    pub properties: Vec<ImportedProperty>,
    /// The events the original program handles.
    pub events: Vec<ImportedEvent>,
    /// The widgets inside it, back to front; with a layout, in its order.
    pub children: Vec<ImportedWidget>,
    /// How it arranges them; `None` leaves each where it is.
    pub layout: Option<ImportedLayout>,
    /// Its place, when what it is in has a layout.
    pub slot: Option<ImportedSlot>,
    /// Which edges it follows when what it is in, which has no layout, is resized.
    pub anchors: Anchors,
    /// What it does besides what a new widget of its type does, such as being the default button.
    pub behavior: Behavior,
}

/// One menu, or one item of a menu, as read from a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportedMenu {
    /// The original name, such as `mnuFileOpen`; may be empty.
    pub name: String,
    /// The name of the action it runs, when it shares one with other widgets; empty for one of its
    /// own, named after it.
    pub action: String,
    /// The text shown, with a `_` before the letter that chooses it.
    pub label: String,
    /// Whether it is a divider line.
    pub separator: bool,
    /// Whether a menu of the form is opened by a right-click instead of from the menu bar.
    pub context: bool,
    /// The shortcut, such as `Ctrl+O`; empty for none.
    pub shortcut: String,
    /// Whether it cannot be chosen.
    pub disabled: bool,
    /// Whether it is a check item, and is checked.
    pub checked: bool,
    /// The properties with no place above.
    pub properties: Vec<ImportedProperty>,
    /// The events the original program handles.
    pub events: Vec<ImportedEvent>,
    /// The items it opens.
    pub items: Vec<ImportedMenu>,
}

/// Something a file holds that is no form and no widget's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportedResource {
    /// A text.
    String {
        /// The original name.
        name: String,
        /// The text.
        text: String,
    },
    /// A message with buttons.
    Alert {
        /// The original name.
        name: String,
        /// GEM's number of its icon: none, note, question, or stop.
        icon: u8,
        /// The message.
        message: String,
        /// The buttons' texts.
        buttons: Vec<String>,
    },
    /// A picture.
    Image {
        /// The original name.
        name: String,
        /// The PNG file.
        png: Arc<[u8]>,
    },
}

/// One form as read from a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportedForm {
    /// The original name, such as `LoginForm`; may be empty.
    pub name: String,
    /// The width, in pixels; `0` when the file gives none.
    pub width: i64,
    /// The height, in pixels; `0` when the file gives none.
    pub height: i64,
    /// The form's own properties.
    pub properties: Vec<ImportedProperty>,
    /// The form's own events.
    pub events: Vec<ImportedEvent>,
    /// The widgets on the form, back to front; with a layout, in its order.
    pub widgets: Vec<ImportedWidget>,
    /// How it arranges them; `None` leaves each where it is.
    pub layout: Option<ImportedLayout>,
    /// The form's menus: those of its menu bar, and its context menus.
    pub menus: Vec<ImportedMenu>,
    /// The file's texts, messages, and pictures that are no widget's.
    pub resources: Vec<ImportedResource>,
    /// The original program's code that belongs to no event, which becomes a comment; empty for
    /// none.
    pub code: String,
    /// What the reader put into the model but not as it was, one sentence each; the report lists them
    /// as changed.
    pub changes: Vec<String>,
    /// What the reader found and could not put into the model, one sentence each; the report
    /// lists them as not supported.
    pub notes: Vec<String>,
}
