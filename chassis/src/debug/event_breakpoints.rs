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

//! # Event breakpoints
//!
//! "Stop when Save is clicked": the developer picks an event instead of a line.  Handlers have
//! names Chassis generates (`on_<widget>_<event>`), so an event breakpoint is a breakpoint on
//! that function.
//!
//! * **Turned on and off** in the design surface's widget menu (**Break on Event**) and in the
//!   inspector's Events tab (the ring at a row's left).  Only an event with a handler can have
//!   one.
//! * **Kept in the workspace settings**, by project and handler name, never in the project.
//! * **VS Code:** the generated `launch.json` entry gets a `breakpoint set -n <handler>` command
//!   for each ([`pre_run_commands`]).
//! * **RustRover and the other IntelliJ IDEs** keep breakpoints in their own workspace, so
//!   Chassis copies the handler's name and says how to add it there.
//! * **By name:** forms whose widgets and events have the same names have handlers of the same
//!   name, and the debugger stops in each.  So each of them shows the mark.
//!
//! ```mermaid
//! flowchart LR
//!     menu[Widget menu or Events tab] --> toggle[toggle_event]
//!     toggle --> settings[Workspace settings]
//!     toggle --> vscode[.vscode/launch.json preRunCommands]
//!     toggle -->|RustRover| copy[Copy the name, show the steps]
//!     settings --> marks[Red dots on the surface and in the Events tab]
//! ```

use std::collections::BTreeSet;

use pushrod::engine::Ui;
use pushrod_widgets::alert::{AlertExt, AlertKind};

use super::{Ide, open_in_ide};
use crate::app::{self, ChassisState};
use crate::code::view;
use crate::designer::{context_menu, selection};
use crate::project::handlers::scan_functions;
use crate::web;

/// Returns the LLDB commands that set a breakpoint on each handler, which CodeLLDB and
/// `lldb-dap` run before they start the program.
///
/// # Arguments
///
/// * `handlers` - The handlers' names.
///
/// # Returns
///
/// One command per name.  A name that isn't a Rust identifier, which only a settings file
/// changed by hand can hold, is left out, so it can't add LLDB commands of its own.
pub fn pre_run_commands(handlers: &[String]) -> Vec<String> {
    handlers
        .iter()
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .map(|name| format!("breakpoint set -n {name}"))
        .collect()
}

/// Returns the handlers of the open project that have an event breakpoint.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// Their names, sorted; empty without a project.
pub fn handlers(state: &ChassisState) -> Vec<String> {
    state
        .project
        .as_ref()
        .and_then(|project| state.settings.breakpoints(project.root()))
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default()
}

/// Returns whether a handler of the open project has an event breakpoint.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `handler` - The handler's name.
///
/// # Returns
///
/// `true` if it has one.  Always `false` in a browser, which has no debugger.
pub fn is_set(state: &ChassisState, handler: &str) -> bool {
    !web::BROWSER
        && state.project.as_ref().is_some_and(|project| {
            state
                .settings
                .breakpoints(project.root())
                .is_some_and(|set| set.contains(handler))
        })
}

/// Moves the breakpoints of renamed handlers to their new names, as when a widget is renamed or an
/// orphaned handler is reattached, and writes the debug configurations again.  Call it before the
/// form's code is changed.  An old name that another form's code still has keeps its breakpoint.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The stable ID of the form whose handlers are renamed.
/// * `renames` - Each old name with its new one; all are renamed at once.
pub(crate) fn rename(state: &mut ChassisState, form: u32, renames: &[(&String, &String)]) {
    let Some(project) = state.project.as_ref() else {
        return;
    };
    let root = project.root().to_path_buf();
    let Some(old) = state.settings.breakpoints(&root).cloned() else {
        return;
    };
    let mut new = BTreeSet::new();

    for name in &old {
        match renames.iter().find(|(from, _)| *from == name) {
            Some((_, to)) if in_code(state, name, |id| id == form) => {
                new.insert((*to).clone());

                if in_code(state, name, |id| id != form) {
                    new.insert(name.clone());
                }
            }
            _ => {
                new.insert(name.clone());
            }
        }
    }

    if new == old {
        return;
    }

    state.settings.set_breakpoints(&root, new);
    // A failure to save or write is reported by the next toggle; the rename itself stands.
    let _ = state.settings.save();
    let _ = crate::debug_settings::update_configurations(state);
}

