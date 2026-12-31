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

//! # Names and IDs
//!
//! A widget's name becomes Rust identifiers: `OkButton` is the constant `OK_BUTTON` in the
//! generated IDs and `on_ok_button_clicked` in the form's handler file.  The inspector's **name**
//! row only takes names that keep the project building, and renaming a widget renames all of
//! them.
//!
//! * **UpperCamelCase.**  A capital letter, then letters and digits ([`check_name`]).
//! * **Unique on the form**, also as a constant: `OkButton` and `OK_BUTTON` are the same one.
//! * **No handler twice.**  A name is refused when the handler file already has a function where
//!   one of the renamed handlers would go.
//! * **A refused name changes nothing**, and the status bar says why.
//! * **One undo step** ([`RenameWidget`]) renames the ID symbol in the resource file, the widget
//!   on the surface, and the widget's handlers in the form's code.  Only the bytes of each
//!   handler's name change, never a function's body: if the code still uses an old name, the
//!   status bar says where.  Save writes the constants and the wiring.
//! * **Bindings follow.**  The property bindings Chassis wrote name the new constant
//!   ([`bindings::rename`]); a binding line changed by hand keeps the old one, so the status bar
//!   says where and the build stops.
//! * **Common actions follow.**  The handlers Chassis wrote in the Events tab name the new
//!   widget ([`behaviors::rename_widget`]); a handler changed by hand keeps the old name.
//! * **The numeric ID never changes.**  The inspector's details line shows it.
//!
//! ```mermaid
//! flowchart LR
//!     typed[Typed name] --> check{check_name}
//!     check -->|refused| why[Marked; the status bar says why]
//!     check -->|ok| plan{RenameWidget::new}
//!     plan -->|refused| why
//!     plan -->|ok| undo[Undo stack]
//!     undo --> symbol[ID symbol]
//!     undo --> code[Handlers in the form's code]
//!     symbol --> save[Save: constants and wiring]
//!     code --> save
//! ```

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use pushrod::engine::Ui;
use pushrod::form::codegen::constant_name;
use pushrod::form::{FormEntry, FormFile, SymbolKind};
use pushrod::registry::PropertyValue;
use pushrod::undo::Command as UndoCommand;
use pushrod_extra_widgets::property_grid::CustomEditor;

use crate::app::{self, ChassisState};
use crate::code::view;
use crate::codegen::wiring::{Wiring, handler_names};
use crate::designer::history::subtree;
use crate::designer::placement;
use crate::designer::selection;
use crate::inspector::grid::Snapshot;
use crate::inspector::{behaviors, bindings};
use crate::project::form_module;
use crate::project::handlers::{first_use, scan_functions};
use crate::project::resources::ResourceError;
use crate::resource_commands;

/// The kind name of the name editor, registered on the grid.
pub const NAME_EDITOR: &str = "chassis.name";

/// Returns an object's ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// Its name, such as `OkButton`; `None` when it has none.
fn symbol(file: &FormFile, object: u32) -> Option<&str> {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map(|s| s.name.as_str())
}

/// Lists the names of a form's other widgets, which a widget cannot be given.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
/// * `object` - The widget being named.
///
/// # Returns
///
/// The names, in the form's order.
pub fn taken(file: &FormFile, root: u32, object: u32) -> Vec<String> {
    subtree(file, root)
        .into_iter()
        .filter(|&other| other != object)
        .filter_map(|other| symbol(file, other).map(str::to_string))
        .collect()
}

