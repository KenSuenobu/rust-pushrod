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

//! # Open in your IDE
//!
//! Takes the developer from a place in Chassis to the same place in their IDE, with the IDE's
//! command-line launcher.  The IDE is the preferred one of the
//! [debug settings](crate::debug::DebugSettings); with [`Ide::None`] the buttons are hidden.
//!
//! | From | What runs |
//! |---|---|
//! | **Open in IDE** (Ctrl+Alt+O), and the button above the code | [`open_code`]: the caret's file, line, and column |
//! | A right click on the error list | the error's file, line, and column |
//! | **Go to Handler** in a widget's menu on the design surface | [`go_to_handler`] |
//! | **Debug in VS Code** or **Debug in RustRover**, next to Run | [`debug()`]: the project, with Chassis's configuration selected |
//!
//! The command lines ([`Request::arguments`]) name the project's folder first, so the IDE opens
//! it when it is not open already:
//!
//! ```text
//! code <project> --goto <file>:<line>:<column>
//! rustrover <project> --line <line> --column <column, from 0> <file>
//! ```
//!
//! ```mermaid
//! flowchart LR
//!     button[Button, shortcut, or menu] --> save[Save what changed]
//!     save --> request[Request: IDE, project, place]
//!     request --> launcher[Launcher]
//!     launcher --> find[find_program on PATH and in Applications]
//!     find --> ide[The IDE opens]
//! ```

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use pushrod::action::{Action, ActionId};
use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::event::Event;
use pushrod::geometry::Point;
use pushrod::layout::LayoutParams;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::list_view::ListView;
use pushrod_widgets::menu::{ContextMenus, Menu, MenuItem};
use pushrod_widgets::toolbar::Toolbar;

use super::{INTELLIJ_COMMANDS, Ide, RUSTROVER_COMMANDS, VSCODE_COMMANDS, ide_config, names_in};
use crate::app::{self, ChassisState, FLOATING};
use crate::code::{handlers, view};
use crate::commands::{Command, CommandHost};
use crate::project::io;
use crate::web;

/// The action name of the error list menu's item, followed by the error's row.
const ERROR_PREFIX: &str = "chassis.ide.error:";

/// A place in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The file.
    pub file: PathBuf,
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1, in characters.
    pub column: usize,
}

/// What to open in the IDE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The IDE.
    pub ide: Ide,
    /// The project's folder.
    pub project: PathBuf,
    /// The place to show; `None` opens the project alone.
    pub place: Option<Place>,
}

impl Request {
    /// Returns the arguments of the IDE's command-line launcher.
    ///
    /// # Returns
    ///
    /// The project's folder, then the place as the IDE takes it.  VS Code counts columns from 1,
    /// and the JetBrains IDEs' `--column` from 0.
    pub fn arguments(&self) -> Vec<OsString> {
        let mut arguments = vec![self.project.clone().into_os_string()];
        let Some(place) = &self.place else {
            return arguments;
        };

        if self.ide == Ide::VsCode {
            let mut target = place.file.clone().into_os_string();

            target.push(format!(":{}:{}", place.line, place.column));
            arguments.extend(["--goto".into(), target]);
        } else {
            arguments.extend([
                "--line".into(),
                place.line.to_string().into(),
                "--column".into(),
                place.column.saturating_sub(1).to_string().into(),
                place.file.clone().into_os_string(),
            ]);
        }

        arguments
    }
}

/// Returns the IDE's name as the buttons and messages show it.
///
/// # Arguments
///
/// * `ide` - The IDE.
///
/// # Returns
///
/// `VS Code`, `RustRover`, `IntelliJ`, or `IDE` for [`Ide::None`].
pub fn name(ide: Ide) -> &'static str {
    match ide {
        Ide::VsCode => "VS Code",
        Ide::RustRover => "RustRover",
        Ide::IntelliJ => "IntelliJ",
        Ide::None => "IDE",
    }
}

