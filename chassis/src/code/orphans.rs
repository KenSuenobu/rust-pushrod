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

//! # The Orphaned Handlers dialog
//!
//! **Form ▸ Orphaned Handlers…** lists the open form's handlers that no widget has, and reattaches
//! or deletes them (see [`sync`]).  It is built once, hidden, with the window, and opened as a
//! modal dialog when needed:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title      Text       "Orphaned handlers of ContactDialog"
//!    ├── handlers   ListView   on_ok_button_clicked ...
//!    ├── targets    ListView   "SaveButton   Clicked" ...: the events that fit the handler
//!    ├── message    Text       what to do, or why a change was refused
//!    ├── reattach   Button     Reattach  (enabled while an event is selected)
//!    ├── delete     Button     Delete    (enabled while a handler is selected)
//!    └── close      Button     Close     (Return or Escape)
//! ```
//!
//! **Reattach** and **Delete** leave the dialog open, for the next handler.  Each is one undo step.
//!
//! ```mermaid
//! flowchart LR
//!     open[open] --> list[Orphaned handlers]
//!     list -->|select one| events[Events that take the same parameters]
//!     events -->|Reattach| edit[HandlerEdit pushed]
//!     list -->|Delete| edit
//!     edit --> list
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormEntry, FormFile};
use pushrod::geometry::{Rect, point};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use super::sync::{self, HandlerEdit, Target};
use super::view;
use crate::app::{self, ChassisState};
use crate::inspector::events::set_items;
use crate::name_prompt::add_behavior;
use crate::project::form_module;
use crate::project::handlers::scan_functions;
use crate::project::resources::ResourceError;
use crate::resource_commands;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 640;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 360;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width of each list, in pixels.
const LIST_W: u32 = 296;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// What the dialog says when the form has no orphaned handlers.
pub const NONE: &str = "This form has no orphaned handlers.";

/// What the dialog says when no event fits the selected handler.
pub const NO_TARGETS: &str = "No event without a handler takes the same parameters.";

/// What the dialog says when the selected handler can be reattached.
pub const CHOOSE: &str = "Select an event and reattach the handler to it, or delete the handler.";

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrphanDialogIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The title.
    pub title: WidgetId,
    /// The list of orphaned handlers.
    pub handlers: WidgetId,
    /// The list of events the selected handler can be reattached to.
    pub targets: WidgetId,
    /// The message under the lists.
    pub message: WidgetId,
    /// The Reattach button.
    pub reattach: WidgetId,
    /// The Delete button.
    pub delete: WidgetId,
    /// The Close button.
    pub close: WidgetId,
}

/// What the dialog lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrphanDialogState {
    /// The orphaned handlers, one per row.
    pub handlers: Vec<String>,
    /// The events the selected handler can be reattached to, one per row.
    pub targets: Vec<Target>,
}

/// Adds a line of text to the dialog.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - The dialog's panel.
/// * `text` - The text.
/// * `bounds` - Where it goes.
///
/// # Returns
///
/// Its ID.
fn add_text<S: 'static>(
    engine: &mut Engine<S>,
    root: WidgetId,
    text: &str,
    bounds: Rect,
) -> WidgetId {
    let mut text = Text::new(text)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    text.set_color(Color::WHITE);
    engine.add_child_widget(root, text)
}

/// Builds the dialog, hidden, as a child of the window's root.  The caller marks it floating so
/// the window's layout leaves it where [`open`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> OrphanDialogIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let right = DIALOG_W as i32 - INSET - LIST_W as i32;
    let line = DIALOG_W - 2 * INSET as u32;
    let title = add_text(engine, root, "", Rect::new(INSET, 12, line, 20));

    add_text(engine, root, "Handlers", Rect::new(INSET, 40, LIST_W, 20));
    add_text(
        engine,
        root,
        "Reattach to",
        Rect::new(right, 40, LIST_W, 20),
    );

    let mut add_list = |x: i32| {
        let list = ListView::new(VecModel::default())
            .at(x, 62)
            .size(LIST_W, 200);

        engine.add_child_widget(root, list)
    };
    let (handlers, targets) = (add_list(INSET), add_list(right));
    let message = add_text(engine, root, "", Rect::new(INSET, 272, line, 20));
    let y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    let mut add_button = |label: &str, bounds: Rect| {
        let button = Button::new(label)
            .at(bounds.x, bounds.y)
            .size(bounds.w, bounds.h);

        engine.add_child_widget(root, button)
    };
    let face = |x: i32| Rect::new(x, y, BUTTON.0, BUTTON.1);
    let reattach = add_button("Reattach", face(INSET));
    let delete = add_button("Delete", face(INSET + BUTTON.0 as i32 + 8));
    // Close is the default button: its ring reaches outside its face.
    let close = add_button(
        "Close",
        default_button_bounds(face(DIALOG_W as i32 - INSET - BUTTON.0 as i32)),
    );

    add_behavior(
        engine.widgets(),
        close,
        Behavior::DEFAULT_ACTION | Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    OrphanDialogIds {
        root,
        title,
        handlers,
        targets,
        message,
        reattach,
        delete,
        close,
    }
}

