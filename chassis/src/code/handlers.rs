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

//! # Creating and opening handlers
//!
//! Choosing one of a widget's events goes straight to its code ([`open`]).  If the form's handler
//! file has the handler, the Code tab shows it with the caret in its body.  If not, Chassis adds
//! it first:
//!
//! ```text
//!   pub fn on_ok_button_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {   read-only
//!       |                                                                            the caret
//!   }                                                                                read-only
//! ```
//!
//! * **A double-click** on a widget in the Designer opens the handler of its default event, such
//!   as `Clicked` for a button ([`open_default`]).
//! * **The stub compiles.**  Its parameters are those the engine's registration method passes
//!   ([`callback_params`]), and the types it names are imported if the file does not import them
//!   ([`imports`]).
//! * **It goes after the widget's other handlers**, or at the end of the file.
//! * **Its name is its wiring.**  Save generates the wiring from the handlers in the file (see
//!   [`wiring`](crate::codegen::wiring)), so a new handler is wired by the next save.
//! * **One undo step** takes away the stub, its `use` lines, and with them its wiring.
//! * **No handler that cannot be wired is added.**  Two events that share a registration method,
//!   such as `FocusGained` and `FocusLost`, share one handler, which is opened for both.  An event
//!   with no registration method is refused, and the status bar says why.
//!
//! ```mermaid
//! flowchart TD
//!     double[Double-click a widget] --> default[Its default event]
//!     default --> open[open]
//!     open --> exists{Handler in the file?}
//!     exists -->|yes| caret[Code tab, caret in the body]
//!     exists -->|no| wired{Can it be wired?}
//!     wired -->|no| message[Status bar says why]
//!     wired -->|yes| stub[Insert and guard the stub]
//!     stub --> caret
//! ```

use chassis_code_editor::{Anchor, CodeEditor};
use pushrod::engine::Engine;
use pushrod::event::{EngineEvent, EngineEventKind};

use super::{imports, view};
use crate::app::{self, ChassisState};
use crate::codegen::wiring::handler_names;
use crate::commands::CommandHost;
use crate::designer::selection::object_of;
use crate::editor_tabs::EditorTab;
use crate::project::form_module;
use crate::project::handlers::scan_functions;

/// The application state's type, which the generated wiring uses too.
const STATE_TYPE: &str = "crate::AppState";

/// The type of the handle a handler changes the window with.
const UI_TYPE: &str = "pushrod::engine::Ui";

/// A parameter a handler gets after `state` and `ui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Param {
    /// Its name, such as `checked`.
    pub name: &'static str,
    /// Its type: a primitive, such as `bool`, or a full path.
    pub type_path: &'static str,
}

/// What [`open`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// The handler was there: its name.
    Existing(String),
    /// The handler was added: its name.
    Created(String),
}

/// Returns the parameters an engine registration method passes a handler, after `state` and `ui`.
///
/// They are part of the event's payload: `on_click`, for one, passes none of `Clicked`'s.
///
/// # Arguments
///
/// * `callback` - The method's name, such as `on_toggle`.
///
/// # Returns
///
/// The parameters; `None` for a method Chassis does not know.
pub fn callback_params(callback: &str) -> Option<&'static [Param]> {
    const CHECKED: &[Param] = &[Param {
        name: "checked",
        type_path: "bool",
    }];
    const FOCUSED: &[Param] = &[Param {
        name: "focused",
        type_path: "bool",
    }];
    const HOVERED: &[Param] = &[Param {
        name: "hovered",
        type_path: "bool",
    }];
    const KEY: &[Param] = &[
        Param {
            name: "key",
            type_path: "pushrod::input::Key",
        },
        Param {
            name: "modifiers",
            type_path: "pushrod::input::Modifiers",
        },
    ];

    match callback {
        "on_click"
        | "on_press"
        | "on_release"
        | "on_activate"
        | "on_value_change"
        | "on_selection_change"
        | "on_text_change"
        | "on_editing_finished" => Some(&[]),
        "on_toggle" => Some(CHECKED),
        "on_focus_change" => Some(FOCUSED),
        "on_hover" => Some(HOVERED),
        "on_key_press" => Some(KEY),
        _ => None,
    }
}