/// Returns the label of one of the commands that name the preferred IDE.
///
/// # Arguments
///
/// * `command` - [`Command::OpenInIde`] or [`Command::DebugInIde`].
/// * `ide` - The preferred IDE.
///
/// # Returns
///
/// Such as `Open in VS Code` or `Debug in RustRover`; the command's own label for [`Ide::None`]
/// and for every other command.
pub fn label(command: Command, ide: Ide) -> String {
    match command {
        Command::OpenInIde if ide != Ide::None => format!("Open in {}", name(ide)),
        Command::DebugInIde if ide != Ide::None => format!("Debug in {}", name(ide)),
        _ => command.label().to_string(),
    }
}

/// Finds the program that starts an IDE: its command on `PATH`, or on macOS the launcher inside
/// its application.
///
/// # Arguments
///
/// * `ide` - The IDE.
/// * `path` - The folders of commands, as the `PATH` variable lists them.
/// * `applications` - The folders of macOS applications; empty on other systems.
///
/// # Returns
///
/// The program; `None` when it is not installed, or for [`Ide::None`].
pub fn find_program(ide: Ide, path: Option<&OsStr>, applications: &[PathBuf]) -> Option<PathBuf> {
    let (commands, bundles): (&[&str], &[(&str, &str)]) = match ide {
        Ide::VsCode => (
            &VSCODE_COMMANDS,
            &[("Visual Studio Code", "Contents/Resources/app/bin/code")],
        ),
        Ide::RustRover => (
            &RUSTROVER_COMMANDS,
            &[("RustRover", "Contents/MacOS/rustrover")],
        ),
        Ide::IntelliJ => (
            &INTELLIJ_COMMANDS,
            &[
                ("IntelliJ IDEA", "Contents/MacOS/idea"),
                ("CLion", "Contents/MacOS/clion"),
            ],
        ),
        Ide::None => return None,
    };
    // Windows starts only programs and batch files; VS Code also ships a shell script `code`.
    let runs =
        |command: &str| !cfg!(windows) || command.ends_with(".exe") || command.ends_with(".cmd");
    let folders: Vec<PathBuf> = path
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .collect();
    let on_path = folders.iter().find_map(|folder| {
        commands
            .iter()
            .filter(|command| runs(command))
            .map(|command| folder.join(command))
            // storage-check: allow (looks for the IDE's command on PATH, outside any project)
            .find(|program| program.is_file())
    });

    on_path.or_else(|| {
        applications.iter().find_map(|folder| {
            let names = names_in(folder);

            bundles.iter().find_map(|(prefix, program)| {
                names
                    .iter()
                    .filter(|name| name.starts_with(prefix))
                    .map(|name| folder.join(name).join(program))
                    // storage-check: allow (the IDE's own application, outside any project)
                    .find(|program| program.is_file())
            })
        })
    })
}

/// Starts the IDE with a request, without waiting for it.
///
/// # Arguments
///
/// * `request` - What to open.
///
/// # Returns
///
/// `Ok` once the launcher is started.
///
/// # Errors
///
/// A message when the IDE's command is not found or cannot be started.
fn start(request: &Request) -> Result<(), String> {
    let mut applications = Vec::new();

    if cfg!(target_os = "macos") {
        applications.push(PathBuf::from("/Applications"));
        applications
            .extend(std::env::var_os("HOME").map(|home| Path::new(&home).join("Applications")));
    }

    let ide = name(request.ide);
    let program = find_program(
        request.ide,
        std::env::var_os("PATH").as_deref(),
        &applications,
    )
    .ok_or_else(|| format!("{ide} could not be started: its command is not on PATH"))?;
    let mut child = std::process::Command::new(program)
        .args(request.arguments())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{ide} could not be started: {error}"))?;

    // Collects the launcher when it ends, so it does not stay as a zombie process.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// A function that starts the IDE for a request, or says why it can't.
type Start = dyn Fn(&Request) -> Result<(), String> + Send + Sync;

/// What starts the IDE: the real launcher, or a test's stand-in.
#[derive(Clone)]
pub struct Launcher(Arc<Start>);

impl Launcher {
    /// Makes a launcher from a function.
    ///
    /// # Arguments
    ///
    /// * `start` - Starts the IDE for a request, or says why it can't.
    ///
    /// # Returns
    ///
    /// The launcher.
    pub fn new<F>(start: F) -> Self
    where
        F: Fn(&Request) -> Result<(), String> + Send + Sync + 'static,
    {
        Self(Arc::new(start))
    }
}

impl Default for Launcher {
    /// Returns the launcher that runs the IDE installed on this computer.
    ///
    /// # Returns
    ///
    /// The launcher.
    fn default() -> Self {
        Self::new(start)
    }
}

impl std::fmt::Debug for Launcher {
    /// Writes the launcher's type name; a function has nothing else to show.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// Whether writing succeeded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Launcher")
    }
}