/// Returns the open form and its code.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The resource file, the form, and the form's code.
///
/// # Errors
///
/// A [`ResourceError`] if no form is open, its code cannot be read, or the code has syntax errors,
/// so its functions cannot be found reliably.
fn open_form(state: &ChassisState) -> Result<(&FormFile, &FormEntry, String), ResourceError> {
    let (file, form) = state
        .resources
        .as_ref()
        .and_then(|file| Some((file, file.form(state.editor.form()?)?)))
        .ok_or_else(|| ResourceError("No form is open".to_string()))?;
    let code =
        view::code_of(state, form.id, &form.name).map_err(|e| ResourceError(e.to_string()))?;

    if !scan_functions(&code).is_some_and(|(_, clean)| clean) {
        return Err(ResourceError(format!(
            "Fix the syntax errors in {}.rs first",
            form_module(&form.name)
        )));
    }

    Ok((file, form, code))
}

/// Opens the dialog for the open form.  If the form's code cannot be read, the status bar says why
/// instead.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let title = match open_form(state) {
        Ok((_, form, _)) => format!("Orphaned handlers of {}", form.name),
        Err(reason) => {
            state.message = reason.to_string();
            app::refresh_status(ui.widgets(), state);
            return;
        }
    };
    let ids = state.ids.orphans;
    let window = ui
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());

    if let Some(root) = ui.widgets().get_mut(ids.root) {
        root.set_origin(point(
            (window.w.saturating_sub(DIALOG_W) / 2) as i32,
            (window.h.saturating_sub(DIALOG_H) / 3) as i32,
        ));
    }

    set_text(ui.widgets(), ids.title, &title);
    list_handlers(state, ui.widgets());

    // Every change is made, and can be undone, before the dialog closes.
    let _ = ui.open_modal(ids.root, |_: &mut ChassisState, _, _| {});
}

/// Changes a line of the dialog's text.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The text.
/// * `text` - What it says.
fn set_text(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    if let Some(label) = cache.get_as_mut::<Text>(id) {
        label.set_text(text.to_string());
    }
}

/// Returns the row selected in a list.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `list` - The list.
///
/// # Returns
///
/// The row; `None` when none is.
fn selected(cache: &WidgetCache, list: WidgetId) -> Option<usize> {
    cache
        .get_as::<ListView>(list)?
        .selected_rows()
        .first()
        .copied()
}

/// Lists the open form's orphaned handlers and selects the first.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn list_handlers(state: &mut ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.orphans;

    state.orphans.handlers = open_form(state)
        .map(|(file, form, code)| sync::orphans(file, form, &code))
        .unwrap_or_default();
    set_items(cache, ids.handlers, state.orphans.handlers.clone());

    if !state.orphans.handlers.is_empty()
        && let Some(list) = cache.get_as_mut::<ListView>(ids.handlers)
    {
        list.select(0);
    }

    list_targets(state, cache);
}

/// Lists the events the selected handler can be reattached to, and says what can be done.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn list_targets(state: &mut ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.orphans;
    let orphan = selected(cache, ids.handlers).and_then(|row| state.orphans.handlers.get(row));

    state.orphans.targets = match (orphan, open_form(state)) {
        (Some(orphan), Ok((file, form, code))) => sync::targets(file, form, &code, orphan),
        _ => Vec::new(),
    };
    set_items(
        cache,
        ids.targets,
        state
            .orphans
            .targets
            .iter()
            .map(|target| format!("{}   {}", target.widget, target.event))
            .collect(),
    );

    let message = if state.orphans.handlers.is_empty() {
        NONE
    } else if state.orphans.targets.is_empty() {
        NO_TARGETS
    } else {
        CHOOSE
    };

    set_text(cache, ids.message, message);
    enable_buttons(state, cache);
}

/// Enables **Reattach** while an event is selected, and **Delete** while a handler is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn enable_buttons(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.orphans;

    for (button, list) in [(ids.reattach, ids.targets), (ids.delete, ids.handlers)] {
        let enabled = selected(cache, list).is_some();

        if let Some(button) = cache.get_mut(button) {
            button.set_enabled(enabled);
        }
    }
}

/// Reattaches or deletes the selected handler, then lists those left.  If it cannot, the dialog
/// says why.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `delete` - `true` to delete it, `false` to reattach it to the selected event.
fn change(state: &mut ChassisState, ui: &mut Ui<ChassisState>, delete: bool) {
    let ids = state.ids.orphans;
    let Some(orphan) = selected(ui.widgets(), ids.handlers)
        .and_then(|row| state.orphans.handlers.get(row).cloned())
    else {
        return;
    };
    let target =
        selected(ui.widgets(), ids.targets).and_then(|row| state.orphans.targets.get(row).cloned());
    let edit = open_form(state).and_then(|(_, form, code)| match target {
        _ if delete => HandlerEdit::delete(form, &code, &orphan),
        Some(target) => HandlerEdit::reattach(form, &code, &orphan, &target),
        None => Err(ResourceError(CHOOSE.to_string())),
    });

    match edit {
        Ok(edit) => {
            state.message.clear();
            ui.push_command(edit, state);
            resource_commands::sync_history(state, ui);
            list_handlers(state, ui.widgets());
        }
        Err(reason) => set_text(ui.widgets(), ids.message, &reason.to_string()),
    }
}

/// Connects the dialog's lists and buttons.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: OrphanDialogIds) {
    engine.on_selection_change(ids.handlers, |state: &mut ChassisState, ui| {
        list_targets(state, ui.widgets());
    });
    engine.on_selection_change(ids.targets, |state: &mut ChassisState, ui| {
        enable_buttons(state, ui.widgets());
    });
    engine.on_click(ids.reattach, |state: &mut ChassisState, ui| {
        change(state, ui, false);
    });
    engine.on_click(ids.delete, |state: &mut ChassisState, ui| {
        change(state, ui, true);
    });
}
