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

//! # The Debug Settings dialog
//!
//! **Run ▸ Debug Settings…** chooses how the project's application runs (its [run
//! settings](crate::project::run), saved in `Cargo.toml`), how Chassis sets up the developer's
//! IDE to debug it (the [debugging settings](crate::debug::DebugSettings), saved with the
//! workspace), and when a change goes to the running application (the [hot reload
//! settings](crate::live::hot_reload::HotReloadSettings), saved with the workspace).  It is built once, hidden, with the window, and opened as a modal dialog:
//!
//! ```text
//!   Panel (hidden until opened; drawn flat, as every Pushrod dialog)
//!    ├── title       Text         "Debug Settings"
//!    ├── run         GroupBox     "Run"
//!    │    ├── arguments    TextField    the arguments, separated by spaces; quotes keep spaces
//!    │    ├── environment  TextField    NAME=value pairs, separated by spaces
//!    │    └── directory    TextField    the working directory, relative to the project
//!    ├── debugging   GroupBox     "Debugging"
//!    │    ├── preferred    Panel        one RadioButton per IDE (VS Code, RustRover, …)
//!    │    ├── detected     Text         the IDEs found on this computer
//!    │    ├── vscode       CheckBox     generate .vscode/launch.json
//!    │    ├── intellij     CheckBox     generate .idea/runConfigurations
//!    │    ├── debugger     Panel        lldb-dap or CodeLLDB, for VS Code
//!    │    └── message      Text         what is wrong, a suggestion, or that Git ignores them
//!    ├── hot reload  GroupBox     "Hot reload"
//!    │    ├── trigger      Panel        Off, On save, or Live: one RadioButton each
//!    │    ├── rebuild      CheckBox     rebuild automatically when needed
//!    │    └── restart      CheckBox     fast restart: come back to the same form after a rebuild
//!    ├── share       Button       Share with Git (shown while Git ignores the configurations)
//!    ├── ok          Button       OK      (Return)
//!    └── cancel      Button       Cancel  (Escape)
//! ```
//!
//! **OK** is disabled while a field can't be used, such as a quote that isn't closed.  It saves
//! what changed, then writes the IDE's debug configurations again
//! ([`ide_config::write`]), so changing the arguments updates
//! both `.vscode/launch.json` and the RustRover run configuration.
//!
//! ```mermaid
//! flowchart LR
//!     open[open] --> dialog[Debug Settings]
//!     dialog -->|OK| manifest["Cargo.toml: [package.metadata.chassis.run]"]
//!     dialog -->|OK| workspace[settings.json: debugging, hot_reload]
//!     manifest --> write[Write the debug configurations]
//!     workspace --> write
//!     dialog -->|Share with Git| gitignore[.gitignore]
//!     dialog -->|Cancel| nothing[Nothing changes]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::geometry::{Rect, point};
use pushrod::paint::Wrap;
use pushrod::widget::{Behavior, ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::{Button, default_button_bounds};
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::group_box::GroupBox;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::radio_button::RadioButton;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::debug::ide_config::{self, Target};
use crate::debug::{self, DebugSettings, Debugger, Ide, Installed, event_breakpoints};
use crate::live::hot_reload::{HotReloadSettings, Trigger};
use crate::name_prompt::{MESSAGE_COLOR, add_behavior};
use crate::project::run::{RunSettings, join_words, split_words};
use crate::project::vcs;

/// The dialog's width, in pixels.
pub const DIALOG_W: u32 = 540;

/// The dialog's height, in pixels.
pub const DIALOG_H: u32 = 672;

/// The space around the dialog's contents, in pixels.
const INSET: i32 = 16;

/// The size of the OK and Cancel buttons, in pixels.
const BUTTON: (u32, u32) = (84, 28);

/// The width of **Share with Git**, in pixels.
const SHARE_W: u32 = 120;

/// Where the fields start, after their labels, in pixels.
const FIELD_X: i32 = 170;

/// The width of the labels before the fields, in pixels.
const LABEL_W: u32 = (FIELD_X - INSET - 4) as u32;

/// The width of the first column of choices, in pixels.
const CHOICE_W: u32 = 180;

/// The label of the choice to write VS Code's configuration.
pub const VSCODE_LABEL: &str = "VS Code (.vscode/launch.json)";

/// The label of the choice to write the IntelliJ IDEs' run configuration.
pub const INTELLIJ_LABEL: &str = "RustRover (.idea/runConfigurations)";

/// The label of the choice to rebuild the running application when a change needs it.
pub const REBUILD_LABEL: &str = "Rebuild automatically when needed";

/// The label of the choice to come back to the same form, window, and values after a rebuild.
pub const RESTART_LABEL: &str = "Fast restart: return to the same form after a rebuild";

/// What the dialog says when Git ignores the run configurations.
pub const IGNORED_MESSAGE: &str =
    "Git ignores .idea/runConfigurations, so the team won't get the RustRover configuration.";

/// What the dialog knows while it is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DebugSettingsState {
    /// The IDEs and debuggers found on this computer.
    installed: Installed,
    /// Git ignores the project's run configurations.
    ignored: bool,
}

