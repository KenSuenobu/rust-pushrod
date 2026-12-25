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

//! # Form preview
//!
//! **Form ▸ Preview** (**Ctrl+R**, Cmd+R on macOS) opens the open form in a window of its own,
//! with live widgets: buttons press, fields take text, and the Tab key moves the focus in the
//! form's tab order.  The form's handlers don't run, so a form can be tried without building
//! the project.  Closing the preview window returns to the designer.
//!
//! ```mermaid
//! flowchart LR
//!     key[Ctrl+R] --> build[build: load the form into a new engine]
//!     file[Resource file, as edited] --> build
//!     build --> window[Preview window, a dialog of Chassis]
//!     window --> live[Live widgets, no handlers]
//!     window --> resize[Resizing moves anchored widgets]
//!     window -->|closed| designer[Back to the designer]
//! ```
//!
//! * **Built like the running form.**  The form is loaded by Pushrod's form loader with every
//!   Pushrod widget registered ([`app::registry`]), into a window of the form's size, and a
//!   form with no color of its own gets the light gray it is designed on, as in the generated
//!   `main.rs`.  The handlers are not wired, so no event reaches the project's code.
//! * **Sample data.**  List and table views fill from their sample-data files, as on the design
//!   surface ([`sample_data`]).
//! * **Resizable.**  The preview window can be resized.  The form fills it, so its widgets
//!   follow their anchors and layouts as the window grows and shrinks.
//! * **A dialog of Chassis.**  While the preview is open the Chassis window takes no input, and
//!   the preview closes with it.
//! * **The form as it is now.**  Unsaved changes are previewed; nothing is saved first.

use std::path::Path;

use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::form::FormFile;
use pushrod::form::loader::FormHandle;
use pushrod::geometry::{Size, point};
use pushrod::input::Key;
use pushrod::layout::Anchors;
use pushrod::window::{WindowId, WindowOptions};

use crate::app::{self, ChassisState};
use crate::designer::sample_data;
use crate::designer::surface::FORM_BACKGROUND;

/// The key that, with the command modifier (Ctrl, or Cmd on macOS), opens the preview.
pub const PREVIEW_KEY: Key = Key::Char('r');

/// The frame rate the preview window runs at, as the generated application does.
pub const PREVIEW_FPS: u32 = 30;

/// The edges the form keeps to the preview window, so it fills the window as it is resized.
pub const FILL_WINDOW: Anchors = Anchors::LEFT
    .union(Anchors::RIGHT)
    .union(Anchors::TOP)
    .union(Anchors::BOTTOM);

/// A form loaded into an engine of its own, ready to open as the preview window.
#[derive(Debug)]
pub struct Preview {
    /// The preview window's engine, holding the form's widgets and no handlers.
    pub engine: Engine<ChassisState>,
    /// How the window opens: titled [`title`], the form's size, resizable.
    pub options: WindowOptions,
    /// The form's widgets in the preview engine.
    pub form: FormHandle,
}

/// Returns the title of the preview window of a form.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The title, such as `Preview: ContactDialog`.
pub fn title(form: &str) -> String {
    format!("Preview: {form}")
}

/// Returns the status bar's message while a form is previewed.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// The message, saying that handlers don't run.
pub fn message(form: &str) -> String {
    format!("Previewing {form}: handlers don't run; close the preview to return")
}

/// Returns the size a form's window opens at: its root's stored size, as the generated
/// application uses.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form's name.
///
/// # Returns
///
/// The size, at least 1 by 1; 1 by 1 when the file holds no such form.
pub fn form_size(file: &FormFile, form: &str) -> Size {
    file.form(form)
        .and_then(|entry| file.objects.get(entry.root as usize))
        .map_or(Size { w: 1, h: 1 }, |root| Size {
            w: root.width.max(1),
            h: root.height.max(1),
        })
}

/// Loads a form into a new engine, as the running application would, without its handlers.
///
/// # Arguments
///
/// * `file` - The resource file, as edited.
/// * `form` - The form's name.
/// * `project_root` - The project folder, where sample-data files are read from; `None` to
///   fill no sample data.
///
/// # Returns
///
/// The preview, ready for [`App::open_window`](pushrod::window::App::open_window), and the
/// sample-data problems (empty when every file was read).
///
/// # Errors
///
/// The form loader's error if the file holds no such form, a widget type is not registered,
/// or a property is wrong.
pub fn build(
    file: &FormFile,
    form: &str,
    project_root: Option<&Path>,
) -> Result<(Preview, Vec<String>)> {
    let extent = form_size(file, form);
    let mut engine: Engine<ChassisState> = Engine::new(extent, PREVIEW_FPS);

    *engine.widget_registry() = app::registry_for(file);

    let handle = engine.load_form(file, form)?;

    if let Some(widget) = engine.widgets().get_mut(handle.root()) {
        widget.set_origin(point(0, 0));

        // A form with no color of its own gets the light gray it is designed on.
        if widget.get_color().a == 0 {
            widget.set_color(FORM_BACKGROUND);
        }

        if widget.anchors().is_empty() {
            widget.set_anchors(FILL_WINDOW);
        }
    }

    let problems = match project_root {
        Some(folder) => sample_data::fill_form(engine.widgets(), file, &handle, folder),
        None => Vec::new(),
    };
    let mut options = WindowOptions::new(title(form), extent);

    options.resizable = true;

    Ok((
        Preview {
            engine,
            options,
            form: handle,
        },
        problems,
    ))
}

/// Runs **Preview**: opens the open form in a preview window, a dialog of the callback's
/// window, with its strings in the language previewed in the designer (**View ▸ Preview
/// Language**).  The status bar says that handlers don't run, or why the form can't be previewed.
///
/// # Arguments
///
/// * `state` - The application state; nothing happens when no form is open.
/// * `ui` - The callback's `Ui` handle.
///
/// # Returns
///
/// The preview window's ID, or `None` if no form is open or it could not be built.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> Option<WindowId> {
    let name = state.status.form.as_ref()?.name.clone();
    let file = state.resources.as_ref()?;
    let root = state.project.as_ref().map(|project| project.root());
    // The preview shows the strings in the language the designer shows them in.
    let localized = state.designer.language().map(|l| file.localized(l));
    let file = localized.as_ref().unwrap_or(file);

    let id = match build(file, &name, root) {
        Ok((preview, problems)) => {
            let options = preview.options.with_parent(ui.window());

            state.message = problems.first().cloned().unwrap_or_else(|| message(&name));
            Some(ui.app().open_window(preview.engine, options))
        }
        Err(error) => {
            state.message = format!("Preview {name}: {error}");
            None
        }
    };

    app::refresh_status(ui.widgets(), state);
    id
}
