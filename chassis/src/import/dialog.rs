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

//! # The Import Form dialog
//!
//! **File ▸ Import Form…** asks for a file, then shows the form as it will be, built with real
//! widgets, and the [report](super::report) beside it.  A line chosen in the report is shown in
//! full below, and the preview turns to its form.  **Import** (or Return) adds the forms and
//! their handlers as one undo step and opens the first.  A file that cannot be read is a
//! message, and nothing changes.
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title    Text        "Import form"
//!    ├── Frame
//!    │    └── preview  Container   the form; it takes no clicks or keys, and scrolls
//!    ├── report   ListView    what came across, what changed, and what is not supported
//!    ├── message  Text        the totals, or the chosen line in full
//!    ├── import   Button      Import  (Return)
//!    └── cancel   Button      Cancel  (Escape)
//! ```

use std::path::Path;

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::event::EventMask;
use pushrod::form::loader;
use pushrod::geometry::{Rect, point, size};
use pushrod::paint::Wrap;
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::alert::{AlertExt, AlertKind};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::container::Container;
use pushrod_widgets::file_chooser::{FileChooserExt, FileChooserMode};
use pushrod_widgets::frame::Frame;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text::Text;

use super::matching::{self, Imported, NewForm, Table};
use super::model::ImportedForm;
use super::{ImportError, file_filter, read_file};
use crate::app::{self, ChassisState};
use crate::code::view;
use crate::editors::import::shown_name;
use crate::inspector::events::set_items;
use crate::name_prompt::add_behavior;
use crate::project::resources::ResourceKind;
use crate::resource_commands::{self, ResourceEdit};

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 860;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 480;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The top edge of the preview and the report, in pixels.
const TOP: i32 = 40;

/// The size of the preview, in pixels.
const PREVIEW: (u32, u32) = (420, 352);

/// The size of the report, in pixels.
const REPORT: (u32, u32) = (392, 352);

/// The size of each button, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// The title of the message about a file that was not imported.
pub const FAILED: &str = "The form could not be imported";

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The container the preview scrolls in.
    pub preview: WidgetId,
    /// The report.
    pub report: WidgetId,
    /// The message under them.
    pub message: WidgetId,
    /// The Import button.
    pub import: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// The import the dialog shows.
#[derive(Debug, Clone)]
pub struct Pending {
    /// The file's name.
    source: String,
    /// What the reader's names become.
    table: &'static Table,
    /// The forms as read, to import once **Import** is chosen.
    forms: Vec<ImportedForm>,
    /// What importing them gives.
    imported: Imported,
    /// The form the preview shows, as an index, and its root widget.
    shown: Option<(usize, WidgetId)>,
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
    text.set_wrap(Wrap::Word);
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
pub fn build<S: 'static>(engine: &mut Engine<S>) -> ImportIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let line = DIALOG_W - 2 * INSET as u32;

    add_text(engine, root, "Import form", Rect::new(INSET, 12, line, 20));

    let message = add_text(engine, root, "", Rect::new(INSET, 398, line, 36));
    let y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    let face = |x: i32| Rect::new(x, y, BUTTON.0, BUTTON.1);
    let mut add_button = |label: &str, bounds: Rect| {
        let button = Button::new(label)
            .at(bounds.x, bounds.y)
            .size(bounds.w, bounds.h);

        engine.add_child_widget(root, button)
    };
    // Import is the default button: its ring reaches outside its face.
    let import = add_button(
        "Import",
        default_button_bounds(face(DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8)),
    );
    let cancel = add_button("Cancel", face(DIALOG_W as i32 - INSET - BUTTON.0 as i32));

    // The form's edges show against the frame's gray.
    let mut frame = Frame::new().at(INSET, TOP).size(PREVIEW.0, PREVIEW.1);

    frame.set_color(app::SHELL_COLOR);

    let frame = engine.add_child_widget(root, frame);
    let preview = engine.add_child_widget(
        frame,
        Container::new(point(1, 1), size(PREVIEW.0 - 2, PREVIEW.1 - 2), size(1, 1)),
    );
    let report = engine.add_child_widget(
        root,
        ListView::new(VecModel::default())
            .at(DIALOG_W as i32 - INSET - REPORT.0 as i32, TOP)
            .size(REPORT.0, REPORT.1),
    );