/// Checks a widget's new name: UpperCamelCase, and not the name or the constant of another
/// widget on its form.
///
/// # Arguments
///
/// * `name` - The new name.
/// * `taken` - The names of the form's other widgets.
///
/// # Returns
///
/// `Ok(())` when the name can be used.
///
/// # Errors
///
/// A [`ResourceError`] saying why it cannot.
pub fn check_name(name: &str, taken: &[String]) -> Result<(), ResourceError> {
    let camel = name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric());

    if !camel {
        return Err(ResourceError(format!(
            "`{name}` cannot be a name: use a capital letter, then letters and digits, as in OkButton"
        )));
    }

    let constant = constant_name(name).map_err(|e| ResourceError(e.to_string()))?;

    for other in taken {
        if other == name {
            return Err(ResourceError(format!(
                "Another widget on this form is named {name}"
            )));
        }

        if constant_name(other).is_ok_and(|c| c == constant) {
            return Err(ResourceError(format!(
                "{name} and {other} would both be the constant {constant}"
            )));
        }
    }

    Ok(())
}

/// The grid's editor of the name row ([`NAME_EDITOR`]): text that [`check_name`] accepts.
#[derive(Debug, Clone)]
pub struct NameEditor {
    /// What the grid shows, for the names already taken.
    shared: Rc<RefCell<Snapshot>>,
}

impl NameEditor {
    /// Creates the editor.
    ///
    /// # Arguments
    ///
    /// * `shared` - The grid's snapshot.
    ///
    /// # Returns
    ///
    /// The editor.
    pub fn new(shared: Rc<RefCell<Snapshot>>) -> Self {
        Self { shared }
    }
}

impl CustomEditor for NameEditor {
    /// Shows the name.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The name.
    fn format(&self, value: &PropertyValue) -> String {
        match value {
            PropertyValue::Text(text) => text.clone(),
            other => format!("{other:?}"),
        }
    }

    /// Reads what was typed, without the spaces around it.
    ///
    /// # Arguments
    ///
    /// * `text` - What was typed.
    /// * `current` - The name before the edit, which may always be kept.
    ///
    /// # Returns
    ///
    /// The name, or `None` when it cannot be used.
    fn parse(&self, text: &str, current: &PropertyValue) -> Option<PropertyValue> {
        let value = PropertyValue::Text(text.trim().to_string());

        (value == *current || check_name(text.trim(), &self.shared.borrow().taken).is_ok())
            .then_some(value)
    }
}

/// Lists the names one widget's handlers can have.
///
/// # Arguments
///
/// * `names` - Every widget's, from [`handler_names`].
/// * `object` - The widget.
///
/// # Returns
///
/// Each name with its wiring, in the order of the widget type's events, which a rename keeps.
fn handlers_of(names: &[(u32, String, Wiring)], object: u32) -> Vec<(&String, &Wiring)> {
    names
        .iter()
        .filter(|(number, ..)| *number == object)
        .map(|(_, name, wiring)| (name, wiring))
        .collect()
}

/// Changes an object's ID symbol.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
/// * `name` - Its new name; `None` to leave it without one.
fn set_symbol(file: &mut FormFile, object: u32, name: Option<&str>) {
    let at = file
        .symbols
        .iter()
        .position(|s| s.kind == SymbolKind::Id && s.id == object);

    match (at, name) {
        (Some(at), Some(name)) => file.symbols[at].name = name.to_string(),
        (Some(at), None) => {
            file.symbols.remove(at);
        }
        (None, Some(name)) => file.add_symbol(SymbolKind::Id, object, name),
        (None, None) => {}
    }
}

/// Finds the form an object is on.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The object.
///
/// # Returns
///
/// The form; `None` if the object is on none.
fn form_of(file: &FormFile, object: u32) -> Option<&FormEntry> {
    file.forms
        .iter()
        .find(|form| subtree(file, form.root).contains(&object))
}

/// The undoable renaming of a widget, with its handlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameWidget {
    /// The widget's object number.
    pub object: u32,
    /// Its name before; `None` when it had none.
    pub old: Option<String>,
    /// Its new name.
    pub new: String,
    /// The functions that had one of the new handler names before the rename.  They are the
    /// widget's handlers while it has the new name, and keep their names when that is undone.
    kept: Vec<String>,
}

