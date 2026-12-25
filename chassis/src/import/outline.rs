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

//! # Form outlines
//!
//! A form outline is a small JSON file (`*.form.json`) that lists a form's widgets, for tools
//! that have no format of their own Chassis reads: a script can write one from anything.
//!
//! ```json
//! {
//!   "forms": [
//!     {
//!       "name": "Login",
//!       "width": 320,
//!       "height": 200,
//!       "widgets": [
//!         {
//!           "type": "button",
//!           "name": "SignIn",
//!           "x": 220, "y": 160, "width": 84, "height": 28,
//!           "properties": { "text": "Sign in", "enabled": true },
//!           "events": { "click": { "handler": "signIn", "code": "signIn(user)" } },
//!           "children": []
//!         }
//!       ]
//!     }
//!   ]
//! }
//! ```
//!
//! Everything but `forms` and a widget's `type` may be left out.  A property is text, a number,
//! `true` or `false`, or a list of texts; an event is an object, or `null` when only its name is
//! known.  [`TABLE`] lists the types, properties, and events that have a match.  Anything else
//! is reported as not supported.

use serde_json::{Map, Value};

use super::matching::{EventMatch, Kind, PropertyMatch, Table, WidgetMatch};
use super::model::{ImportedEvent, ImportedForm, ImportedProperty, ImportedValue, ImportedWidget};
use super::{ImportError, Reader};

/// Shortens a row of a table: a property, or an event.
macro_rules! rows {
    ($($from:literal => $to:literal $kind:ident),* $(,)?) => {
        &[$(PropertyMatch { from: $from, to: $to, kind: Kind::$kind }),*]
    };
    ($($from:literal => $to:literal),* $(,)?) => {
        &[$(EventMatch { from: $from, to: $to }),*]
    };
}

/// The properties of a number between two others.
const RANGE: &[PropertyMatch] = rows![
    "min" => "min" Number,
    "max" => "max" Number,
    "step" => "step" Number,
    "value" => "value" Number,
    "vertical" => "vertical" Bool,
];

/// Makes a row for a widget.
///
/// # Arguments
///
/// * `from` - The outline's type.
/// * `to` - The Pushrod type.
/// * `properties` - Its properties.
/// * `events` - Its events.
///
/// # Returns
///
/// The row.
const fn row(
    from: &'static str,
    to: &'static str,
    properties: &'static [PropertyMatch],
    events: &'static [EventMatch],
) -> WidgetMatch {
    WidgetMatch {
        from,
        to,
        properties,
        events,
    }
}

/// What an outline's names become in Pushrod.
pub static TABLE: Table = Table {
    widgets: &[
        row(
            "button",
            "pushrod.button",
            rows!["text" => "text" Text],
            rows!["click" => "Clicked"],
        ),
        row(
            "checkbox",
            "pushrod.check_box",
            rows!["text" => "text" Text, "checked" => "checked" Bool],
            rows!["change" => "Toggled"],
        ),
        row(
            "radio",
            "pushrod.radio_button",
            rows!["text" => "text" Text, "checked" => "checked" Bool],
            rows!["change" => "Toggled"],
        ),
        row(
            "label",
            "pushrod.text",
            rows!["text" => "text" Text],
            rows![],
        ),
        row(
            "textfield",
            "pushrod.text_field",
            rows!["text" => "text" Text],
            rows!["change" => "TextChanged", "commit" => "EditingFinished"],
        ),
        row(
            "list",
            "pushrod.list_view",
            rows!["items" => "items" Text],
            rows!["select" => "SelectionChanged", "open" => "Activated"],
        ),
        row(
            "slider",
            "pushrod.slider",
            RANGE,
            rows!["change" => "ValueChanged"],
        ),
        row(
            "number",
            "pushrod.spin_box",
            rows![
                "min" => "min" Number,
                "max" => "max" Number,
                "step" => "step" Number,
                "value" => "value" Number,
                "decimals" => "decimals" Whole,
            ],
            rows!["change" => "ValueChanged"],
        ),
        row(
            "progress",
            "pushrod.progress_bar",
            rows!["max" => "max" Number, "value" => "value" Number],
            rows![],
        ),
        row(
            "separator",
            "pushrod.separator",
            rows!["vertical" => "vertical" Bool],
            rows![],
        ),
        row(
            "group",
            "pushrod.group_box",
            rows!["text" => "title" Text],
            rows![],
        ),
        row("panel", "pushrod.panel", rows![], rows![]),
    ],
    properties: rows![
        "enabled" => "enabled" Bool,
        "visible" => "hidden" Not,
        "tooltip" => "tooltip" Text,
    ],
    events: rows![
        "focus" => "FocusGained",
        "blur" => "FocusLost",
        "key" => "KeyPressed",
    ],
};