/// Writes a handler with an empty body.
///
/// # Arguments
///
/// * `source` - The handler file it is for, which decides how the types are written.
/// * `name` - The handler's name.
/// * `params` - Its parameters after `state` and `ui`.
///
/// # Returns
///
/// The function, and the paths the file must import for it.
pub fn stub(source: &str, name: &str, params: &[Param]) -> (String, Vec<&'static str>) {
    let mut paths = vec![STATE_TYPE, UI_TYPE];

    paths.extend(
        params
            .iter()
            .map(|param| param.type_path)
            .filter(|path| path.contains("::")),
    );

    let written = imports::written_as(source, &paths);
    let type_of = |path: &'static str| {
        paths
            .iter()
            .position(|p| *p == path)
            .map_or(path, |at| written[at].text.as_str())
    };
    let state = type_of(STATE_TYPE);
    let mut signature = format!(
        "pub fn {name}(state: &mut {state}, ui: &mut {}<'_, {state}>",
        type_of(UI_TYPE)
    );

    for param in params {
        signature.push_str(&format!(", {}: {}", param.name, type_of(param.type_path)));
    }

    let needed = paths
        .iter()
        .zip(&written)
        .filter(|(_, w)| w.needs_use)
        .map(|(path, _)| *path)
        .collect();

    (format!("{signature}) {{\n    \n}}"), needed)
}

/// Returns where the caret goes in a handler: at the first code of its body or, when it has
/// none, at the end of its first empty line.
///
/// # Arguments
///
/// * `source` - The handler file.
/// * `name` - The handler.
///
/// # Returns
///
/// The byte offset; `None` if the file has no such function.
pub fn body_caret(source: &str, name: &str) -> Option<usize> {
    let (functions, _) = scan_functions(source)?;
    let function = functions.into_iter().find(|f| f.name == name)?;
    let Some(body) = function.body else {
        return Some(function.range.start);
    };
    let start = body.start + 1;
    let inside = source.get(start..body.end.saturating_sub(1))?;

    if let Some(code) = inside.find(|c: char| !c.is_whitespace()) {
        return Some(start + code);
    }

    let mut lines = inside.split('\n');
    let first = lines.next().unwrap_or_default().len();

    // The last piece is the closing brace's indentation, not a line of the body.
    Some(match (lines.next(), lines.next()) {
        (Some(line), Some(_)) => start + first + 1 + line.trim_end_matches('\r').len(),
        _ => start,
    })
}

/// Says in the status bar why no handler was opened.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `message` - The reason.
///
/// # Returns
///
/// `None`, for [`open`] to return.
fn refuse(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    message: String,
) -> Option<Opened> {
    state.message = message;
    app::refresh_status(host.widgets(), state);
    None
}

/// Switches to the Code tab, if it is not showing already, closing any resource editor over it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub(crate) fn show_code(state: &mut ChassisState, host: &mut impl CommandHost) {
    app::close_resource_editors(state);
    state.editor.select(EditorTab::Code);
    view::switched(state, host);
}

/// Puts the caret in a handler's body, which also selects its widget.
///
/// # Arguments
///
/// * `state` - The application state; the Code tab is showing.
/// * `host` - The engine or a `Ui` handle.
/// * `name` - The handler.
fn place_caret(state: &mut ChassisState, host: &mut impl CommandHost, name: &str) {
    let Some(buffer) = state.code.buffer() else {
        return;
    };
    // While the code does not parse, the function may only be known from before.
    let caret = body_caret(&buffer.text, name).or_else(|| {
        let known = buffer.functions.iter().find(|f| f.name == name)?;

        Some(known.range.start)
    });

    if let Some(caret) = caret
        && let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code)
    {
        editor.set_caret(caret);
        view::follow_caret(state, host);
    }
}

/// Adds a handler to the open form's code, as one undo step, and guards its generated lines.
///
/// # Arguments
///
/// * `state` - The application state; the Code tab is showing.
/// * `host` - The engine or a `Ui` handle.
/// * `object` - The widget's object number.
/// * `name` - The handler's name.
/// * `params` - Its parameters after `state` and `ui`.
///
/// # Returns
///
/// `true` if it was added.
fn create(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    object: u32,
    name: &str,
    params: &[Param],
) -> bool {
    let Some(buffer) = state.code.buffer() else {
        return false;
    };
    let (text, needed) = stub(&buffer.text, name, params);
    let anchor = buffer
        .functions
        .iter()
        .rfind(|function| function.object == Some(object))
        .map_or(Anchor::DocumentEnd, |last| Anchor::Offset(last.range.end));
    let Some(editor) = host.widgets().get_as_mut::<CodeEditor>(state.ids.code) else {
        return false;
    };
    let inserted = editor.grouped(|editor| {
        editor.insert_function(anchor, &text)?;

        match imports::insertion(&editor.text(), &needed) {
            Some((at, lines)) => editor.insert_text(at, &lines).map(|_| ()),
            None => Ok(()),
        }
    });

    if inserted.is_err() {
        return false;
    }

    view::added(state, host);
    true
}