impl RenameWidget {
    /// Describes a rename, without making it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state: the resource file and the form's code.
    /// * `object` - The widget's object number.
    /// * `name` - Its new name.
    ///
    /// # Returns
    ///
    /// The command to push.
    ///
    /// # Errors
    ///
    /// A [`ResourceError`] saying why the widget cannot have the name: [`check_name`] refuses it,
    /// the handler file already has a function in the way, or it cannot be read or has syntax errors, so its handlers cannot
    /// be found reliably.
    pub fn new(state: &ChassisState, object: u32, name: &str) -> Result<Self, ResourceError> {
        let refuse = |message: String| Err(ResourceError(message));
        let found = state
            .resources
            .as_ref()
            .and_then(|file| form_of(file, object).map(|form| (file.clone(), form.clone())));
        let Some((file, form)) = found else {
            return refuse("The widget is on no form".to_string());
        };

        if form.root == object {
            return refuse("Rename the form in the project drawer".to_string());
        }

        check_name(name, &taken(&file, form.root, object))?;

        let old = symbol(&file, object).map(str::to_string);
        let registry = app::registry();
        let before = handler_names(&file, &registry);
        let mut renamed = file;

        set_symbol(&mut renamed, object, Some(name));

        let after = handler_names(&renamed, &registry);
        let (from, to) = (handlers_of(&before, object), handlers_of(&after, object));

        let module = form_module(&form.name);
        let code = view::code_of(state, form.id, &form.name)
            .map_err(|error| ResourceError(error.to_string()))?;
        let (functions, clean) = scan_functions(&code).unwrap_or_default();

        if !clean && old.is_some() {
            return refuse(format!(
                "Fix the syntax errors in {module}.rs, then rename the widget"
            ));
        }

        let exists = |name: &String| functions.iter().any(|f| f.name == *name);
        let kept: Vec<(&String, &Wiring)> = to
            .iter()
            .copied()
            .filter(|(new, _)| exists(new) && !from.iter().any(|(old, _)| old == new))
            .collect();

        for ((_, wiring), (new, _)) in from.iter().zip(&to).filter(|((old, _), _)| exists(old)) {
            // The same name, or another for the same registration method, which takes only one.
            if let Some((in_the_way, _)) = kept.iter().find(|(name, theirs)| {
                name == new || (!wiring.callback.is_empty() && theirs.callback == wiring.callback)
            }) {
                return refuse(format!(
                    "{module}.rs already has {in_the_way}: rename or remove it first"
                ));
            }
        }

        let kept = kept.into_iter().map(|(name, _)| name.clone()).collect();

        Ok(Self {
            object,
            old,
            new: name.to_string(),
            kept,
        })
    }

