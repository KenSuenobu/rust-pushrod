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

//! # Apply to form
//!
//! Copies the values changed in the running application into the form file, as if they had been
//! typed in the designer's inspector: the form opens in the Designer with the widget selected,
//! and one **Undo** takes all of them back.
//!
//! The widget is found by its name, which the form file gives it.  A value the designer can't
//! set, such as the position of a widget a layout places, is not copied; the status bar says so.

use pushrod::engine::Ui;
use pushrod::form::{FormEntry, SymbolKind};
use pushrod::undo::Command as UndoCommand;

use super::protocol::Target;
use super::{say, show};
use crate::app::ChassisState;
use crate::designer::history::subtree;
use crate::designer::selection;
use crate::editors::references::widget_name;
use crate::inspector::grid::InspectorEdit;
use crate::resource_commands;
use crate::search;
use pushrod_extra_widgets::property_grid::PropertySource;

/// Finds the selected widget in the form file.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The form's name and the object's number.  When several forms have a widget of the name, the
/// form whose own name is around the widget in the application, then the open form, then the
/// first.  `None` for a widget no form names, or when another project is open.
pub(super) fn object_of(state: &ChassisState) -> Option<(String, u32)> {
    let live = &state.live;
    let target = live.selected()?;
    let name = live.node(target)?.name.as_deref()?;

    if state.project.as_ref()?.root() != live.app()?.root {
        return None;
    }

    let file = state.resources.as_ref()?;
    let mut around = Vec::new();
    let mut at = Some(target);

    while let Some(node) = at.and_then(|target| live.node(target)) {
        around.extend(node.name.as_deref());
        at = node.parent.map(|widget| Target { widget, ..target });
    }

    let rank = |form: &FormEntry| {
        if around.contains(&form.name.as_str())
            || around.contains(&widget_name(file, form.root).as_str())
        {
            0
        } else if state.editor.form() == Some(form.name.as_str()) {
            1
        } else {
            2
        }
    };

    file.symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Id && symbol.name == name)
        .filter_map(|symbol| {
            let form = file
                .forms
                .iter()
                .find(|form| subtree(file, form.root).contains(&symbol.id))?;

            Some((rank(form), form.name.clone(), symbol.id))
        })
        .min_by_key(|&(rank, ..)| rank)
        .map(|(_, form, object)| (form, object))
}

/// The undoable copy of a widget's live values into the form file.
#[derive(Debug, Clone, PartialEq)]
struct ApplyLive {
    /// The widget's name.
    widget: String,
    /// One change per value; each starts from the file the one before it leaves.
    edits: Vec<InspectorEdit>,
}

impl UndoCommand<ChassisState> for ApplyLive {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description, such as `live values on OkButton`.
    fn description(&self) -> String {
        format!("live values on {}", self.widget)
    }

    /// Copies the values.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for edit in &mut self.edits {
            edit.apply(state, ui);
        }
    }

    /// Takes them back.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for edit in self.edits.iter_mut().rev() {
            edit.revert(state, ui);
        }
    }
}

/// Runs **Apply to form**: opens the selected widget's form, copies the values changed in the
/// running application into it as one undo step, and says in the status bar what was copied and
/// what could not be.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn apply(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let edits = state.live.values.edits();
    let Some((form, object)) = object_of(state).filter(|_| !edits.is_empty()) else {
        return;
    };

    if !search::go_to_widget(state, ui, &form, Some(object)) {
        return;
    }

    // The designer's grid now, not at the next event, so its rows are this widget's.
    selection::follow(state, ui);

    let rows = state.properties.source().properties(ui.widgets());
    let Some(mut after) = state.resources.clone() else {
        return;
    };
    let (mut commands, mut copied, mut left) = (Vec::new(), Vec::new(), Vec::new());

    for (name, value) in edits {
        let row = rows.iter().find(|row| row.name == name && !row.read_only);
        let edit = match row {
            // The form has the value already.
            Some(row) if row.value == value => {
                copied.push(name);
                continue;
            }
            Some(row) => InspectorEdit::with_file(state, after.clone(), &name, &row.value, &value),
            None => None,
        };

        match edit {
            Some(edit) => {
                after = edit.after.clone();
                commands.push(edit);
                copied.push(name);
            }
            None => left.push(name),
        }
    }

    let widget = state.properties.snapshot().name;

    if !commands.is_empty() {
        ui.push_command(
            ApplyLive {
                widget: widget.clone(),
                edits: commands,
            },
            state,
        );
        resource_commands::sync_history(state, ui);
    }

    state.live.values.applied(&copied);
    super::inspector::refresh(ui.widgets(), state);
    show(ui.widgets(), state);

    let copied = match copied.as_slice() {
        [] => format!("Nothing was applied to {widget}"),
        names => format!("Applied {} to {widget}", names.join(", ")),
    };

    say(
        state,
        ui,
        match left.as_slice() {
            [] => copied,
            names => format!("{copied}; the form can't set {}", names.join(", ")),
        },
    );
}