    add_behavior(
        engine.widgets(),
        import,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    ImportIds {
        root,
        preview,
        report,
        message,
        import,
        cancel,
    }
}

/// Asks for a file to import, then shows it in the dialog.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn choose(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if state.resources.is_none() || ui.widgets().top_modal().is_some() {
        return;
    }

    let chooser = ui.file_chooser(
        FileChooserMode::Open,
        state.folder.clone(),
        &file_filter(),
        |state: &mut ChassisState, ui, path| {
            if let Some(path) = path {
                open(state, ui, &path);
            }
        },
    );

    app::float(ui, chooser.id());
}

/// Converts forms with the project's resources and code as they are now.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `table` - What the reader's names become.
/// * `forms` - The forms.
///
/// # Returns
///
/// The result.
///
/// # Errors
///
/// The errors of [`matching::convert`], and one when no project is open.
fn convert(
    state: &ChassisState,
    table: &'static Table,
    forms: &[ImportedForm],
) -> Result<Imported, ImportError> {
    let file = state
        .resources
        .as_ref()
        .ok_or_else(|| ImportError("no project is open".to_string()))?;

    matching::convert(file, &app::registry(), table, forms, &|id, name| {
        view::code_of(state, id, name).map_err(|e| e.to_string())
    })
}

/// Says that a file was not imported, in an alert and in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `error` - Why.
fn fail(state: &mut ChassisState, ui: &mut Ui<ChassisState>, error: &ImportError) {
    state.message = format!("{FAILED}: {error}");
    app::refresh_status(ui.widgets(), state);

    let alert = ui.alert(
        AlertKind::Error,
        FAILED,
        &error.to_string(),
        &["OK"],
        0,
        |_, _, _| {},
    );

    app::float(ui, alert.id());
}

/// Reads a file and opens the dialog with its forms, or says why it cannot.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `path` - The file.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>, path: &Path) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let source = shown_name(path);
    let read = read_file(path).and_then(|(reader, forms)| {
        let table = reader.table();
        let imported =
            convert(state, table, &forms).map_err(|e| ImportError(format!("{source}: {e}")))?;

        Ok((table, forms, imported))
    });
    let (table, forms, imported) = match read {
        Ok(read) => read,
        Err(error) => return fail(state, ui, &error),
    };
    let ids = state.ids.import;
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

    let rows = imported.report.rows().into_iter().map(|(text, _)| text);

    set_items(ui.widgets(), ids.report, rows.collect());

    if let Some(list) = ui.widgets().get_as_mut::<ListView>(ids.report) {
        list.clear_selection();
        list.scroll_to_row(0);
    }

    state.import = Some(Pending {
        source,
        table,
        forms,
        imported,
        shown: None,
    });

    if let Err(error) = show_form(state, ui.widgets(), 0) {
        close(state, ui.widgets());
        return fail(state, ui, &error);
    }

    show_line(state, ui.widgets());

    let _ = ui.open_modal(ids.root, move |state: &mut ChassisState, ui, by| {
        let pending = close(state, ui.widgets());

        if by == ids.import
            && let Some(pending) = pending
        {
            import(state, ui, &pending);
        }
    });
}

/// Takes the preview away and forgets the import.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
///
/// # Returns
///
/// What the dialog showed.
fn close(state: &mut ChassisState, cache: &mut WidgetCache) -> Option<Pending> {
    let pending = state.import.take();

    if let Some((_, root)) = pending.as_ref().and_then(|p| p.shown) {
        let _ = cache.remove(root);
    }

    pending
}