/// The IDs of the dialog's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebugSettingsIds {
    /// The dialog's panel, the modal root.
    pub root: WidgetId,
    /// The application's arguments.
    pub arguments: WidgetId,
    /// The environment variables, as `NAME=value` words.
    pub environment: WidgetId,
    /// The working directory, relative to the project.
    pub directory: WidgetId,
    /// The choices of the preferred IDE, in the order of [`Ide::ALL`].
    pub preferred: [WidgetId; 4],
    /// The IDEs found on this computer.
    pub detected: WidgetId,
    /// Whether to write VS Code's `launch.json`.
    pub vscode: WidgetId,
    /// Whether to write the IntelliJ IDEs' run configuration.
    pub intellij: WidgetId,
    /// The choice of `lldb-dap` for VS Code.
    pub lldb_dap: WidgetId,
    /// The choice of CodeLLDB for VS Code.
    pub codelldb: WidgetId,
    /// The choices of when hot reload sends a change, in the order of [`Trigger::ALL`].
    pub trigger: [WidgetId; 3],
    /// Whether a change that needs it rebuilds the running application at once.
    pub rebuild: WidgetId,
    /// Whether a rebuild brings the application back to where it was.
    pub restart: WidgetId,
    /// What is wrong, a suggestion, or that Git ignores the run configurations.
    pub message: WidgetId,
    /// **Share with Git**, shown while Git ignores the run configurations.
    pub share: WidgetId,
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
///
/// # Returns
///
/// The line's ID.
fn add_text<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    text: &str,
    bounds: Rect,
) -> WidgetId {
    let mut text = Text::new(text)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    text.set_color(Color::WHITE);
    engine.add_child_widget(parent, text)
}

/// Adds a white panel, which makes the radio buttons in it a choice of their own.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - What holds the panel.
/// * `bounds` - Where it goes, relative to `parent`.
///
/// # Returns
///
/// The panel's ID.
fn add_panel<S: 'static>(engine: &mut Engine<S>, parent: WidgetId, bounds: Rect) -> WidgetId {
    let mut panel = Panel::new().at(bounds.x, bounds.y).size(bounds.w, bounds.h);

    panel.set_color(Color::WHITE);
    engine.add_child_widget(parent, panel)
}

/// Adds a radio button.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - The panel of its choice.
/// * `label` - Its label.
/// * `bounds` - Where it goes, relative to `parent`.
///
/// # Returns
///
/// The button's ID.
fn add_radio<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    label: &str,
    bounds: Rect,
) -> WidgetId {
    let mut choice = RadioButton::new(label)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    choice.set_color(Color::WHITE);
    engine.add_child_widget(parent, choice)
}

