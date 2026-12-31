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

//! # Keeping handlers in sync
//!
//! A handler belongs to a widget by its name, `on_<widget>_<event>`, so deleting the widget leaves
//! it without one.  Chassis never deletes code silently, and what it leaves always builds:
//!
//! * **Renaming a widget renames its handlers**; see [`names`](crate::inspector::names).
//! * **Deleting a widget asks** whether to keep its handlers ([`DeletedWidgets`]).  Either way,
//!   the widget and its code are one undo step.
//! * **A kept handler is an orphan** ([`orphans`]): a plain function the generated wiring leaves
//!   out.  **Form ▸ Orphaned Handlers…** lists them ([`orphans`](super::orphans)).
//! * **An orphan can be reattached** to an event whose handler takes the same parameters
//!   ([`targets`]), which renames the function, or deleted; each is a [`HandlerEdit`].
//! * **A function other code still uses is not deleted**, and an orphan other code uses is not
//!   reattached, since that code would no longer compile.
//!
//! ```mermaid
//! flowchart TD
//!     delete[Delete or cut a widget] --> has{Has handlers?}
//!     has -->|no| gone[Widget deleted]
//!     has -->|yes| ask[Keep, Delete, or Cancel]
//!     ask -->|Delete| code[Handlers deleted too]
//!     ask -->|Keep| orphan[Orphaned handlers]
//!     orphan --> reattach[Reattach: renamed for another event]
//!     orphan --> remove[Delete]
//!     code --> undo[One undo step each]
//!     reattach --> undo
//!     remove --> undo
//! ```

use pushrod::engine::Ui;
use pushrod::form::codegen::constant_name;
use pushrod::form::{FormEntry, FormFile, SymbolKind};
use pushrod::undo::Command as UndoCommand;
use tree_sitter::Parser;

use super::handlers::{callback_params, stub};
use super::view;
use crate::app::{self, ChassisState};
use crate::codegen::wiring::form_handler_names;
use crate::debug::event_breakpoints;
use crate::designer::placement;
use crate::inspector::names::rename_functions;
use crate::project::form_module;
use crate::project::handlers::{first_use, scan_functions};
use crate::project::resources::ResourceError;

/// The buttons of the alert that asks what happens to a deleted widget's handlers, left to right.
pub const KEEP_BUTTONS: [&str; 3] = ["Keep", "Delete", "Cancel"];

/// The index of **Keep** in [`KEEP_BUTTONS`], the default.
pub const KEEP_CHOICE: usize = 0;

/// The index of **Delete** in [`KEEP_BUTTONS`].
pub const DELETE_CHOICE: usize = 1;

/// Returns what the alert about a deleted widget's handlers says under its title.
///
/// # Arguments
///
/// * `count` - How many handlers there are.
///
/// # Returns
///
/// The message, which fits the alert's two lines.
pub fn keep_message(count: usize) -> String {
    let noun = if count == 1 { "handler" } else { "handlers" };

    format!("{count} {noun}. Kept code is listed in Form > Orphaned Handlers.")
}

/// Finds a form's handlers that no widget has: the functions named `on_...` that match no widget
/// and event of the form, as `chassis check` reports them.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form.
/// * `code` - The form's code.
///
/// # Returns
///
/// The functions' names, in source order.
pub fn orphans(file: &FormFile, form: &FormEntry, code: &str) -> Vec<String> {
    let names = view::targets_of(file, form.root);

    scan_functions(code)
        .unwrap_or_default()
        .0
        .into_iter()
        .map(|function| function.name)
        .filter(|name| name.starts_with("on_") && !names.contains_key(name))
        .collect()
}

/// An event an orphaned handler can be reattached to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The widget's object number.
    pub object: u32,
    /// The widget's name, such as `OkButton`.
    pub widget: String,
    /// The event, such as `Clicked`.
    pub event: String,
    /// The name the handler gets, such as `on_ok_button_clicked`.
    pub handler: String,
}