/// Shows one of the forms in the preview.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `index` - The form's index.
///
/// # Returns
///
/// `Ok(())` once it is shown, or was already.
///
/// # Errors
///
/// An [`ImportError`] if its widgets cannot be built.
fn show_form(
    state: &mut ChassisState,
    cache: &mut WidgetCache,
    index: usize,
) -> Result<(), ImportError> {
    let preview = state.ids.import.preview;
    let Some(pending) = state.import.as_mut() else {
        return Ok(());
    };

    if pending.shown.is_some_and(|(shown, _)| shown == index) {
        return Ok(());
    }

    let Some(form) = pending.imported.forms.get(index) else {
        return Ok(());
    };
    let Some(content) = cache.get_as::<Container>(preview).map(Container::content) else {
        return Ok(());
    };
    let file = &pending.imported.file;
    let handle = loader::load(cache, &app::registry_for(file), content, file, &form.name)
        .map_err(|e| ImportError(format!("{}: {e}", pending.source)))?;
    let root = handle.root();

    if let Some((_, old)) = pending.shown.replace((index, root)) {
        let _ = cache.remove(old);
    }

    // It is a picture: its widgets take no clicks, no keys, and no focus, and its buttons do
    // not answer the dialog.  What is hidden stays so, as the pages behind the first one.
    let mut inside = vec![root];

    while let Some(id) = inside.pop() {
        inside.extend_from_slice(cache.children_of(id));
        cache.set_event_mask(id, EventMask::NONE);

        if let Some(widget) = cache.get_mut(id) {
            let hidden = widget.is_hidden();

            widget.set_behavior(Behavior::empty());
            widget.set_hidden(hidden);
        }
    }

    let extent = cache.get_mut(root).map(|form| {
        // White shows the edges of a form with no color of its own.
        if form.get_color().a == 0 {
            form.set_color(Color::WHITE);
        }

        form.get_size()
    });

    if let Some(extent) = extent
        && let Some(container) = cache.get_as_mut::<Container>(preview)
    {
        container.set_content_size(extent);
        container.scroll_to(point(0, 0));
    }

    Ok(())
}

/// Shows the chosen line of the report in full, and its form; with none chosen, the totals.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
fn show_line(state: &mut ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.import;
    let row = cache
        .get_as::<ListView>(ids.report)
        .and_then(|list| list.selected_rows().first().copied());
    let Some(pending) = &state.import else {
        return;
    };
    let report = &pending.imported.report;
    let entry = row
        .and_then(|row| report.rows().into_iter().nth(row))
        .and_then(|(_, entry)| entry.cloned());
    let text = match &entry {
        Some(entry) => entry.text.clone(),
        None => format!("{}: {}", pending.source, report.summary()),
    };

    if let Some(message) = cache.get_as_mut::<Text>(ids.message) {
        message.set_text(text);
    }

    if let Some(entry) = entry
        && let Err(error) = show_form(state, cache, entry.form)
        && let Some(message) = cache.get_as_mut::<Text>(ids.message)
    {
        message.set_text(error.to_string());
    }
}

/// Adding imported forms with their handler code: undoing takes both back, so a later form that
/// gets the same ID does not get the code.
struct ImportEdit {
    /// The change to the resource file.
    edit: ResourceEdit,
    /// The new forms, each with its unsaved code.
    forms: Vec<NewForm>,
}

impl UndoCommand<ChassisState> for ImportEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> String {
        self.edit.description()
    }

    /// Adds the forms and their code.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for form in &self.forms {
            if let Some(code) = &form.code {
                view::replace_code(state, form.id, &form.name, code.clone());
            }
        }

        self.edit.apply(state, ui);
    }

    /// Takes the forms and their code away, remembering the code as it is now.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        self.edit.revert(state, ui);

        for form in &mut self.forms {
            form.code = view::forget(state, form.id);
        }
    }
}

/// Imports the forms the dialog showed, as one undo step, and opens the first.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `pending` - What the dialog showed.
fn import(state: &mut ChassisState, ui: &mut Ui<ChassisState>, pending: &Pending) {
    // Converted again: the assistant may have changed the project while the dialog was open.
    let imported = match convert(state, pending.table, &pending.forms) {
        Ok(imported) => imported,
        Err(error) => return fail(state, ui, &error),
    };
    let Some(before) = state.resources.clone() else {
        return;
    };
    let Some(first) = imported.forms.first().map(|form| form.name.clone()) else {
        return;
    };
    let edit = ImportEdit {
        edit: ResourceEdit {
            description: format!("Import {}", pending.source),
            before,
            after: imported.file,
            select: Some((ResourceKind::Forms, first.clone())),
            selected_before: state.drawer_selection.clone(),
        },
        forms: imported.forms,
    };

    state.message.clear();
    ui.push_command(edit, state);
    resource_commands::sync_history(state, ui);
    app::open_resource(state, ui, ResourceKind::Forms, &first);
    state.message = format!(
        "Imported {first}: {}.  Form ▸ Suggest a Layout puts it in rows and columns",
        imported.report.summary()
    );
    app::refresh_status(ui.widgets(), state);
}

/// Connects the report.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ImportIds) {
    engine.on_selection_change(ids.report, |state: &mut ChassisState, ui| {
        show_line(state, ui.widgets());
    });
}