/// Adds a check box.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `parent` - What holds it.
/// * `label` - Its label.
/// * `bounds` - Where it goes, relative to `parent`.
///
/// # Returns
///
/// The check box's ID.
fn add_check<S: 'static>(
    engine: &mut Engine<S>,
    parent: WidgetId,
    label: &str,
    bounds: Rect,
) -> WidgetId {
    let mut check = CheckBox::new(label)
        .at(bounds.x, bounds.y)
        .size(bounds.w, bounds.h);

    check.set_color(Color::WHITE);
    engine.add_child_widget(parent, check)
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
pub fn build<S: 'static>(engine: &mut Engine<S>) -> DebugSettingsIds {
    let mut panel = Panel::new().size(DIALOG_W, DIALOG_H);

    panel.set_color(Color::WHITE);
    panel.set_hidden(true);

    let root = engine.add_widget(panel);
    let width = DIALOG_W - 2 * INSET as u32;
    let line = width - 2 * INSET as u32;
    let field_w = width - FIELD_X as u32 - INSET as u32;

    add_text(
        engine,
        root,
        "Debug Settings",
        Rect::new(INSET, 12, width, 20),
    );

    let mut run = GroupBox::new("Run").at(INSET, 40).size(width, 176);

    run.set_color(Color::WHITE);

    let run = engine.add_child_widget(root, run);
    let mut add_field = |label: &str, help: &str, y: i32| {
        add_text(engine, run, label, Rect::new(INSET, y + 3, LABEL_W, 20));

        let field = engine.add_child_widget(run, TextField::new().at(FIELD_X, y).size(field_w, 26));

        if !help.is_empty() {
            add_text(engine, run, help, Rect::new(FIELD_X, y + 28, field_w, 18));
        }

        field
    };
    let arguments = add_field("Arguments", "", 24);
    let environment = add_field("Environment", "NAME=value, separated by spaces", 60);
    let directory = add_field(
        "Working directory",
        "Relative to the project; empty for its folder",
        112,
    );

    let mut debugging = GroupBox::new("Debugging").at(INSET, 228).size(width, 268);

    debugging.set_color(Color::WHITE);

    let debugging = engine.add_child_widget(root, debugging);

    add_text(
        engine,
        debugging,
        "Preferred IDE",
        Rect::new(INSET, 27, LABEL_W, 20),
    );

    let choices = add_panel(engine, debugging, Rect::new(FIELD_X, 24, field_w, 48));
    // The first column fits Another IntelliJ IDE; the second takes the rest.
    let columns = [(0, CHOICE_W), (CHOICE_W as i32, field_w - CHOICE_W)];
    let mut index: usize = 0;
    let preferred = Ide::ALL.map(|ide| {
        let (column, row) = (index % 2, index / 2);

        index += 1;
        add_radio(
            engine,
            choices,
            ide.label(),
            Rect::new(columns[column].0, row as i32 * 24, columns[column].1, 20),
        )
    });
    let detected = add_text(engine, debugging, "", Rect::new(FIELD_X, 76, field_w, 20));

    add_text(
        engine,
        debugging,
        "Generate for",
        Rect::new(INSET, 106, LABEL_W, 20),
    );

    let vscode = add_check(
        engine,
        debugging,
        VSCODE_LABEL,
        Rect::new(FIELD_X, 104, field_w, 20),
    );
    let intellij = add_check(
        engine,
        debugging,
        INTELLIJ_LABEL,
        Rect::new(FIELD_X, 128, field_w, 20),
    );

    add_text(
        engine,
        debugging,
        "Debugger (VS Code)",
        Rect::new(INSET, 162, LABEL_W, 20),
    );

    let debuggers = add_panel(engine, debugging, Rect::new(FIELD_X, 160, field_w, 24));
    let lldb_dap = add_radio(
        engine,
        debuggers,
        "lldb-dap",
        Rect::new(columns[0].0, 0, columns[0].1, 20),
    );
    let codelldb = add_radio(
        engine,
        debuggers,
        "CodeLLDB",
        Rect::new(columns[1].0, 0, columns[1].1, 20),
    );
    let mut message = Text::new("").at(INSET, 196).size(line, 56);

    message.set_color(Color::WHITE);
    message.set_wrap(Wrap::Word);

    let message = engine.add_child_widget(debugging, message);

    let mut hot_reload = GroupBox::new("Hot reload").at(INSET, 508).size(width, 104);

    hot_reload.set_color(Color::WHITE);

    let hot_reload = engine.add_child_widget(root, hot_reload);

    add_text(
        engine,
        hot_reload,
        "Send changes",
        Rect::new(INSET, 27, LABEL_W, 20),
    );

    let triggers = add_panel(engine, hot_reload, Rect::new(FIELD_X, 24, field_w, 24));
    let trigger_w = field_w / Trigger::ALL.len() as u32;
    let mut index = 0;
    let trigger = Trigger::ALL.map(|choice| {
        let x = index * trigger_w as i32;

        index += 1;
        add_radio(
            engine,
            triggers,
            choice.label(),
            Rect::new(x, 0, trigger_w, 20),
        )
    });
    let rebuild = add_check(
        engine,
        hot_reload,
        REBUILD_LABEL,
        Rect::new(FIELD_X, 52, field_w, 20),
    );
    let restart = add_check(
        engine,
        hot_reload,
        RESTART_LABEL,
        Rect::new(FIELD_X, 72, field_w, 20),
    );

    let ok_x = DIALOG_W as i32 - INSET - 2 * BUTTON.0 as i32 - 8;
    let buttons_y = DIALOG_H as i32 - INSET - BUTTON.1 as i32;
    let mut share = Button::new("Share with Git")
        .at(INSET, buttons_y)
        .size(SHARE_W, BUTTON.1);

    share.set_hidden(true);

    let share = engine.add_child_widget(root, share);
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

    DebugSettingsIds {
        root,
        arguments,
        environment,
        directory,
        preferred,
        detected,
        vscode,
        intellij,
        lldb_dap,
        codelldb,
        trigger,
        rebuild,
        restart,
        message,
        share,
        ok,
        cancel,
    }
}