/// Says something in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `message` - What to say.
fn say(state: &mut ChassisState, cache: &mut WidgetCache, message: String) {
    state.message = message;
    app::refresh_status(cache, state);
}

/// Opens the project, at a place if one is given, in the preferred IDE.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `place` - The place; a relative file is in the project.
///
/// # Returns
///
/// `Ok` once the IDE is starting.
///
/// # Errors
///
/// A message when there is no project or preferred IDE, or the IDE cannot be started.
fn launch(state: &ChassisState, place: Option<Place>) -> Result<(), String> {
    let ide = state.settings.debugging.preferred;

    if ide == Ide::None || web::BROWSER {
        return Err("Choose a preferred IDE in Run ▸ Debug Settings…".to_string());
    }

    let project = state
        .project
        .as_ref()
        .ok_or_else(|| "No project is open".to_string())?
        .root()
        .to_path_buf();
    let place = place.map(|place| Place {
        file: project.join(place.file),
        ..place
    });

    (state.launcher.0)(&Request {
        ide,
        project,
        place,
    })
}

/// Opens a place of the project in the preferred IDE, and says so in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `place` - The place; a relative file is in the project.
fn open_place(state: &mut ChassisState, cache: &mut WidgetCache, place: Place) {
    let message = format!(
        "Opening {}:{}:{} in {}",
        place.file.display(),
        place.line,
        place.column,
        name(state.settings.debugging.preferred)
    );
    let message = launch(state, Some(place)).err().unwrap_or(message);

    say(state, cache, message);
}

/// Saves the project when the IDE would otherwise read something older than Chassis shows.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
///
/// # Returns
///
/// `false` if saving failed, which the save has already said.
fn save_changes(state: &mut ChassisState, ui: &mut Ui<ChassisState>) -> bool {
    let unsaved = state.status.modified
        || state
            .code
            .buffer()
            .is_some_and(|buffer| buffer.is_modified());

    !unsaved || app::save(state, ui)
}

/// Opens the open form's code in the preferred IDE, at the caret's line and column, saving
/// first when something changed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn open_code(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if !view::is_active(state) || !save_changes(state, ui) {
        return;
    }

    let Some(buffer) = state.code.buffer() else {
        return;
    };
    let on_disk = buffer.on_disk;
    let (Some(project), Some(form), Some(module), Some(views)) = (
        state.project.as_ref(),
        state.code.shown,
        state.editor.form(),
        state.editor.views(),
    ) else {
        return;
    };
    let file = project.code_path(form, module);
    let caret = views.code.caret;

    if !on_disk {
        let message = format!("{} is not on disk yet: add a handler first", file.display());

        say(state, ui.widgets(), message);
        return;
    }

    open_place(
        state,
        ui.widgets(),
        Place {
            file,
            line: caret.line,
            column: caret.column,
        },
    );
}

