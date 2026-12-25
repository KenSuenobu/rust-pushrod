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
//!    │    ├── help      Text         one per line of [`HELP`]
//!    │    └── files     Panel        a Flatpak's filesystem access
//!    │         ├── heading   Text         "Filesystem access in a Flatpak"
//!    │         ├── access    RadioButton  one per label of [`ACCESS_LABELS`]
//!    │         ├── folders   TextField    the folders, beside **Specific folders**
//!    │         ├── reason    TextField    why the application needs the access
//!    │         └── message   Text         what is wrong, a warning, or help
//!    ├── ok         Button       OK      (Return)
//!    └── cancel     Button       Cancel  (Escape)
//! ```
//!
//! The filesystem access needs a reason, so **OK** is disabled while there is none; the home
//! folder and **None** come with a standard one.  Choosing **None** for a project that opens or
//! saves files shows a warning, since Pushrod's chooser runs inside the application and sees only
//! what the Flatpak does.
//!
//! **OK** saves a changed choice in the project's `Cargo.toml`, and regenerates `src/generated/`
//! when the file chooser changed; code the developer wrote is never touched.  The designer's own
//! file choosers, and the form preview, which runs no handlers and so opens none, stay as they
//! are.
//!
//! ```mermaid
//! flowchart LR
//!     open[open] --> dialog[Project Settings]
//!     dialog -->|OK, changed| manifest[Cargo.toml]
//!     manifest --> generate[regenerate src/generated]
//!     dialog -->|Cancel| nothing[Nothing changes]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::file_dialog::FileChooserStyle;
use pushrod::geometry::{Rect, point};
use pushrod::paint::Wrap;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::group_box::GroupBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::name_prompt::{MESSAGE_COLOR, add_behavior};
use crate::package::flatpak::{self, NO_FILES_WARNING};
use crate::project::settings::{FilesystemAccess, FlatpakSettings};

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 460;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 512;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The size of the OK and Cancel buttons, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// Where the folders' field starts, in pixels.
const FOLDERS_X: i32 = 140;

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

/// The labels of the choices of a Flatpak's filesystem access.
pub const ACCESS_LABELS: [&str; 4] = [
    "Home folder (apps that open documents)",
    "Whole system (file managers, developer tools)",
    "Specific folders:",
    "None (apps that never open the user's files)",
];

/// The place of **Specific folders** in [`ACCESS_LABELS`].
const FOLDERS_CHOICE: usize = 2;

/// What the dialog says about a filesystem access that needs no warning.
pub const ACCESS_HELP: &str = "Pushrod's chooser shows the user only the files chosen here.";

/// What the dialog knows about the project while it is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectSettingsState {
    /// The project's code opens a file chooser.
    opens_files: bool,
    /// The filesystem access last shown, so its standard reason can make way for the next one's.
    shown: FilesystemAccess,
}

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectSettingsIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The choice of Pushrod's chooser.
    pub pushrod: WidgetId,
    /// The choice of the system's dialogs on Windows and macOS.
    pub native: WidgetId,
    /// The choices of the filesystem access, in the order of [`ACCESS_LABELS`].
    pub access: [WidgetId; 4],
    /// The folders of **Specific folders**, separated by commas.
    pub folders: WidgetId,
    /// Why the application needs the access.
    pub reason: WidgetId,
    /// What is wrong with the access, a warning, or help.
    pub message: WidgetId,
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

    let mut group = GroupBox::new("Platform").at(INSET, 40).size(width, 412);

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

    // A panel of its own, so its radio buttons are a choice of their own.
    let mut files = Panel::new().at(INSET, 172).size(line, 230);

    files.set_color(Color::WHITE);

    let files = engine.add_child_widget(group, files);

    add_text(
        engine,
        files,
        "Filesystem access in a Flatpak",
        Rect::new(0, 0, line, 20),
    );

    let mut row = 0;
    let access = ACCESS_LABELS.map(|label| {
        // The folders are typed beside their choice.
        let width = if row == FOLDERS_CHOICE as i32 {
            FOLDERS_X as u32
        } else {
            line
        };
        let mut choice = RadioButton::new(label).at(0, 24 + row * 26).size(width, 20);

        choice.set_color(Color::WHITE);
        row += 1;
        engine.add_child_widget(files, choice)
    });
    let folders = engine.add_child_widget(
        files,
        TextField::new()
            .at(FOLDERS_X, 21 + FOLDERS_CHOICE as i32 * 26)
            .size(line - FOLDERS_X as u32, 26),
    );

    add_text(
        engine,
        files,
        "Why the app needs it (required; software stores show it):",
        Rect::new(0, 134, line, 20),
    );

    let reason = engine.add_child_widget(files, TextField::new().at(0, 158).size(line, 26));
    let mut message = Text::new(ACCESS_HELP).at(0, 190).size(line, 40);

    message.set_color(Color::WHITE);
    message.set_wrap(Wrap::Word);

    let message = engine.add_child_widget(files, message);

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
        access,
        folders,
        reason,
        message,
        ok,
        cancel,
    }
}