/// Writes a type without spaces, paths, and the elided lifetime, so two ways to write the same
/// type compare equal.
///
/// # Arguments
///
/// * `text` - The type, such as `&mut pushrod::engine::Ui<'_, AppState>`.
///
/// # Returns
///
/// The type, such as `&mutUi<AppState>`.
fn bare(text: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();

    for c in text.chars() {
        if c.is_alphanumeric() || c == '_' || c == '\'' {
            word.push(c);
        } else if c == ':' {
            word.clear();
        } else {
            out.push_str(&word);
            word.clear();

            if !c.is_whitespace() {
                out.push(c);
            }
        }
    }

    out.push_str(&word);
    out.replace("'_,", "")
}

/// Reads the types of a handler's parameters from its signature.
///
/// # Arguments
///
/// * `signature` - The signature, from `pub` to just before the body.
///
/// # Returns
///
/// The types, as [`bare`] writes them; `None` for a function the wiring cannot call: one that is
/// private, generic, `async` or `unsafe`, or returns a value.
fn parameter_types(signature: &str) -> Option<Vec<String>> {
    let source = format!("{signature} {{}}");
    let mut parser = Parser::new();

    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;

    let tree = parser.parse(&source, None)?;
    let function = tree.root_node().child(0)?;
    let mut cursor = function.walk();
    let kinds: Vec<&str> = function.children(&mut cursor).map(|n| n.kind()).collect();

    if !kinds.contains(&"visibility_modifier")
        || kinds.contains(&"function_modifiers")
        || function.child_by_field_name("type_parameters").is_some()
        || function.child_by_field_name("return_type").is_some()
    {
        return None;
    }

    let parameters = function.child_by_field_name("parameters")?;
    let mut cursor = parameters.walk();

    parameters
        .named_children(&mut cursor)
        .filter(|node| node.kind() != "line_comment" && node.kind() != "block_comment")
        .map(|node| {
            Some(bare(
                &source[node.child_by_field_name("type")?.byte_range()],
            ))
        })
        .collect()
}

/// Lists the events an orphaned handler can be reattached to: those of the form's widgets that
/// have no handler yet, and whose handler takes the same parameters.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form.
/// * `code` - The form's code.
/// * `orphan` - The handler's name.
///
/// # Returns
///
/// The events, by widget; empty when none fits or the code has no such function.
pub fn targets(file: &FormFile, form: &FormEntry, code: &str, orphan: &str) -> Vec<Target> {
    let functions = scan_functions(code).unwrap_or_default().0;
    let Some(types) = functions
        .iter()
        .find(|f| f.name == orphan)
        .and_then(|f| parameter_types(&f.signature))
    else {
        return Vec::new();
    };
    let names = form_handler_names(file, &app::registry(), form.root);
    let exists = |name: &String| functions.iter().any(|f| f.name == *name);
    let takes = |callback: &str| {
        callback_params(callback)
            .map(|params| stub(code, orphan, params).0)
            .and_then(|text| parameter_types(text.split(" {").next()?))
            .is_some_and(|wanted| wanted == types)
    };

    names
        .iter()
        .filter(|(object, name, wiring)| {
            // One handler for each registration method of a widget, and one widget for each name.
            let taken = names.iter().any(|(other, theirs, w)| {
                (other == object && w.callback == wiring.callback && exists(theirs))
                    || (other != object && theirs == name)
            });

            !taken && takes(&wiring.callback)
        })
        .map(|(object, name, wiring)| Target {
            object: *object,
            widget: file
                .symbols
                .iter()
                .find(|s| s.kind == SymbolKind::Id && s.id == *object)
                .map(|s| s.name.clone())
                .unwrap_or_default(),
            event: wiring.event.clone(),
            handler: name.clone(),
        })
        .collect()
}