/// The reader of form outlines.
#[derive(Debug, Clone, Copy, Default)]
pub struct Outline;

impl Reader for Outline {
    /// Returns the format's name.
    ///
    /// # Returns
    ///
    /// `Form outline`.
    fn name(&self) -> &'static str {
        "Form outline"
    }

    /// Returns how the names of outlines end.
    ///
    /// # Returns
    ///
    /// `.form.json`.
    fn extensions(&self) -> &'static [&'static str] {
        &[".form.json"]
    }

    /// Returns what an outline's names become in Pushrod.
    ///
    /// # Returns
    ///
    /// [`TABLE`].
    fn table(&self) -> &'static Table {
        &TABLE
    }

    /// Reads an outline.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The file.
    ///
    /// # Returns
    ///
    /// Its forms.
    ///
    /// # Errors
    ///
    /// An [`ImportError`] when it is not JSON, has no `forms`, or something in it is of the
    /// wrong type.
    fn read(&self, bytes: &[u8]) -> Result<Vec<ImportedForm>, ImportError> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|e| ImportError(format!("it is damaged: {e}")))?;
        let Value::Object(mut top) = value else {
            return Err(damaged("the outline", "an object"));
        };
        let Some(Value::Array(list)) = top.remove("forms") else {
            return Err(damaged("`forms`", "a list"));
        };
        let mut forms = Vec::with_capacity(list.len());

        for value in list {
            forms.push(read_form(value)?);
        }

        if let Some(first) = forms.first_mut() {
            note_rest(top, "the outline", &mut first.notes);
        }

        Ok(forms)
    }
}

/// Returns the error for something of the wrong type.
///
/// # Arguments
///
/// * `what` - What it is.
/// * `wanted` - What it should be.
///
/// # Returns
///
/// The error.
fn damaged(what: &str, wanted: &str) -> ImportError {
    ImportError(format!("it is damaged: {what} is not {wanted}"))
}

/// Notes the members no field took.
///
/// # Arguments
///
/// * `rest` - The members.
/// * `owner` - What they belong to.
/// * `notes` - The form's notes.
fn note_rest(rest: Map<String, Value>, owner: &str, notes: &mut Vec<String>) {
    notes.extend(
        rest.into_iter()
            .map(|(key, value)| format!("{owner} has {key} = {value}")),
    );
}

/// Takes a text member.
///
/// # Arguments
///
/// * `object` - The object.
/// * `key` - The member.
///
/// # Returns
///
/// The text; empty when it has none.
///
/// # Errors
///
/// An [`ImportError`] when it is not text.
fn take_text(object: &mut Map<String, Value>, key: &str) -> Result<String, ImportError> {
    match object.remove(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(damaged(&format!("`{key}`"), "text")),
    }
}

/// Takes a position or size.
///
/// # Arguments
///
/// * `object` - The object.
/// * `key` - The member.
/// * `owner` - What it belongs to.
/// * `notes` - The form's notes, for a number that is rounded.
///
/// # Returns
///
/// The number of pixels; `0` when it has none.
///
/// # Errors
///
/// An [`ImportError`] when it is not a number.
fn take_pixels(
    object: &mut Map<String, Value>,
    key: &str,
    owner: &str,
    notes: &mut Vec<String>,
) -> Result<i64, ImportError> {
    let Some(value) = object.remove(key) else {
        return Ok(0);
    };
    let number = value
        .as_f64()
        .ok_or_else(|| damaged(&format!("`{key}`"), "a number"))?;

    if number.fract() != 0.0 {
        notes.push(format!("{owner} has {key} = {number}, a part of a pixel"));
    }

    // A number past the ends of the type becomes the end.
    Ok(number.round() as i64)
}

/// Takes the `properties` of a form or widget.
///
/// # Arguments
///
/// * `object` - The form or widget.
/// * `owner` - What it is.
/// * `notes` - The form's notes, for a value that is no property's.
///
/// # Returns
///
/// The properties.
///
/// # Errors
///
/// An [`ImportError`] when `properties` is not an object.
fn take_properties(
    object: &mut Map<String, Value>,
    owner: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<ImportedProperty>, ImportError> {
    let map = match object.remove("properties") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Object(map)) => map,
        Some(_) => return Err(damaged("`properties`", "an object")),
    };
    let mut properties = Vec::new();

    for (name, value) in map {
        let value = match &value {
            Value::String(text) => Some(ImportedValue::Text(text.clone())),
            Value::Bool(b) => Some(ImportedValue::Bool(*b)),
            Value::Number(n) => n.as_f64().map(ImportedValue::Number),
            Value::Array(items) => items
                .iter()
                .map(|v| v.as_str().filter(|s| !s.contains(['\n', '\r'])))
                .collect::<Option<Vec<&str>>>()
                .map(|lines| ImportedValue::Text(lines.join("\n"))),
            Value::Null | Value::Object(_) => None,
        }
        .ok_or(value);

        match value {
            Ok(value) => properties.push(ImportedProperty { name, value }),
            Err(value) => notes.push(format!("{owner} has {name} = {value}")),
        }
    }

    Ok(properties)
}