/// Registers the dialog's **OK** button, and makes the dialog follow its choices and fields.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: ProjectSettingsIds) {
    engine.on_click(ids.ok, apply);

    for choice in ids.access {
        engine.on_toggle(choice, |state: &mut ChassisState, ui, checked| {
            if checked {
                follow_access(state, ui);
            }
        });
    }

    for field in [ids.folders, ids.reason] {
        engine.on_text_change(field, |state: &mut ChassisState, ui| {
            show_problem(state, ui.widgets());
        });
    }
}

/// Returns the text of one of the dialog's fields.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `id` - The field.
///
/// # Returns
///
/// The text.
fn field_text(cache: &WidgetCache, id: WidgetId) -> String {
    cache
        .get_as::<TextField>(id)
        .map(|field| field.text().to_string())
        .unwrap_or_default()
}

/// Returns the filesystem access chosen in the dialog, with its reason.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `ids` - The dialog's widgets.
///
/// # Returns
///
/// The settings; only the access and its reason are set.
fn chosen(cache: &WidgetCache, ids: &ProjectSettingsIds) -> FlatpakSettings {
    let index = ids.access.iter().position(|&id| {
        cache
            .get_as::<RadioButton>(id)
            .is_some_and(RadioButton::is_checked)
    });
    let filesystem = match index {
        Some(1) => FilesystemAccess::Host,
        Some(FOLDERS_CHOICE) => FilesystemAccess::Folders(
            field_text(cache, ids.folders)
                .split(',')
                .map(str::trim)
                .filter(|folder| !folder.is_empty())
                .map(str::to_string)
                .collect(),
        ),
        Some(3) => FilesystemAccess::None,
        _ => FilesystemAccess::Home,
    };

    FlatpakSettings {
        filesystem,
        reason: field_text(cache, ids.reason).trim().to_string(),
        ..FlatpakSettings::default()
    }
}

/// Follows another choice of the filesystem access: a standard reason makes way for the new
/// choice's, and one the developer wrote stays.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn follow_access(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let ids = state.ids.project_settings;
    let now = chosen(ui.widgets(), &ids);

    if (now.reason.is_empty() || now.reason == state.project_settings.shown.default_reason())
        && let Some(field) = ui.widgets().get_as_mut::<TextField>(ids.reason)
    {
        field.set_text(now.filesystem.default_reason());
    }

    state.project_settings.shown = now.filesystem;
    show_problem(state, ui.widgets());
}

/// Shows what is wrong with the filesystem access, or else a warning or help, and enables **OK**
/// and the folders' field to match.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widgets.
fn show_problem(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.project_settings;
    let now = chosen(cache, &ids);
    let problem = now.problem();
    let warn = now.filesystem == FilesystemAccess::None && state.project_settings.opens_files;
    let (text, color) = match &problem {
        Some(problem) => (problem.as_str(), MESSAGE_COLOR),
        None if warn => (NO_FILES_WARNING, MESSAGE_COLOR),
        None => (ACCESS_HELP, Color::BLACK),
    };

    if let Some(message) = cache.get_as_mut::<Text>(ids.message) {
        message.set_text(text.to_string());
        message.set_font_color(color);
    }

    if let Some(ok) = cache.get_mut(ids.ok) {
        ok.set_enabled(problem.is_none());
    }

    let folders = matches!(now.filesystem, FilesystemAccess::Folders(_));

    if let Some(field) = cache.get_mut(ids.folders) {
        field.set_enabled(folders);
    }
}