    /// Gives the widget one of its names: in the resource file, on the surface, and in its
    /// handlers' names.  If the form's code still uses an old handler name or the old constant,
    /// the status bar says where.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    /// * `forward` - `true` for the new name, `false` for the old one.
    fn switch(&self, state: &mut ChassisState, ui: &mut Ui<ChassisState>, forward: bool) {
        let Some((mut file, form)) = state
            .resources
            .as_ref()
            .and_then(|file| form_of(file, self.object).map(|form| (file.clone(), form.clone())))
        else {
            return;
        };
        let (from, to) = if forward {
            (self.old.as_deref(), Some(self.new.as_str()))
        } else {
            (Some(self.new.as_str()), self.old.as_deref())
        };
        let registry = app::registry();
        let before = handler_names(&file, &registry);

        set_symbol(&mut file, self.object, to);

        let after = handler_names(&file, &registry);
        let renames: Vec<(&String, &String)> = handlers_of(&before, self.object)
            .into_iter()
            .zip(handlers_of(&after, self.object))
            .map(|((old, _), (new, _))| (old, new))
            .filter(|(old, new)| old != new && (forward || !self.kept.contains(old)))
            .collect();

        state.message.clear();

        // `new` has read the file; should it be gone since, there is no handler to rename.
        let code = view::code_of(state, form.id, &form.name).unwrap_or_default();
        let mut renamed = rename_functions(&code, &renames);

        // The property bindings Chassis wrote name the widget's constant too.
        if let (Some(old), Some(new)) = (
            from.and_then(|name| constant_name(name).ok()),
            to.and_then(|name| constant_name(name).ok()),
        ) {
            renamed = bindings::rename(&renamed, &old, &new);
        }

        // So do the common actions Chassis wrote in the Events tab.
        if let (Some(old), Some(new)) = (from, to) {
            renamed = behaviors::rename_widget(&renamed, &form_module(&form.name), old, new);
        }

        crate::debug::event_breakpoints::rename(state, form.id, &renames);

        if renamed != code {
            view::replace_code(state, form.id, &form.name, renamed.clone());
        }

        let mut stale: Vec<String> = renames.iter().map(|(old, _)| (*old).clone()).collect();

        stale.extend(from.and_then(|name| constant_name(name).ok()));

        // A name the widget still has, or that another function has, is not a leftover.
        let functions = scan_functions(&renamed).unwrap_or_default().0;

        stale.retain(|name| {
            !functions.iter().any(|f| f.name == *name)
                && to.and_then(|to| constant_name(to).ok()).as_ref() != Some(name)
        });

        if let Some((name, line)) = first_use(&renamed, &stale) {
            state.message = format!(
                "Line {line} of {}.rs still uses {name}",
                form_module(&form.name)
            );
        }

        state.resources = Some(file);

        if let Some(handle) = state.designer.form_mut()
            && handle.name() == form.name
            && let Some(widget) = handle.remove(self.object)
        {
            handle.insert(self.object, widget, to);

            if let Some(widget) = ui.widgets().get_mut(widget) {
                widget.set_name(to);
            }
        }

        view::load(state, ui);
        placement::finish(state, ui);
    }
}

/// Renames functions in Rust source, changing only the bytes of their names.  A function whose
/// new name another function keeps is left as it is.
///
/// # Arguments
///
/// * `source` - The source text.
/// * `renames` - Each old name with its new one; all are renamed at once, so a new name may be
///   another's old one.
///
/// # Returns
///
/// The new text.
pub fn rename_functions(source: &str, renames: &[(&String, &String)]) -> String {
    let functions = scan_functions(source).unwrap_or_default().0;
    let staying: HashSet<&str> = functions
        .iter()
        .map(|f| f.name.as_str())
        .filter(|name| !renames.iter().any(|(old, _)| old == name))
        .collect();
    let mut text = source.to_string();

    // From the last one back, so the ranges before it stay right.
    for function in functions.iter().rev() {
        if let Some((_, new)) = renames
            .iter()
            .find(|(old, new)| **old == function.name && !staying.contains(new.as_str()))
        {
            text.replace_range(function.name_range.clone(), new);
        }
    }

    text
}

impl UndoCommand<ChassisState> for RenameWidget {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `Rename OkButton to SaveButton`.
    fn description(&self) -> String {
        match &self.old {
            Some(old) => format!("Rename {old} to {}", self.new),
            None => format!("Name {}", self.new),
        }
    }

    /// Gives the widget its new name.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.switch(state, ui, true);
    }

    /// Gives the widget its old name back.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.switch(state, ui, false);
    }
}

/// Renames a widget and its handlers as one undo step.  When the name cannot be used, nothing
/// changes, the inspector shows the old name again, and the status bar says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `object` - The widget's object number.
/// * `name` - Its new name.
///
/// # Returns
///
/// `true` if it was renamed.
pub fn rename(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    object: u32,
    name: &str,
) -> bool {
    match RenameWidget::new(state, object, name) {
        Ok(command) => {
            ui.push_command(command, state);
            resource_commands::sync_history(state, ui);
            true
        }
        Err(reason) => {
            state.message = reason.to_string();

            let summary = selection::current(ui.widgets(), state);

            crate::inspector::refresh(ui.widgets(), state, summary);
            app::refresh_status(ui.widgets(), state);
            false
        }
    }
}
