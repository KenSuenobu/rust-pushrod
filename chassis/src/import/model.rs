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

/// A property's value as read from a file.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportedValue {
    /// Text; a list has one item per line.
    Text(String),
    /// A number.
    Number(f64),
    /// A true or false value.
    Bool(bool),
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
    /// The widgets inside it, back to front.
    pub children: Vec<ImportedWidget>,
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
    /// The widgets on the form, back to front.
    pub widgets: Vec<ImportedWidget>,
    /// What the reader found and could not put into the model, one sentence each; the report
    /// lists them as not supported.
    pub notes: Vec<String>,
}