/// Opens the dialog, showing the open project's settings as `Cargo.toml` has them now.  Without an
/// open project, or with a dialog already open, it does nothing.  When `Cargo.toml` cannot be
/// read, the status bar says why, and the dialog stays closed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if ui.widgets().top_modal().is_some() {
        return;
    }

    let Some(project) = state.project.as_mut() else {
        return;
    };

    if let Err(error) = project.reload_settings() {
        state.message = format!("The project settings can't be shown: {error}");
        app::refresh_status(ui.widgets(), state);
        return;
    }

    let native = project.package().file_chooser == FileChooserStyle::NativeWhereAvailable;
    let settings = project.package().flatpak.clone();
    let opens_files = flatpak::opens_files(project);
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

    let (access, folders) = match &settings.filesystem {
        FilesystemAccess::Home => (0, String::new()),
        FilesystemAccess::Host => (1, String::new()),
        FilesystemAccess::Folders(folders) => (FOLDERS_CHOICE, folders.join(", ")),
        FilesystemAccess::None => (3, String::new()),
    };

    for (index, id) in ids.access.into_iter().enumerate() {
        if let Some(choice) = ui.widgets().get_as_mut::<RadioButton>(id) {
            choice.set_checked(index == access);
        }
    }

    for (id, text) in [
        (ids.folders, folders),
        (ids.reason, settings.justification()),
    ] {
        if let Some(field) = ui.widgets().get_as_mut::<TextField>(id) {
            field.set_text(&text);
        }
    }

    state.project_settings = ProjectSettingsState {
        opens_files,
        shown: settings.filesystem,
    };
    show_problem(state, ui.widgets());

    // OK's own callback applies the choice.
    let _ = ui.open_modal(ids.root, |_: &mut ChassisState, _, _| {});
}

/// Saves what changed in the dialog, and regenerates the project's code if the file chooser did.
/// The status bar says what happened.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn apply(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let ids = state.ids.project_settings;
    let native = ui
        .widgets()
        .get_as::<RadioButton>(ids.native)
        .is_some_and(RadioButton::is_checked);
    let style = if native {
        FileChooserStyle::NativeWhereAvailable
    } else {
        FileChooserStyle::Pushrod
    };
    let access = chosen(ui.widgets(), &ids);
    let messages: Vec<String> = [
        save_file_chooser(state, style),
        save_filesystem(state, &access),
    ]
    .into_iter()
    .flatten()
    .collect();

    if messages.is_empty() {
        return;
    }

    state.message = messages.join("; ");
    app::refresh_status(ui.widgets(), state);
}

/// Saves the file chooser and regenerates the project's code, if the choice differs from the
/// project's.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `style` - The choice.
///
/// # Returns
///
/// What happened; `None` if nothing changed.
fn save_file_chooser(state: &mut ChassisState, style: FileChooserStyle) -> Option<String> {
    let (project, file) = (state.project.as_mut()?, state.resources.as_ref()?);

    if project.package().file_chooser == style {
        return None;
    }

    let registry = app::registry_for(file);

    Some(match project.set_file_chooser(style) {
        Err(error) => format!("The file chooser was not changed: {error}"),
        // The handler files may have changed outside Chassis since they were last read.
        Ok(()) => match project
            .reload_handlers()
            .and_then(|()| crate::cli::generate(project, &registry))
        {
            Ok(_) => "File chooser saved, and the code regenerated".to_string(),
            Err(error) => format!("File chooser saved, but the code was not regenerated: {error}"),
        },
    })
}

/// Saves the filesystem access and its reason, if either differs from the project's.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `access` - The choice, with its reason.
///
/// # Returns
///
/// What happened; `None` if nothing changed.
fn save_filesystem(state: &mut ChassisState, access: &FlatpakSettings) -> Option<String> {
    let project = state.project.as_mut()?;
    let now = &project.package().flatpak;

    if now.filesystem == access.filesystem && now.justification() == access.justification() {
        return None;
    }

    Some(
        match project.set_filesystem(access.filesystem.clone(), &access.reason) {
            Ok(()) => "Filesystem access saved".to_string(),
            Err(error) => format!("The filesystem access was not changed: {error}"),
        },
    )
}