/// Removes functions from Rust source, each with the doc comments, attributes, and comments right
/// above it, and one of the blank lines around it.
///
/// # Arguments
///
/// * `source` - The source text.
/// * `names` - The functions to remove.
///
/// # Returns
///
/// The new text, and each function removed, `(name, text)`, in source order.
pub fn remove_functions(source: &str, names: &[String]) -> (String, Vec<(String, String)>) {
    let functions = scan_functions(source).unwrap_or_default().0;
    let mut text = source.to_string();
    let mut removed = Vec::new();

    // From the last one back, so the offsets before it stay right.
    for function in functions.iter().rev().filter(|f| names.contains(&f.name)) {
        let (mut start, mut end) = (function.item_start, function.range.end);

        removed.push((function.name.clone(), text[start..end].to_string()));

        let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
        let line_end = view::next_line(&text, end);

        if text[line_start..start].trim().is_empty() && text[end..line_end].trim().is_empty() {
            (start, end) = (line_start, line_end);

            if text[end..].trim().is_empty() {
                // It was the last thing in the file: so are the blank lines above it.
                start = match text[..start].trim_end().len() {
                    0 => 0,
                    code => view::next_line(&text, code),
                };
                end = text.len();
            } else {
                let blank = view::next_line(&text, end);

                if text[end..blank].trim().is_empty() {
                    end = blank;
                }
            }
        }

        text.replace_range(start..end, "");
    }

    removed.reverse();
    (text, removed)
}

/// Handlers deleted from a form's code, so an undo can put them back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removal {
    /// The handlers to delete.
    names: Vec<String>,
    /// The code before and after they were deleted.
    texts: Option<(String, String)>,
    /// The functions deleted: each name with its text.
    functions: Vec<(String, String)>,
}

impl Removal {
    /// Describes deleting handlers, without doing it.
    ///
    /// # Arguments
    ///
    /// * `names` - The handlers.
    ///
    /// # Returns
    ///
    /// The removal.
    pub fn new(names: Vec<String>) -> Self {
        Self {
            names,
            ..Self::default()
        }
    }

    /// Deletes the handlers that no other code uses.  Code with syntax errors is left as it is,
    /// since its functions cannot be found reliably.
    ///
    /// # Arguments
    ///
    /// * `code` - The form's code.
    ///
    /// # Returns
    ///
    /// The new code, and a handler that was kept because the code uses it, if any.
    pub fn take(&mut self, code: &str) -> (String, Option<String>) {
        let clean = scan_functions(code).is_some_and(|(_, clean)| clean);
        let mut names = if clean {
            self.names.clone()
        } else {
            Vec::new()
        };
        let mut used = None;

        // Keeping one may leave another in use, so look again until nothing is.
        let (text, functions) = loop {
            let (text, functions) = remove_functions(code, &names);

            match first_use(&text, &names) {
                Some((name, _)) => {
                    names.retain(|other| *other != name);
                    used = Some(name);
                }
                None => break (text, functions),
            }
        };

        self.functions = functions;
        self.texts = Some((code.to_string(), text.clone()));
        (text, used)
    }

    /// Puts the deleted handlers back: where they were, or at the end of the file if the code
    /// changed since.  One whose name another function has now is left out.
    ///
    /// # Arguments
    ///
    /// * `code` - The form's code now.
    ///
    /// # Returns
    ///
    /// The new code.
    pub fn put_back(&self, code: &str) -> String {
        if let Some((before, after)) = &self.texts
            && after == code
        {
            return before.clone();
        }

        let present = scan_functions(code).unwrap_or_default().0;
        let mut text = code.to_string();

        for (name, function) in &self.functions {
            if present.iter().any(|f| f.name == *name) {
                continue;
            }

            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }

            text.push('\n');
            text.push_str(function);
            text.push('\n');
        }

        text
    }
}

/// Changes a form's code, found by the form's stable ID, and leaves it alone if it cannot be read
/// or nothing changes.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
/// * `change` - Makes the new code from the code now.
fn change_code(state: &mut ChassisState, form: u32, change: impl FnOnce(&str) -> String) {
    let Some(name) = form_name(state, form) else {
        return;
    };

    match view::code_of(state, form, &name) {
        Ok(code) => {
            let text = change(&code);

            if text != code {
                view::replace_code(state, form, &name, text);
            }
        }
        Err(error) => state.message = error.to_string(),
    }
}