/// Opens a listed build error's place in the preferred IDE: any file, not only the forms'
/// handler files the Code tab shows.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `row` - The error's row in the list.
fn open_error(state: &mut ChassisState, cache: &mut WidgetCache, row: usize) {
    let Some(entry) = state.build.errors.get(row) else {
        return;
    };
    // Cargo names files from its workspace's folder, which may be above the project's.
    let workspace = state
        .project
        .as_ref()
        .and_then(|project| io::workspace_root(project.root()));
    let file = match workspace {
        Some(workspace) => workspace.join(&entry.error.file),
        None => entry.error.file.clone(),
    };
    let place = Place {
        file,
        line: entry.error.line,
        column: entry.error.column,
    };

    open_place(state, cache, place);
}

/// Opens a widget's handler in the preferred IDE: the first of its events, the default one
/// first, that has a handler.  The Code tab shows it too.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `object` - The widget's object number on the open form.
/// * `event` - The event whose handler to open.
pub fn go_to_handler(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    object: u32,
    event: &str,
) {
    if handlers::open(state, ui, object, event).is_some() {
        open_code(state, ui);
    }
}

/// Opens the project in the preferred IDE to debug it: saves, writes the debug configurations,
/// puts Chassis's first in VS Code's `launch.json` so VS Code selects it, and starts the IDE.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub fn debug(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if !save_changes(state, ui) {
        return;
    }

    let ide = state.settings.debugging.preferred;
    let written = crate::debug_settings::update_configurations(state);
    let Some(project) = state.project.as_ref() else {
        return;
    };
    let target = ide_config::Target::of(project);
    let selected = if ide == Ide::VsCode && state.settings.debugging.vscode {
        ide_config::put_first(project)
    } else {
        Ok(())
    };
    let generates = match ide {
        Ide::VsCode => state.settings.debugging.vscode,
        _ => state.settings.debugging.intellij,
    };
    let message = match (launch(state, None), selected, target) {
        (Err(error), ..) => error,
        (Ok(()), Err(error), _) => format!("Opening {}; {error}", name(ide)),
        (Ok(()), Ok(()), Ok(target)) if generates => {
            format!("Opening {}: debug {} there", name(ide), target.name())
        }
        (Ok(()), ..) => format!(
            "Opening {}; Chassis writes no configuration for it (see Run ▸ Debug Settings…)",
            name(ide)
        ),
    };
    let message = match written {
        Some(written) => format!("{message}. {written}"),
        None => message,
    };

    say(state, ui.widgets(), message);
}

/// Shows the two buttons that name the preferred IDE: **Debug** next to **Run** while a project
/// is open, and **Open in** above the code while the Code tab is active.  Without a preferred IDE,
/// and in a browser, both are hidden.
///
/// # Arguments
///
/// * `host` - The engine or a `Ui` handle.
/// * `state` - The application state.
pub fn show(host: &mut impl CommandHost, state: &ChassisState) {
    let ide = state.settings.debugging.preferred;
    let available = ide != Ide::None && !web::BROWSER;

    show_code_button(
        host.widgets(),
        state.ids.editor_tabs.open_in_ide,
        available && view::is_active(state),
        &label(Command::OpenInIde, ide),
    );

    let (Some(debug), Some(run)) = (
        state.action(Command::DebugInIde),
        state.action(Command::Run),
    ) else {
        return;
    };
    let Some(mut action) = host.action(debug).cloned() else {
        return;
    };

    action.label = label(Command::DebugInIde, ide);
    show_debug_button(
        host.widgets(),
        state.ids.toolbar,
        run,
        &action,
        available && state.project.is_some(),
    );
}

/// Shows or hides the button above the code, and names it.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The button.
/// * `shown` - Whether it shows.
/// * `text` - Its text.
fn show_code_button(cache: &mut WidgetCache, id: WidgetId, shown: bool, text: &str) {
    let Some(button) = cache.get_as_mut::<Button>(id) else {
        return;
    };

    if button.is_hidden() == shown {
        button.set_hidden(!shown);
    }

    if button.get_text() != text {
        button.set_text(text.to_string());
    }
}