/// Opens the handler of a widget's event in the Code tab, with the caret in its body, and adds it
/// first if the form's handler file has none.  When it can do neither, the status bar says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `object` - The object number of a widget on the open form.
/// * `event` - The event's name, such as `Clicked`.
///
/// # Returns
///
/// What it did; `None` if no handler was opened.
pub fn open(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    object: u32,
    event: &str,
) -> Option<Opened> {
    // The names of the form's widgets now, and the handler file as it is on disk.
    view::load(state, host);

    let file = state.resources.as_ref()?;
    let names = handler_names(file, &app::registry());
    let symbol = file
        .symbols
        .iter()
        .find(|s| s.kind == pushrod::form::SymbolKind::Id && s.id == object)
        .map(|s| s.name.clone());
    let Some(widget) = symbol else {
        return refuse(
            state,
            host,
            "Name the widget first: its handlers are named after it".to_string(),
        );
    };
    let Some((_, name, wiring)) = names
        .iter()
        .find(|(number, _, wiring)| *number == object && wiring.event == event)
    else {
        return refuse(state, host, format!("{widget} has no {event} event"));
    };
    let known = |name: &str| {
        state
            .code
            .buffer()
            .is_some_and(|buffer| buffer.functions.iter().any(|f| f.name == name))
    };

    if known(name) {
        show_code(state, host);
        place_caret(state, host, name);
        return Some(Opened::Existing(name.clone()));
    }

    // Another event with the same registration method: one handler gets both.
    let shared = names.iter().find(|(number, other, w)| {
        *number == object
            && !wiring.callback.is_empty()
            && w.callback == wiring.callback
            && known(other)
    });

    if let Some((_, other, _)) = shared {
        show_code(state, host);
        place_caret(state, host, other);
        state.message = format!("{other} handles {event} too");
        app::refresh_status(host.widgets(), state);
        return Some(Opened::Existing(other.clone()));
    }

    if names.iter().filter(|(_, other, _)| other == name).count() > 1 {
        return refuse(
            state,
            host,
            format!("{name} would be the handler of two widgets: rename one"),
        );
    }

    let Some(params) = callback_params(&wiring.callback) else {
        return refuse(
            state,
            host,
            format!("{event} has no handler of its own: use Engine::on_event"),
        );
    };
    let clean = state
        .code
        .buffer()
        .and_then(|buffer| scan_functions(&buffer.text))
        .is_some_and(|(_, clean)| clean);

    show_code(state, host);

    if !clean {
        let module = state.editor.form().map(form_module).unwrap_or_default();

        return refuse(
            state,
            host,
            format!("Fix the syntax errors in {module}.rs, then add {name}"),
        );
    }

    if !create(state, host, object, name, params) {
        return refuse(state, host, format!("{name} could not be added"));
    }

    place_caret(state, host, name);
    Some(Opened::Created(name.clone()))
}

/// Opens the handler of a widget's default event, as a double-click on it does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `object` - The object number of a widget on the open form.
///
/// # Returns
///
/// What it did; `None` if no handler was opened.
pub fn open_default(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    object: u32,
) -> Option<Opened> {
    let file = state.resources.as_ref()?;
    let type_name = &file.objects.get(object as usize)?.type_name;

    match app::registry().default_event(type_name) {
        Some(event) => open(state, host, object, event.name),
        None => {
            let message = format!("{type_name} has no default event");

            refuse(state, host, message)
        }
    }
}

/// Makes a double-click on a widget in the Designer open the handler of its default event.
///
/// # Arguments
///
/// * `engine` - The engine.
pub fn connect(engine: &mut Engine<ChassisState>) {
    engine.on_engine_event_filtered(
        &[EngineEventKind::DesignActivated],
        |state: &mut ChassisState, ui, event| {
            let EngineEvent::DesignActivated { id } = event else {
                return;
            };
            let object = match (state.resources.as_ref(), state.designer.form()) {
                (Some(file), Some(form)) => object_of(file, form, *id),
                _ => None,
            };

            if let Some(object) = object {
                open_default(state, ui, object);
            }
        },
    );
}