/// Returns the name of a form.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's stable ID.
///
/// # Returns
///
/// The name; `None` if the resource file has no such form.
fn form_name(state: &ChassisState, form: u32) -> Option<String> {
    state
        .resources
        .as_ref()?
        .form_by_id(form)
        .map(|entry| entry.name.clone())
}

/// What deleting widgets does to their form's code: part of the
/// [`FormEdit`](crate::designer::history::FormEdit) that deletes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedWidgets {
    /// The form's stable ID.
    form: u32,
    /// The names the deleted widgets' handlers can have.
    names: Vec<String>,
    /// The deleted widgets' constants in the generated IDs.
    constants: Vec<String>,
    /// The handlers deleted with the widgets; none when they are kept.
    removal: Removal,
}

impl DeletedWidgets {
    /// Describes deleting widgets and keeping their handlers.
    ///
    /// # Arguments
    ///
    /// * `before` - The resource file with the widgets.
    /// * `after` - The resource file without them.
    /// * `form` - The form they are on.
    ///
    /// # Returns
    ///
    /// The change.
    pub fn new(before: &FormFile, after: &FormFile, form: &FormEntry) -> Self {
        let left = view::targets_of(after, form.root);
        let constants = before
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Id)
            .filter(|s| {
                !after
                    .symbols
                    .iter()
                    .any(|a| a.kind == s.kind && a.id == s.id)
            })
            .filter_map(|s| constant_name(&s.name).ok())
            .collect();

        Self {
            form: form.id,
            names: view::targets_of(before, form.root)
                .into_keys()
                .filter(|name| !left.contains_key(name))
                .collect(),
            constants,
            removal: Removal::default(),
        }
    }

    /// Lists the deleted widgets' handlers.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the form's code.
    ///
    /// # Returns
    ///
    /// The handlers in the form's code, in source order.
    pub fn handlers(&self, state: &ChassisState) -> Vec<String> {
        let code = form_name(state, self.form)
            .and_then(|name| view::code_of(state, self.form, &name).ok())
            .unwrap_or_default();

        scan_functions(&code)
            .unwrap_or_default()
            .0
            .into_iter()
            .map(|function| function.name)
            .filter(|name| self.names.contains(name))
            .collect()
    }

    /// Deletes handlers with the widgets, instead of keeping them.
    ///
    /// # Arguments
    ///
    /// * `names` - The handlers.
    pub fn delete_handlers(&mut self, names: Vec<String>) {
        self.removal = Removal::new(names);
    }

    /// Makes the change to the code, or takes it back.  If a handler had to be kept, or the code
    /// still uses a deleted widget's constant, the status bar says so.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `forward` - `true` to make the change, `false` to take it back.
    pub fn switch(&mut self, state: &mut ChassisState, forward: bool) {
        let (removal, constants) = (&mut self.removal, &self.constants);

        if !forward {
            change_code(state, self.form, |code| removal.put_back(code));
            return;
        }

        let module = form_name(state, self.form)
            .map(|name| form_module(&name))
            .unwrap_or_default();
        let wanted = !removal.names.is_empty();
        let mut message = None;

        change_code(state, self.form, |code| {
            let (text, used) = removal.take(code);

            message = if let Some(name) = used {
                Some(format!("Kept {name}: {module}.rs still uses it"))
            } else if wanted && removal.functions.is_empty() {
                Some(format!("Kept the handlers: {module}.rs has syntax errors"))
            } else {
                first_use(&text, constants)
                    .map(|(name, line)| format!("Line {line} of {module}.rs still uses {name}"))
            };
            text
        });

        if let Some(message) = message {
            state.message = message;
        }
    }
}

