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

//! # The New Form from Struct dialog
//!
//! Lists the project's structs; choosing one shows the fields its form would have and the
//! members it would skip.  **Create** (or Return, or a double-click on a struct) makes the form (see [`from_struct`]),
//! as one undo step, and opens it.
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title    Text       "New form from struct"
//!    ├── list     ListView   the structs, by name and path; Return or a double-click creates
//!    ├── preview  ListView   the fields, then the members skipped
//!    ├── message  Text       what Create does, or why it cannot
//!    ├── create   Button     Create  (Return)
//!    └── cancel   Button     Cancel  (Escape)
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::geometry::{Rect, point};
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use super::from_struct::{self, MemberKind, StructInfo};
use crate::app::{self, ChassisState};
use crate::inspector::events::set_items;
use crate::name_prompt::add_behavior;
use crate::project::resources::ResourceKind;
use crate::resource_commands::{self, ResourceEdit};

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 720;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 400;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The width of the list of structs, in pixels.
const LIST_W: u32 = 250;

/// The height of both lists, in pixels.
const LIST_H: u32 = 272;

/// The left edge of the preview, in pixels.
const PREVIEW_X: i32 = INSET + LIST_W as i32 + 16;

/// The width of the preview, in pixels.
const PREVIEW_W: u32 = DIALOG_W - PREVIEW_X as u32 - INSET as u32;

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// What the dialog says when the project has no struct to make a form from.
pub const NO_STRUCTS: &str = "No struct with named fields was found in src.";

/// What the dialog says when the chosen struct has no member a form can edit.
pub const NO_FIELDS: &str = "This struct has no member a form can edit.";

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FromStructIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The list of structs.
    pub list: WidgetId,
    /// The fields of the chosen struct, and the members skipped.
    pub preview: WidgetId,
    /// The message under the lists.
    pub message: WidgetId,
    /// The Create button.
    pub create: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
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

/// Builds the dialog, hidden.  The caller marks it floating so the window's layout leaves it
/// where [`open`] puts it.
///
/// # Arguments
///
/// * `engine` - The engine.
///
/// # Returns
///
/// The dialog's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>) -> FromStructIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = DIALOG_W - 2 * INSET as u32;

    add_text(
        engine,
        root,
        "New form from struct",
        Rect::new(INSET, 12, line, 20),
    );

    let y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    let message = add_text(engine, root, "", Rect::new(INSET, 320, line, 20));
    let face = |x: i32| Rect::new(x, y, BUTTON.0, BUTTON.1);
    let mut add_button = |label: &str, bounds: Rect| {
        let button = Button::new(label)
            .at(bounds.x, bounds.y)
            .size(bounds.w, bounds.h);

        engine.add_child_widget(root, button)
    };
    // Create is the default button: its ring reaches outside its face.
    let create = add_button(
        "Create",
        default_button_bounds(face(DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8)),
    );
    let cancel = add_button("Cancel", face(DIALOG_W as i32 - INSET - BUTTON.0 as i32));

    let list = engine.add_child_widget(
        root,
        ListView::new(VecModel::default())
            .at(INSET, 40)
            .size(LIST_W, LIST_H),
    );
    let preview = engine.add_child_widget(
        root,
        ListView::new(VecModel::default())
            .at(PREVIEW_X, 40)
            .size(PREVIEW_W, LIST_H),
    );
    add_behavior(
        engine.widgets(),
        create,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    // The list has the keyboard and keeps Return for itself, so activating a struct (Return or
    // a double-click) makes its form too.
    add_behavior(engine.widgets(), list, Behavior::DISMISSES_DIALOG);

    FromStructIds {
        root,
        list,
        preview,
        message,
        create,
        cancel,
    }
}

/// Returns what the preview shows for a struct.
///
/// # Arguments
///
/// * `info` - The struct.
///
/// # Returns
///
/// One line per field, then one per member skipped.
pub fn preview_lines(info: &StructInfo) -> Vec<String> {
    let fields = info.members.iter().map(|member| {
        let field = match member.kind {
            MemberKind::Text => "text field",
            MemberKind::Integer { .. } => "whole number field",
            MemberKind::Number => "number field",
            MemberKind::Bool => "check box",
        };

        format!("{}: {field}", member.label)
    });
    let skipped = info
        .skipped
        .iter()
        .map(|s| format!("Skipped {} ({}): {}", s.name, s.type_name, s.reason));

    fields.chain(skipped).collect()
}