/// Puts the **Debug** button in the toolbar after **Run**, or takes it out.  A tool button can't
/// be hidden on its own, as the toolbar decides which of its buttons show.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `bar` - The toolbar.
/// * `run` - **Run**'s action.
/// * `action` - **Debug**'s action, with the label the button shows.
/// * `wanted` - Whether the button belongs in the toolbar.
fn show_debug_button(
    cache: &mut WidgetCache,
    bar: WidgetId,
    run: ActionId,
    action: &Action,
    wanted: bool,
) {
    let Some(toolbar) = cache.get_as::<Toolbar>(bar) else {
        return;
    };
    let items = toolbar.items();
    let position = |action: ActionId| {
        items
            .iter()
            .position(|&button| toolbar.action_of(button) == Some(action))
    };
    let at = position(action.id);
    let after_run = position(run).map_or(items.len(), |at| at + 1);
    let button = at.map(|at| items[at]);
    let renamed = button
        .and_then(|id| cache.get_as::<ImageButton>(id))
        .is_some_and(|button| button.get_text() != action.label);

    // Removing and adding fail only for a toolbar or button that isn't there; then nothing changes.
    if let Some(at) = at
        && (!wanted || renamed)
    {
        let _ = Toolbar::remove_item(cache, bar, at);
    }

    if wanted && (at.is_none() || renamed) {
        let _ = Toolbar::insert_action(cache, bar, at.unwrap_or(after_run), action);
    } else if let Some(button) = button.and_then(|id| cache.get_as_mut::<ImageButton>(id))
        && button.is_enabled() != action.enabled
    {
        button.set_enabled(action.enabled);
    }
}

/// Returns the row of the error list at a point.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `list` - The error list.
/// * `at` - The point, in window coordinates.
///
/// # Returns
///
/// The row; `None` when no row is there.
fn row_at(cache: &WidgetCache, list: WidgetId, at: Point) -> Option<usize> {
    let view = cache.get_as::<ListView>(list)?;
    let y = at.y - cache.absolute_origin(list).y;
    let height = view.get_row_height() as i32;

    (0..view.row_count()).find(|&row| {
        view.row_origin(row)
            .is_some_and(|origin| (origin.y..origin.y + height).contains(&y))
    })
}

/// Adds the error list's menu, and makes the two buttons run their commands.  Neither is bound
/// to its action, which would replace the text that names the IDE with the command's label.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `errors` - The error list.
pub fn connect(engine: &mut Engine<ChassisState>, errors: WidgetId) {
    engine.on_context_menu(errors, move |state: &mut ChassisState, ui, at| {
        let ide = state.settings.debugging.preferred;
        let row = row_at(ui.widgets(), errors, at)?;

        if ide == Ide::None || web::BROWSER {
            return None;
        }

        let item = MenuItem::new(label(Command::OpenInIde, ide))
            .action_name(format!("{ERROR_PREFIX}{row}"));
        let mut menu = Menu::new("").item(item);

        // Floating keeps the window's column from laying the menu out as a row.
        menu.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
        Some(menu)
    });

    engine.on_event(|state: &mut ChassisState, ui, event| match event {
        Event::Clicked { id, .. } if *id == state.ids.editor_tabs.open_in_ide => {
            if let Some(action) = state.action(Command::OpenInIde) {
                ui.trigger_action(action);
            }
        }
        Event::Clicked { id, .. } => {
            let row = ui.widgets().get_as::<MenuItem>(*id).and_then(|item| {
                item.get_action_name()
                    .strip_prefix(ERROR_PREFIX)?
                    .parse()
                    .ok()
            });

            if let Some(row) = row
                && save_changes(state, ui)
            {
                open_error(state, ui.widgets(), row);
            }
        }
        Event::Triggered { id, .. } => {
            let pressed = ui
                .widgets()
                .get_as::<Toolbar>(state.ids.toolbar)
                .and_then(|toolbar| toolbar.action_of(*id));

            if let Some(action) = state.action(Command::DebugInIde)
                && pressed == Some(action)
            {
                ui.trigger_action(action);
            }
        }
        _ => {}
    });
}