/// Returns whether the code of one of some forms has a function.  Code with syntax errors, in
/// which a function can't be found reliably, has it if it mentions the name.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `name` - The function's name.
/// * `among` - Says which forms to look at, by stable ID.
///
/// # Returns
///
/// `true` if one of them has it.
fn in_code(state: &ChassisState, name: &str, among: impl Fn(u32) -> bool) -> bool {
    state.resources.iter().any(|file| {
        file.forms
            .iter()
            .filter(|form| among(form.id))
            .filter_map(|form| view::code_of(state, form.id, &form.name).ok())
            .any(|code| {
                let (functions, clean) = scan_functions(&code).unwrap_or_default();

                functions.iter().any(|f| f.name == name) || (!clean && code.contains(name))
            })
    })
}

/// Turns the breakpoint of a widget's event on or off.  An event without a handler can't have
/// one, and the status bar says so.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `object` - The widget's object number on the open form.
/// * `event` - The event's name, such as `Clicked`.
pub fn toggle_event(state: &mut ChassisState, ui: &mut Ui<ChassisState>, object: u32, event: &str) {
    if web::BROWSER {
        return;
    }

    let handler = context_menu::entries_of(state, object)
        .into_iter()
        .find(|entry| entry.event == event)
        .and_then(|entry| entry.handler);

    match handler {
        Some(handler) => toggle(state, ui, &handler),
        None => {
            state.message = format!(
                "{event} has no handler, so there is nothing to break in: add its code first"
            );
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Turns a handler's breakpoint on or off: notes it in the workspace settings, writes the debug
/// configurations again, shows the marks, and says what happened.  For RustRover and the other
/// IntelliJ IDEs, turning one on also copies the handler's name and shows how to add it there.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `handler` - The handler's name.
fn toggle(state: &mut ChassisState, ui: &mut Ui<ChassisState>, handler: &str) {
    let Some(project) = state.project.as_ref() else {
        return;
    };
    let root = project.root().to_path_buf();
    let on = !is_set(state, handler);
    let mut set = state
        .settings
        .breakpoints(&root)
        .cloned()
        .unwrap_or_default();

    if on {
        set.insert(handler.to_string());
    } else {
        set.remove(handler);
    }

    state.settings.set_breakpoints(&root, set);

    let saved = state.settings.save();
    let written = crate::debug_settings::update_configurations(state);
    let ide = state.settings.debugging.preferred;
    let intellij = matches!(ide, Ide::RustRover | Ide::IntelliJ);
    let mut message = if on && intellij {
        format!(
            "Copied {handler}: add it as a breakpoint in {}",
            open_in_ide::name(ide)
        )
    } else if on {
        format!("The debugger will stop in {handler}")
    } else {
        format!("The debugger won't stop in {handler}")
    };

    if on && ide == Ide::VsCode && !state.settings.debugging.vscode {
        message = format!(
            "{handler} is marked, but Run ▸ Debug Settings… has VS Code's launch.json turned off"
        );
    } else if !on && intellij {
        message.push_str(&format!(
            "; remove the breakpoint in {} too",
            open_in_ide::name(ide)
        ));
    }

    if let Some(written) = written {
        message = format!("{message}. {written}");
    }

    if let Err(error) = saved {
        message = format!("{message}. The workspace settings were not saved: {error}");
    }

    if on && intellij {
        ui.widgets().set_clipboard_text(handler.to_string());
        show_steps(ui, handler);
    }

    state.message = message;
    selection::follow(state, ui);
    app::refresh_status(ui.widgets(), state);
}

/// Shows how to add a breakpoint on a function in an IntelliJ IDE.
///
/// # Arguments
///
/// * `ui` - The window.
/// * `handler` - The function's name, which is on the clipboard.
fn show_steps(ui: &mut Ui<ChassisState>, handler: &str) {
    let keys = if cfg!(target_os = "macos") {
        "Cmd+Shift+F8"
    } else {
        "Ctrl+Shift+F8"
    };
    let title = format!("{handler} is copied");
    // An alert holds two lines.
    let message = format!("Press {keys}, click +, choose Symbolic Breakpoints, and paste it.");
    let alert = ui
        .alert(
            AlertKind::Info,
            &title,
            &message,
            &["OK"],
            0,
            |_: &mut ChassisState, _, _| {},
        )
        .id();

    app::float(ui, alert);
}