/// Returns the struct selected in the list.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// The struct; `None` when no row is selected.
pub fn selected<'a>(state: &'a ChassisState, cache: &WidgetCache) -> Option<&'a StructInfo> {
    let row = *cache
        .get_as::<ListView>(state.ids.from_struct.list)?
        .selected_rows()
        .first()?;

    state.structs.get(row)
}

/// Shows the selected struct's fields and skipped members, and enables **Create** when it has a
/// field.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_struct(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.from_struct;
    let info = selected(state, cache);
    let lines = info.map(preview_lines).unwrap_or_default();
    let ready = info.is_some_and(|i| !i.members.is_empty());
    let message = match info {
        None => NO_STRUCTS.to_string(),
        Some(info) if info.members.is_empty() => NO_FIELDS.to_string(),
        Some(info) => format!("Create adds a form bound to {}.", info.path),
    };

    set_items(cache, ids.preview, lines);

    if let Some(text) = cache.get_as_mut::<Text>(ids.message) {
        text.set_text(message);
    }

    if let Some(button) = cache.get_mut(ids.create) {
        button.set_enabled(ready);
    }
}

/// Opens the dialog with the structs the project has now.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let Some(project) = &state.project else {
        return;
    };

    state.structs = from_struct::scan(project.storage().as_ref(), &project.package().name);

    let ids = state.ids.from_struct;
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

    set_items(
        ui.widgets(),
        ids.list,
        state
            .structs
            .iter()
            .map(|s| format!("{} ({})", s.name, s.path))
            .collect(),
    );

    if let Some(list) = ui.widgets().get_as_mut::<ListView>(ids.list) {
        if state.structs.is_empty() {
            list.clear_selection();
        } else {
            list.select(0);
            list.scroll_to_row(0);
        }
    }

    show_struct(state, ui.widgets());

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        if by == ids.create || by == ids.list {
            create(state, ui);
        }
    });
}

/// Adding a form made from a struct, together with its binding: undoing takes both back, so a
/// later form that gets the same ID is not bound.
struct BoundForm {
    /// The change to the resource file.
    edit: ResourceEdit,
    /// The new form's ID.
    form: u32,
    /// The struct's path.
    path: String,
}

impl UndoCommand<ChassisState> for BoundForm {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> String {
        self.edit.description()
    }

    /// Binds the form and adds it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        if let Some(project) = state.project.as_mut() {
            project.bind(self.form, &self.path);
        }

        self.edit.apply(state, ui);
    }

    /// Takes the form and its binding away.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.edit.revert(state, ui);

        if let Some(project) = state.project.as_mut() {
            project.unbind(self.form);
        }
    }
}

/// Makes the form of the selected struct, as one undo step, binds it, and opens it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn create(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(info) = selected(state, ui.widgets()).cloned() else {
        return;
    };
    let Some(mut file) = state.resources.clone() else {
        return;
    };

    match from_struct::add_form(&mut file, &info) {
        Ok((name, id)) => {
            let Some(before) = state.resources.clone() else {
                return;
            };
            let edit = BoundForm {
                edit: ResourceEdit {
                    description: format!("New form from {}", info.name),
                    before,
                    after: file,
                    select: Some((ResourceKind::Forms, name.clone())),
                    selected_before: state.drawer_selection.clone(),
                },
                form: id,
                path: info.path,
            };

            state.message.clear();
            ui.push_command(edit, state);
            resource_commands::sync_history(state, ui);
            app::open_resource(state, ui, ResourceKind::Forms, &name);
        }
        Err(error) => {
            state.message = error.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Connects the dialog's list.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: FromStructIds) {
    engine.on_selection_change(ids.list, |state: &mut ChassisState, ui| {
        show_struct(state, ui.widgets());
    });
}