/// Takes the `events` of a form or widget.
///
/// # Arguments
///
/// * `object` - The form or widget.
/// * `owner` - What it is.
/// * `notes` - The form's notes.
///
/// # Returns
///
/// The events.
///
/// # Errors
///
/// An [`ImportError`] when `events`, or one of them, is of the wrong type.
fn take_events(
    object: &mut Map<String, Value>,
    owner: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<ImportedEvent>, ImportError> {
    let map = match object.remove("events") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Object(map)) => map,
        Some(_) => return Err(damaged("`events`", "an object")),
    };
    let mut events = Vec::new();

    for (name, value) in map {
        let mut event = match value {
            Value::Null => Map::new(),
            Value::Object(event) => event,
            _ => return Err(damaged(&format!("the event {name:?}"), "an object")),
        };

        events.push(ImportedEvent {
            handler: take_text(&mut event, "handler")?,
            code: take_text(&mut event, "code")?,
            name: name.clone(),
        });
        note_rest(event, &format!("{owner}'s event {name}"), notes);
    }

    Ok(events)
}

/// Takes a list of widgets, and what is inside them.  JSON deeper than the parser allows was
/// refused before, so this cannot run out of stack.
///
/// # Arguments
///
/// * `object` - The form or widget.
/// * `key` - `widgets` or `children`.
/// * `notes` - The form's notes.
///
/// # Returns
///
/// The widgets.
///
/// # Errors
///
/// An [`ImportError`] when one is damaged.
fn take_widgets(
    object: &mut Map<String, Value>,
    key: &str,
    notes: &mut Vec<String>,
) -> Result<Vec<ImportedWidget>, ImportError> {
    let list = match object.remove(key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(list)) => list,
        Some(_) => return Err(damaged(&format!("`{key}`"), "a list")),
    };
    let mut widgets = Vec::with_capacity(list.len());

    for value in list {
        let Value::Object(mut object) = value else {
            return Err(damaged("a widget", "an object"));
        };
        let class = take_text(&mut object, "type")?;

        if class.is_empty() {
            return Err(ImportError(
                "it is damaged: a widget has no `type`".to_string(),
            ));
        }

        let name = take_text(&mut object, "name")?;
        let owner = if name.is_empty() {
            format!("a {class}")
        } else {
            name.clone()
        };

        widgets.push(ImportedWidget {
            x: take_pixels(&mut object, "x", &owner, notes)?,
            y: take_pixels(&mut object, "y", &owner, notes)?,
            width: take_pixels(&mut object, "width", &owner, notes)?,
            height: take_pixels(&mut object, "height", &owner, notes)?,
            properties: take_properties(&mut object, &owner, notes)?,
            events: take_events(&mut object, &owner, notes)?,
            children: take_widgets(&mut object, "children", notes)?,
            class,
            name,
        });
        note_rest(object, &owner, notes);
    }

    Ok(widgets)
}

/// Reads one form.
///
/// # Arguments
///
/// * `value` - Its JSON.
///
/// # Returns
///
/// The form.
///
/// # Errors
///
/// An [`ImportError`] when it is damaged.
fn read_form(value: Value) -> Result<ImportedForm, ImportError> {
    let Value::Object(mut object) = value else {
        return Err(damaged("a form", "an object"));
    };
    let mut notes = Vec::new();
    let owner = "the form";
    let mut form = ImportedForm {
        name: take_text(&mut object, "name")?,
        width: take_pixels(&mut object, "width", owner, &mut notes)?,
        height: take_pixels(&mut object, "height", owner, &mut notes)?,
        properties: take_properties(&mut object, owner, &mut notes)?,
        events: take_events(&mut object, owner, &mut notes)?,
        widgets: take_widgets(&mut object, "widgets", &mut notes)?,
        notes: Vec::new(),
    };

    note_rest(object, owner, &mut notes);
    form.notes = notes;
    Ok(form)
}
