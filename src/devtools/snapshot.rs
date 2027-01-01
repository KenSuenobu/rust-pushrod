// Devtools Snapshot and Restore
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

//! Answers `snapshot` and `restore`, which carry a window's state across a rebuild: the forms
//! that are open, the window's position and size, the focused widget, and the values of the
//! named widgets.  Like `reload_form`, both need the whole engine, so the engine answers them.
//!
//! ```json
//! {"forms":["details"],
//!  "window":{"x":120,"y":80,"w":640,"h":480,"maximized":false,"display":0},
//!  "focus":{"form":"details","name":"email_field"},
//!  "values":[{"form":"details","name":"name_field","property":"text","value":"Jane Doe"}]}
//! ```

use super::protocol::{self, Failure};
use crate::engine::Engine;
use crate::geometry::{Point, Size};
use crate::state::WindowPlacement;
use serde_json::{Value, json};

/// Answers `snapshot`.
///
/// # Arguments
///
/// * `engine` - The engine of the request's window.
///
/// # Returns
///
/// `{"forms":[…],"window":{…}|null,"focus":{…}|null,"values":[…]}`.  The values are those the
/// person changed in the forms' named widgets: see `LoadedForm::changed_values`.
pub(super) fn snapshot<S>(engine: &mut Engine<S>) -> Result<Value, Failure> {
    let focused = engine.widgets_ref().focused();
    let mut forms = Vec::new();
    let mut focus = Value::Null;
    let mut values = Vec::new();

    for form in engine.live_forms() {
        forms.push(json!(form.name()));

        for (name, number) in form.handle().names() {
            if focused.is_some() && form.handle().id(number) == focused {
                focus = json!({ "form": form.name(), "name": name });
            }
        }

        for (name, property, value) in form.changed_values(engine.widgets_ref()) {
            values.push(json!({
                "form": form.name(),
                "name": name,
                "property": property,
                "value": protocol::value_to_json(&value),
            }));
        }
    }

    Ok(json!({
        "forms": forms,
        "window": engine.window_now().map(|window| json!({
            "x": window.position.x,
            "y": window.position.y,
            "w": window.size.w,
            "h": window.size.h,
            "maximized": window.maximized,
            "display": window.display,
        })),
        "focus": focus,
        "values": values,
    }))
}

/// Answers `restore`.
///
/// # Arguments
///
/// * `engine` - The engine of the request's window.
/// * `params` - The request's parameters: `snapshot`, what `snapshot` answered, possibly from
///   an earlier run of the application.
///
/// # Returns
///
/// `{"forms":[…],"window":…,"focus":…,"values":…}`: the forms of the snapshot that are open,
/// whether the window's placement and the focus were restored, and how many values were.
/// Whatever no longer matches (a form that is not open, a widget that is gone, a value the
/// widget refuses) is left as it is.
///
/// # Errors
///
/// [`INVALID_REQUEST`](protocol::INVALID_REQUEST) if `snapshot` is missing or not an object.
pub(super) fn restore<S>(engine: &mut Engine<S>, params: &Value) -> Result<Value, Failure> {
    let snapshot = params
        .get("snapshot")
        .filter(|snapshot| snapshot.is_object())
        .ok_or_else(|| {
            Failure::new(
                protocol::INVALID_REQUEST,
                "snapshot is what the snapshot method answered",
            )
        })?;
    let text =
        |value: &Value, name: &str| value.get(name).and_then(Value::as_str).map(String::from);
    let named = |engine: &Engine<S>, form: &str, name: &str| {
        engine
            .live_forms()
            .into_iter()
            .find(|loaded| loaded.name() == form)
            .and_then(|loaded| loaded.handle().named(name))
    };
    let mut restored_forms = Vec::new();

    for form in snapshot["forms"].as_array().into_iter().flatten() {
        let Some(form) = form.as_str() else { continue };

        if engine
            .live_forms()
            .iter()
            .any(|loaded| loaded.name() == form)
        {
            restored_forms.push(json!(form));
        }
    }

    let mut values = 0;

    for entry in snapshot["values"].as_array().into_iter().flatten() {
        let (Some(form), Some(name), Some(property)) = (
            text(entry, "form"),
            text(entry, "name"),
            text(entry, "property"),
        ) else {
            continue;
        };
        let Some(id) = named(engine, &form, &name) else {
            continue;
        };
        let kind = engine
            .widgets_ref()
            .get(id)
            .and_then(|widget| {
                widget
                    .properties()
                    .into_iter()
                    .find(|listed| listed.name == property)
            })
            .map(|listed| listed.kind);
        let Some(kind) = kind else { continue };
        let Ok(value) = protocol::value_from_json(Some(kind), &entry["value"]) else {
            continue;
        };

        if engine.widgets().set_property(id, &property, &value).is_ok() {
            values += 1;
        }
    }

    let focus = &snapshot["focus"];
    let focused = match (text(focus, "form"), text(focus, "name")) {
        (Some(form), Some(name)) => {
            named(engine, &form, &name).is_some_and(|id| engine.widgets().set_focus(id))
        }
        _ => false,
    };
    let window = snapshot["window"].as_object().and_then(|window| {
        let number = |name: &str| window.get(name).and_then(Value::as_i64);
        let (x, y) = (
            i32::try_from(number("x")?).ok()?,
            i32::try_from(number("y")?).ok()?,
        );
        let (w, h) = (
            u32::try_from(number("w")?).ok()?,
            u32::try_from(number("h")?).ok()?,
        );

        Some(WindowPlacement {
            position: Point { x, y },
            size: Size { w, h },
            maximized: window
                .get("maximized")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            display: window
                .get("display")
                .and_then(Value::as_u64)
                .and_then(|display| u32::try_from(display).ok())
                .unwrap_or(0),
        })
    });
    let placed = window.is_some();

    if let Some(window) = window {
        engine.place_window_later(window);
    }

    Ok(json!({
        "forms": restored_forms,
        "window": placed,
        "focus": focused,
        "values": values,
    }))
}