/// Registers the dialog's buttons, and makes its message follow the fields and choices.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The dialog's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: DebugSettingsIds) {
    engine.on_click(ids.ok, apply);
    engine.on_click(ids.share, share);

    for field in [ids.arguments, ids.environment, ids.directory] {
        engine.on_text_change(field, |state: &mut ChassisState, ui| {
            show_message(state, ui.widgets());
        });
    }

    for check in [ids.vscode, ids.intellij] {
        engine.on_toggle(check, |state: &mut ChassisState, ui, _| {
            show_message(state, ui.widgets());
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

/// Returns whether a radio button or a check box is checked.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `id` - The button or the check box.
///
/// # Returns
///
/// `true` when it is checked.
fn is_checked(cache: &WidgetCache, id: WidgetId) -> bool {
    cache
        .get_as::<RadioButton>(id)
        .map(RadioButton::is_checked)
        .or_else(|| cache.get_as::<CheckBox>(id).map(CheckBox::is_checked))
        .unwrap_or(false)
}

/// Reads the run settings from the text typed in the dialog.
///
/// # Arguments
///
/// * `arguments` - The arguments, as typed.
/// * `environment` - The `NAME=value` words, as typed.
/// * `directory` - The working directory, as typed.
///
/// # Returns
///
/// The settings.
///
/// # Errors
///
/// What is wrong, in one line: a quote that isn't closed, a word of the environment without `=`,
/// or a [problem](RunSettings::problem) of the settings.
pub fn parse_run(
    arguments: &str,
    environment: &str,
    directory: &str,
) -> Result<RunSettings, String> {
    let arguments = split_words(arguments).map_err(|error| format!("Arguments: {error}"))?;
    let environment = split_words(environment)
        .map_err(|error| format!("Environment: {error}"))?
        .into_iter()
        .map(|word| match word.split_once('=') {
            Some((name, text)) => Ok((name.to_string(), text.to_string())),
            None => Err(format!(
                "Environment: \"{word}\" needs a value, as in {word}=1"
            )),
        })
        .collect::<Result<_, _>>()?;
    let directory = directory.trim().trim_end_matches(['/', '\\']);
    let run = RunSettings {
        arguments,
        environment,
        working_directory: (!directory.is_empty()).then(|| directory.to_string()),
    };

    match run.problem() {
        Some(problem) => Err(problem),
        None => Ok(run),
    }
}

/// Returns the run settings in the dialog.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `ids` - The dialog's widgets.
///
/// # Returns
///
/// The settings, or what is wrong with them.
fn chosen_run(cache: &WidgetCache, ids: &DebugSettingsIds) -> Result<RunSettings, String> {
    parse_run(
        &field_text(cache, ids.arguments),
        &field_text(cache, ids.environment),
        &field_text(cache, ids.directory),
    )
}

/// Returns the debugging settings in the dialog.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `ids` - The dialog's widgets.
///
/// # Returns
///
/// The settings.
fn chosen_debugging(cache: &WidgetCache, ids: &DebugSettingsIds) -> DebugSettings {
    let preferred = Ide::ALL
        .into_iter()
        .zip(ids.preferred)
        .find(|&(_, id)| is_checked(cache, id))
        .map_or_else(|| DebugSettings::default().preferred, |(ide, _)| ide);

    DebugSettings {
        preferred,
        vscode: is_checked(cache, ids.vscode),
        intellij: is_checked(cache, ids.intellij),
        debugger: if is_checked(cache, ids.lldb_dap) {
            Debugger::LldbDap
        } else {
            Debugger::CodeLldb
        },
    }
}

/// Reads the hot reload settings chosen in the dialog.
///
/// # Arguments
///
/// * `cache` - The widgets.
/// * `ids` - The dialog's widgets.
///
/// # Returns
///
/// The settings.
fn chosen_hot_reload(cache: &WidgetCache, ids: &DebugSettingsIds) -> HotReloadSettings {
    let trigger = Trigger::ALL
        .into_iter()
        .zip(ids.trigger)
        .find(|&(_, id)| is_checked(cache, id))
        .map_or_else(
            || HotReloadSettings::default().trigger,
            |(choice, _)| choice,
        );

    HotReloadSettings {
        trigger,
        rebuild_automatically: is_checked(cache, ids.rebuild),
        fast_restart: is_checked(cache, ids.restart),
    }
}

/// Shows what is wrong with the fields, or else that Git ignores the run configurations, or a
/// suggestion; enables **OK** and shows **Share with Git** to match.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widgets.
fn show_message(state: &ChassisState, cache: &mut WidgetCache) {
    let ids = state.ids.debug_settings;
    let problem = chosen_run(cache, &ids).err();
    let debugging = chosen_debugging(cache, &ids);
    let ignored = state.debug_settings.ignored && debugging.intellij;
    let (text, color) = match &problem {
        Some(problem) => (problem.as_str(), MESSAGE_COLOR),
        None if ignored => (IGNORED_MESSAGE, MESSAGE_COLOR),
        None => (
            state
                .debug_settings
                .installed
                .suggestion()
                .filter(|_| debugging.vscode)
                .unwrap_or_default(),
            Color::BLACK,
        ),
    };

    if let Some(message) = cache.get_as_mut::<Text>(ids.message) {
        message.set_text(text.to_string());
        message.set_font_color(color);
    }

    if let Some(ok) = cache.get_mut(ids.ok) {
        ok.set_enabled(problem.is_none());
    }

    if let Some(share) = cache.get_mut(ids.share) {
        share.set_hidden(!ignored);
    }
}

/// Returns whether Git ignores the open project's run configuration.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// `true` when it does; `false` without a project or a repository.
fn run_configuration_ignored(state: &ChassisState) -> bool {
    state.project.as_ref().is_some_and(|project| {
        Target::of(project).is_ok_and(|target| {
            vcs::is_ignored(project.root(), &ide_config::run_configuration_path(&target))
        })
    })
}

/// Opens the dialog, showing the open project's run settings as `Cargo.toml` has them now, and
/// the workspace's debugging settings.  Without an open project, or with a dialog already open,
/// it does nothing.  When `Cargo.toml` cannot be read, the status bar says why, and the dialog
/// stays closed.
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
        state.message = format!("The debug settings can't be shown: {error}");
        app::refresh_status(ui.widgets(), state);
        return;
    }

    let run = project.package().run.clone();
    let debugging = state.settings.debugging;
    let hot_reload = state.settings.hot_reload;
    let ids = state.ids.debug_settings;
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

    let environment: Vec<String> = run
        .environment
        .iter()
        .map(|(name, text)| format!("{name}={text}"))
        .collect();

    for (id, text) in [
        (ids.arguments, join_words(&run.arguments)),
        (ids.environment, join_words(&environment)),
        (ids.directory, run.working_directory.unwrap_or_default()),
    ] {
        if let Some(field) = ui.widgets().get_as_mut::<TextField>(id) {
            field.set_text(&text);
        }
    }

    let radios = Ide::ALL
        .into_iter()
        .zip(ids.preferred)
        .map(|(ide, id)| (id, ide == debugging.preferred))
        .chain([
            (ids.lldb_dap, debugging.debugger == Debugger::LldbDap),
            (ids.codelldb, debugging.debugger == Debugger::CodeLldb),
        ])
        .chain(
            Trigger::ALL
                .into_iter()
                .zip(ids.trigger)
                .map(|(choice, id)| (id, choice == hot_reload.trigger)),
        );

    for (id, checked) in radios {
        if let Some(choice) = ui.widgets().get_as_mut::<RadioButton>(id) {
            choice.set_checked(checked);
        }
    }

    for (id, checked) in [
        (ids.vscode, debugging.vscode),
        (ids.intellij, debugging.intellij),
        (ids.rebuild, hot_reload.rebuild_automatically),
        (ids.restart, hot_reload.fast_restart),
    ] {
        if let Some(check) = ui.widgets().get_as_mut::<CheckBox>(id) {
            check.set_checked(checked);
        }
    }

    let installed = debug::detect();

    if let Some(detected) = ui.widgets().get_as_mut::<Text>(ids.detected) {
        detected.set_text(installed.describe());
    }

    state.debug_settings = DebugSettingsState {
        installed,
        ignored: run_configuration_ignored(state),
    };
    show_message(state, ui.widgets());

    // OK's own callback applies the choice.
    let _ = ui.open_modal(ids.root, |_: &mut ChassisState, _, _| {});
}

/// Writes the open project's debug configurations for the IDEs the workspace settings turn on.
/// Opening a project and the dialog's **OK** both run it.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// What happened, for the status bar; `None` when nothing was written and nothing went wrong,
/// or no project is open.
pub fn update_configurations(state: &mut ChassisState) -> Option<String> {
    let project = state.project.as_ref()?;

    let breakpoints = event_breakpoints::handlers(state);

    match ide_config::write(project, &state.settings.debugging, &breakpoints) {
        Ok(report) => report.describe(),
        Err(error) => Some(format!(
            "The debug configurations were not written: {error}"
        )),
    }
}

/// Saves what changed in the dialog, then writes the debug configurations again.  The status bar
/// says what happened.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn apply(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let ids = state.ids.debug_settings;
    let Ok(run) = chosen_run(ui.widgets(), &ids) else {
        return;
    };
    let debugging = chosen_debugging(ui.widgets(), &ids);
    let mut messages = Vec::new();

    if let Some(project) = state.project.as_mut()
        && project.package().run != run
    {
        messages.push(match project.set_run_settings(run) {
            Ok(()) => "Run settings saved".to_string(),
            Err(error) => format!("The run settings were not changed: {error}"),
        });
    }

    let hot_reload = chosen_hot_reload(ui.widgets(), &ids);

    if state.settings.debugging != debugging || state.settings.hot_reload != hot_reload {
        state.settings.debugging = debugging;
        state.settings.hot_reload = hot_reload;
        let _ = state.settings.save();
    }

    messages.extend(update_configurations(state));
    // The buttons follow the preferred IDE.
    app::refresh(ui, state);

    if messages.is_empty() {
        return;
    }

    state.message = messages.join("; ");
    app::refresh_status(ui.widgets(), state);
}

/// Makes Git share the run configurations (**Share with Git**), and says whether it now does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
fn share(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    let Some(project) = state.project.as_ref() else {
        return;
    };

    state.message = match ide_config::share_with_git(project) {
        Ok(true) => {
            state.debug_settings.ignored = false;
            ".gitignore now shares .idea/runConfigurations".to_string()
        }
        Ok(false) => "Another .gitignore still ignores .idea/runConfigurations".to_string(),
        Err(error) => format!(".gitignore was not changed: {error}"),
    };
    show_message(state, ui.widgets());
    app::refresh_status(ui.widgets(), state);
}