/// What a [`HandlerEdit`] does to an orphaned handler.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Change {
    /// Renames it, so it handles a widget's event.
    Reattach {
        /// Its name before.
        from: String,
        /// Its name after.
        to: String,
    },
    /// Deletes it.
    Delete(Removal),
}

/// The undoable reattaching or deleting of an orphaned handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerEdit {
    /// The form's stable ID.
    form: u32,
    /// What the change is, for the Edit menu.
    description: String,
    /// The change.
    change: Change,
}

impl HandlerEdit {
    /// Describes reattaching an orphaned handler to a widget's event, without doing it.
    ///
    /// # Arguments
    ///
    /// * `form` - The form.
    /// * `code` - The form's code.
    /// * `orphan` - The handler's name.
    /// * `target` - The event, from [`targets`].
    ///
    /// # Returns
    ///
    /// The command to push.
    ///
    /// # Errors
    ///
    /// A [`ResourceError`] if other code uses the handler by its name.
    pub fn reattach(
        form: &FormEntry,
        code: &str,
        orphan: &str,
        target: &Target,
    ) -> Result<Self, ResourceError> {
        let (from, to) = (orphan.to_string(), target.handler.clone());

        refuse_used(form, &rename_functions(code, &[(&from, &to)]), orphan)?;

        Ok(Self {
            form: form.id,
            description: format!("Reattach {orphan} to {}", target.widget),
            change: Change::Reattach { from, to },
        })
    }

    /// Describes deleting an orphaned handler, without doing it.
    ///
    /// # Arguments
    ///
    /// * `form` - The form.
    /// * `code` - The form's code.
    /// * `orphan` - The handler's name.
    ///
    /// # Returns
    ///
    /// The command to push.
    ///
    /// # Errors
    ///
    /// A [`ResourceError`] if other code uses the handler.
    pub fn delete(form: &FormEntry, code: &str, orphan: &str) -> Result<Self, ResourceError> {
        let names = vec![orphan.to_string()];

        refuse_used(form, &remove_functions(code, &names).0, orphan)?;

        Ok(Self {
            form: form.id,
            description: format!("Delete {orphan}"),
            change: Change::Delete(Removal::new(names)),
        })
    }

    /// Shows the changed code, and everything that follows from which widgets have handlers.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn show(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        view::load(state, ui);
        placement::finish(state, ui);
    }
}

/// Refuses a change after which code would still use a function that is gone.
///
/// # Arguments
///
/// * `form` - The form.
/// * `after` - The form's code after the change.
/// * `name` - The function.
///
/// # Returns
///
/// `Ok(())` if nothing uses it.
///
/// # Errors
///
/// A [`ResourceError`] saying what uses it.
fn refuse_used(form: &FormEntry, after: &str, name: &str) -> Result<(), ResourceError> {
    match first_use(after, &[name.to_string()]) {
        Some(_) => Err(ResourceError(format!(
            "Other code in {}.rs uses {name}: change that first",
            form_module(&form.name)
        ))),
        None => Ok(()),
    }
}

impl UndoCommand<ChassisState> for HandlerEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `Delete on_ok_button_clicked`.
    fn description(&self) -> String {
        self.description.clone()
    }

    /// Makes the change.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        if let Change::Reattach { from, to } = &self.change {
            event_breakpoints::rename(state, self.form, &[(from, to)]);
        }

        let change = &mut self.change;

        change_code(state, self.form, |code| match change {
            Change::Reattach { from, to } => rename_functions(code, &[(&*from, &*to)]),
            Change::Delete(removal) => removal.take(code).0,
        });
        Self::show(state, ui);
    }

    /// Takes the change back.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        if let Change::Reattach { from, to } = &self.change {
            event_breakpoints::rename(state, self.form, &[(to, from)]);
        }

        let change = &self.change;

        change_code(state, self.form, |code| match change {
            Change::Reattach { from, to } => rename_functions(code, &[(to, from)]),
            Change::Delete(removal) => removal.put_back(code),
        });
        Self::show(state, ui);
    }
}
