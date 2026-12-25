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

//! # The Project Settings dialog
//!
//! **Project ▸ Project Settings…** chooses what a project does on each platform (see
//! [`settings`](crate::project::settings)).  It is built once, hidden, with the window, and
//! opened as a modal dialog when needed:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title      Text         "Project Settings"
//!    ├── platform   GroupBox     "Platform"
//!    │    ├── heading   Text         "File chooser"
//!    │    ├── pushrod   RadioButton  Pushrod (same on every platform)
//!    │    ├── native    RadioButton  Native on Windows and macOS, Pushrod elsewhere
//!    │    └── help      Text         one per line of [`HELP`]
//!    ├── ok         Button       OK      (Return)
//!    └── cancel     Button       Cancel  (Escape)
//! ```
//!
//! **OK** saves a changed choice in the project's `Cargo.toml` and regenerates
//! `src/generated/`; code the developer wrote is never touched.  The designer's own file choosers,
//! and the form preview, which runs no handlers and so opens none, stay as they are.
//!
//! ```mermaid
//! flowchart LR
//!     open[open] --> dialog[Project Settings]
//!     dialog -->|OK, changed| manifest[Cargo.toml]
//!     manifest --> generate[regenerate src/generated]
//!     dialog -->|Cancel| nothing[Nothing changes]
//! ```

use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::file_dialog::FileChooserStyle;
use pushrod::geometry::{Rect, point};
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::group_box::GroupBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;

use crate::app::{self, ChassisState};
use crate::name_prompt::add_behavior;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 460;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 270;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The size of the OK and Cancel buttons, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// The label of the choice of Pushrod's chooser.
pub const PUSHROD_LABEL: &str = "Pushrod (same on every platform)";

/// The label of the choice of the system's dialogs.
pub const NATIVE_LABEL: &str = "Native on Windows and macOS, Pushrod elsewhere";

/// The help text under the choice, one line each.
pub const HELP: [&str; 3] = [
    "Linux and other systems always use Pushrod's chooser,",
    "as does the SDL3 backend.  A Flatpak build needs a",
    "filesystem permission for it.",
];

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectSettingsIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The choice of Pushrod's chooser.
    pub pushrod: WidgetId,
    /// The choice of the system's dialogs on Windows and macOS.
    pub native: WidgetId,
    /// The OK button.
    pub ok: WidgetId,
    /// The Cancel button.
    pub cancel: WidgetId,
}

/// Adds a line of text on a white background.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - What holds the line.
/// * `text` - The text.
/// * `bounds` - Where it goes, relative to `parent`.
fn add_text<S: 'static>(engine: &mut Engine<S>, parent: WidgetId, text: &str, bounds: Rect) {
    let mut text = Text::new(text)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    text.set_color(Color::WHITE);
    engine.add_child_widget(parent, text);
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
pub fn build<S: 'static>(engine: &mut Engine<S>) -> ProjectSettingsIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let width = DIALOG_W - 2 * INSET as u32;
    let line = width - 2 * INSET as u32;

    add_text(
        engine,
        root,
        "Project Settings",
        Rect::new(INSET, 12, width, 20),
    );

    let mut group = GroupBox::new("Platform").at(INSET, 40).size(width, 170);

    group.set_color(Color::WHITE);

    let group = engine.add_child_widget(root, group);

    add_text(
        engine,
        group,
        "File chooser",
        Rect::new(INSET, 24, line, 20),
    );

    let mut add_choice = |label: &str, y: i32| {
        let mut choice = RadioButton::new(label).at(INSET, y).size(line, 20);

        choice.set_color(Color::WHITE);
        engine.add_child_widget(group, choice)
    };
    let pushrod = add_choice(PUSHROD_LABEL, 48);
    let native = add_choice(NATIVE_LABEL, 72);

    for (row, help) in (0..).zip(HELP) {
        add_text(
            engine,
            group,
            help,
            Rect::new(INSET, 102 + row * 20, line, 20),
        );
    }

    let ok_x = DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8;
    let buttons_y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    // OK is the default button: its face matches Cancel, and its ring reaches outside it.
    let ok_bounds = default_button_bounds(Rect::new(ok_x, buttons_y, BUTTON.0, BUTTON.1));
    let ok = engine.add_child_widget(
        root,
        Button::new("OK")
            .at(ok_bounds.x, ok_bounds.y)
            .size(ok_bounds.w, ok_bounds.h),
    );
    let cancel = engine.add_child_widget(
        root,
        Button::new("Cancel")
            .at(ok_x + BUTTON.0 as i32 + 8, buttons_y)
            .size(BUTTON.0, BUTTON.1),
    );

    add_behavior(
        engine.widgets(),
        ok,
        Behavior::DEFAULT_ACTION | Behavior::DISMISSES_DIALOG,
    );
    add_behavior(
        engine.widgets(),
        cancel,
        Behavior::CANCEL_ACTION | Behavior::DISMISSES_DIALOG,
    );

    ProjectSettingsIds {
        root,
        pushrod,
        native,
        ok,
        cancel,
    }
}

/// Registers the dialog's **OK** button.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ProjectSettingsIds) {
    engine.on_click(ids.ok, apply);
}

/// Opens the dialog, showing the open project's settings.  Without an open project, or with a
/// dialog already open, it does nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(project) = state.project.as_ref() else {
        return;
    };

    if ui.widgets().top_modal().is_some() {
        return;
    }

    let native = project.package().file_chooser == FileChooserStyle::NativeWhereAvailable;
    let ids = state.ids.project_settings;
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

    for (id, checked) in [(ids.pushrod, !native), (ids.native, native)] {
        if let Some(choice) = ui.widgets().get_as_mut::<RadioButton>(id) {
            choice.set_checked(checked);
        }
    }

    // OK's own callback applies the choice.
    let _ = ui.open_modal(ids.root, |_: &mut ChassisState, _, _| {});
}

/// Saves the choice made in the dialog and regenerates the project's code, if the choice differs
/// from the project's.  The status bar says what happened.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn apply(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let native = ui
        .widgets()
        .get_as::<RadioButton>(state.ids.project_settings.native)
        .is_some_and(RadioButton::is_checked);
    let style = if native {
        FileChooserStyle::NativeWhereAvailable
    } else {
        FileChooserStyle::Pushrod
    };
    let (Some(project), Some(file)) = (state.project.as_mut(), state.resources.as_ref()) else {
        return;
    };

    if project.package().file_chooser == style {
        return;
    }

    let registry = app::registry_for(file);

    state.message = match project.set_file_chooser(style) {
        Err(error) => format!("The file chooser was not changed: {error}"),
        // The handler files may have changed outside Chassis since they were last read.
        Ok(()) => match project
            .reload_handlers()
            .and_then(|()| crate::cli::generate(project, &registry))
        {
            Ok(_) => "File chooser saved, and the code regenerated".to_string(),
            Err(error) => format!("File chooser saved, but the code was not regenerated: {error}"),
        },
    };
    app::refresh_status(ui.widgets(), state);
}
