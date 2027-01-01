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

//! # Hot reload: saving to the running application
//!
//! While an application Chassis started with **Run** is running, saving the project sends the
//! changed resource file to it, and its devtools agent swaps the changed forms into its windows,
//! keeping what was typed (`reload_form`).  The project's resource file holds the forms, the
//! strings, and the images together, so one reload carries every kind of change.
//!
//! Some changes need the application's code to change, which only a build does.  Before sending,
//! Chassis compares the code the application was built with to the code the change would
//! generate: the handlers its wiring connects, and the constants of its `ids` module.
//!
//! | The change | Path |
//! |---|---|
//! | A property, a layout, a string, an image | Reload: `Reloaded ContactDialog in 38 ms` |
//! | A new handler, such as `on_save_clicked` | Rebuild |
//! | A widget renamed while the code uses its old name | Rebuild |
//! | A new resource ID that the code uses | Rebuild |
//!
//! A rebuild is not sent: the status bar says `Rebuild needed: new handler on_save_clicked`, with
//! a **Rebuild** field that stops the application, builds it, and runs it again.
//!
//! ```mermaid
//! flowchart TD
//!     trigger["Save, or an edit with Live"] --> on{"Hot reload on, an application running?"}
//!     on -->|no| nothing[Nothing is sent]
//!     on -->|yes| classify[Compare the code with the build's]
//!     classify -->|"property, layout, string, image"| send["reload_form: the agent swaps the forms"]
//!     send --> status["Reloaded ContactDialog in 38 ms"]
//!     classify -->|"new handler, renamed widget, new ID used in code"| rebuild["Rebuild needed: …  [Rebuild]"]
//!     rebuild -->|"click, or Rebuild automatically"| run["Stop, build, and run again"]
//! ```
//!
//! **Run ▸ Debug Settings…** chooses when ([`Trigger`]): **Off**, **On save**, or **Live**, on
//! every edit in the designer; and whether to rebuild automatically when a change needs it
//! ([`HotReloadSettings`]).  They are kept with the workspace settings.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::event::{Event, EventTarget, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::form::FormFile;
use pushrod::form::codegen::generate_ids;
use pushrod::input::MouseButton;
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_widgets::status_bar::StatusBar;
use serde_json::{Value, json};

use super::client::Request;
use crate::app::{self, ChassisState};
use crate::build::restart::{self, Restart};
use crate::build::{self, Phase};
use crate::codegen::wiring::handler_names;
use crate::commands::CommandHost;
use crate::project::Project;

/// The text of the status bar field that rebuilds the application.
pub const REBUILD_LABEL: &str = "Rebuild";

/// The name of the file a Live reload writes the edited resource file to, in the folder of the
/// agent's connection file.
pub const LIVE_FILE: &str = "live.prsc";

/// When Chassis sends a change to the running application.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Trigger {
    /// Never: hot reload is off, and nothing is sent.
    Off,
    /// When the project is saved.
    #[default]
    OnSave,
    /// On every edit in the designer, and when the project is saved.
    Live,
}

impl Trigger {
    /// Every trigger, in the order the Debug Settings dialog lists them.
    pub const ALL: [Trigger; 3] = [Trigger::Off, Trigger::OnSave, Trigger::Live];

    /// Returns the name the settings file uses for the trigger.
    ///
    /// # Returns
    ///
    /// `off`, `save`, or `live`.
    pub fn key(self) -> &'static str {
        match self {
            Trigger::Off => "off",
            Trigger::OnSave => "save",
            Trigger::Live => "live",
        }
    }

    /// Returns the trigger's name for people.
    ///
    /// # Returns
    ///
    /// `Off`, `On save`, or `Live`.
    pub fn label(self) -> &'static str {
        match self {
            Trigger::Off => "Off",
            Trigger::OnSave => "On save",
            Trigger::Live => "Live",
        }
    }
}

/// How hot reload behaves: a part of the workspace settings, chosen in **Run ▸ Debug
/// Settings…**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotReloadSettings {
    /// When a change is sent; [`Trigger::Off`] turns hot reload off.
    pub trigger: Trigger,
    /// Whether a change that needs a rebuild rebuilds and restarts the application at once,
    /// instead of waiting for a click on **Rebuild**.
    pub rebuild_automatically: bool,
    /// Whether a rebuild brings the application back to the form, window, focus, and field
    /// values it had (see [`restart`]).  Off for an application that
    /// must start clean.
    pub fast_restart: bool,
}

impl Default for HotReloadSettings {
    /// Creates the defaults.
    ///
    /// # Returns
    ///
    /// **On save**, without rebuilding automatically, with fast restart.
    fn default() -> Self {
        Self {
            trigger: Trigger::default(),
            rebuild_automatically: false,
            fast_restart: true,
        }
    }
}

impl HotReloadSettings {
    /// Reads the settings from the workspace settings file's `hot_reload` object.
    ///
    /// # Arguments
    ///
    /// * `value` - The object; `None` when the file has none.
    ///
    /// # Returns
    ///
    /// The settings; a missing or unknown value is left at its default: **On save**, without
    /// rebuilding automatically.
    pub fn from_json(value: Option<&Value>) -> Self {
        let defaults = Self::default();
        let Some(value) = value else {
            return defaults;
        };
        let trigger = value.get("trigger").and_then(Value::as_str);

        Self {
            trigger: Trigger::ALL
                .into_iter()
                .find(|choice| Some(choice.key()) == trigger)
                .unwrap_or(defaults.trigger),
            rebuild_automatically: value
                .get("rebuild_automatically")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.rebuild_automatically),
            fast_restart: value
                .get("fast_restart")
                .and_then(Value::as_bool)
                .unwrap_or(defaults.fast_restart),
        }
    }

    /// Writes the settings as the workspace settings file's `hot_reload` object.
    ///
    /// # Returns
    ///
    /// The object.
    pub fn to_json(&self) -> Value {
        json!({
            "trigger": self.trigger.key(),
            "rebuild_automatically": self.rebuild_automatically,
            "fast_restart": self.fast_restart,
        })
    }
}

/// What the application's code depends on in the resource file: the handlers the generated
/// wiring connects, and the constants of the generated `ids` module.  A change that alters what
/// the code uses needs a build; any other change can be reloaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CodeShape {
    /// The handler functions wired to a widget's event, such as `on_ok_button_clicked`.
    handlers: BTreeSet<String>,
    /// The constants of the `ids` module, by module and number, such as `("contact_dialog", 1)`
    /// for `OK_BUTTON`.
    constants: BTreeMap<(String, u32), String>,
    /// The project's code that refers to the constants: the handler files and `src/main.rs`.
    code: String,
}

impl CodeShape {
    /// Reads what a project's code depends on, with a resource file that may differ from the one
    /// it saved.
    ///
    /// # Arguments
    ///
    /// * `project` - The project; its handler files are read as they are on disk.
    /// * `file` - The resource file.
    ///
    /// # Returns
    ///
    /// The shape.  A file whose IDs can't be generated has no constants: it can't be reloaded
    /// either, and the agent says why.
    pub(crate) fn of(project: &Project, file: &FormFile) -> Self {
        let names: BTreeSet<String> = handler_names(file, &app::registry_for(file))
            .into_iter()
            .map(|(_, name, _)| name)
            .collect();
        let handlers = project
            .handlers()
            .iter()
            .filter(|handler| handler.form.is_some() && names.contains(&handler.name))
            .map(|handler| handler.name.clone())
            .collect();
        let sources = project
            .forms()
            .iter()
            .filter(|form| form.has_handler_file)
            .map(|form| form.handler_file.clone())
            .chain([PathBuf::from("src/main.rs")]);
        let code = sources
            .filter_map(|path| project.read_string(path).ok())
            .collect::<Vec<_>>()
            .join("\n");

        Self {
            handlers,
            constants: generate_ids(file)
                .map(|ids| constants(&ids))
                .unwrap_or_default(),
            code,
        }
    }
}

/// Reads the constants of a generated `ids` module.
///
/// # Arguments
///
/// * `ids` - The module's source, as [`generate_ids`] writes it.
///
/// # Returns
///
/// Each constant's name, by its module and number.
fn constants(ids: &str) -> BTreeMap<(String, u32), String> {
    let mut module = String::new();
    let mut found = BTreeMap::new();

    for line in ids.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix("pub mod ")
            .and_then(|rest| rest.split_whitespace().next())
        {
            module = name.to_string();
        } else if let Some(rest) = line.strip_prefix("pub const ")
            && let Some((name, value)) = rest.split_once(':')
            && let Some(number) = value
                .rsplit_once('(')
                .and_then(|(_, number)| number.trim_end_matches([')', ';']).parse().ok())
        {
            found.insert((module.clone(), number), name.trim().to_string());
        }
    }

    found
}

/// Returns whether code uses a name, as a whole word.
///
/// # Arguments
///
/// * `code` - The code.
/// * `name` - The name, such as `OK_BUTTON`.
///
/// # Returns
///
/// `true` when the name appears with no letter, digit, or `_` on either side.
fn uses(code: &str, name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';

    code.match_indices(name).any(|(at, _)| {
        !code[..at].chars().next_back().is_some_and(part)
            && !code[at + name.len()..].chars().next().is_some_and(part)
    })
}

/// Returns whether code uses a widget by its ID constant, or has a handler named after it.
///
/// # Arguments
///
/// * `code` - The code.
/// * `constant` - The widget's ID constant, such as `OK_BUTTON`.
///
/// # Returns
///
/// `true` when the code names the constant, or defines a handler such as
/// `on_ok_button_clicked`.
fn uses_widget(code: &str, constant: &str) -> bool {
    let handler = format!("fn on_{}_", constant.to_ascii_lowercase());

    uses(code, constant) || code.contains(&handler)
}

/// Why a change needs a build before the application can show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebuildReason {
    /// A handler is wired that the application doesn't have.  Holds its name.
    NewHandler(String),
    /// A widget's ID constant was renamed, and the code still uses the old name.
    Renamed {
        /// The old constant, such as `OK_BUTTON`.
        old: String,
        /// The new constant, such as `SEND_BUTTON`.
        new: String,
    },
    /// The code uses an ID constant that the application's build did not have.  Holds the
    /// module and the constant, such as `strings::GREETING`.
    NewId(String),
}

impl fmt::Display for RebuildReason {
    /// Says what changed, for the status bar.
    ///
    /// # Arguments
    ///
    /// * `f` - Where the text goes.
    ///
    /// # Returns
    ///
    /// The result of writing, such as `new handler on_save_clicked`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RebuildReason::NewHandler(name) => write!(f, "new handler {name}"),
            RebuildReason::Renamed { old, new } => {
                write!(f, "{old} renamed to {new} while the code uses {old}")
            }
            RebuildReason::NewId(name) => write!(f, "new ID {name} used in code"),
        }
    }
}

/// Finds why the code the application was built with can't show a change.
///
/// # Arguments
///
/// * `built` - What the application was built with.
/// * `now` - What the change would generate.
///
/// # Returns
///
/// The reasons for a build; empty when the change can be reloaded.
pub(crate) fn classify(built: &CodeShape, now: &CodeShape) -> Vec<RebuildReason> {
    let mut reasons: Vec<RebuildReason> = now
        .handlers
        .difference(&built.handlers)
        .map(|name| RebuildReason::NewHandler(name.clone()))
        .collect();

    for (key, new) in &now.constants {
        match built.constants.get(key) {
            Some(old) if old != new && uses_widget(&now.code, old) => {
                reasons.push(RebuildReason::Renamed {
                    old: old.clone(),
                    new: new.clone(),
                });
            }
            Some(_) => {}
            None if !built.constants.values().any(|old| old == new) && uses(&now.code, new) => {
                reasons.push(RebuildReason::NewId(format!("{}::{new}", key.0)));
            }
            None => {}
        }
    }

    reasons
}

/// What the running application has, as hot reload knows it.
#[derive(Debug, Clone, Default)]
pub struct HotReload {
    /// What its code was built with; `None` while no application runs.
    built: Option<CodeShape>,
    /// The resource file it shows; `None` when it is not known.
    sent: Option<FormFile>,
    /// Why it needs a rebuild; empty when it doesn't.
    rebuild: Vec<RebuildReason>,
    /// A rebuild stopped the application, and runs it again once it has ended.
    restarting: bool,
    /// What the rebuild carries to the application it starts.
    pub restart: Restart,
}

impl HotReload {
    /// Returns why the application needs a rebuild.
    ///
    /// # Returns
    ///
    /// The reasons; empty when its code can show every change.
    pub fn rebuild_reasons(&self) -> &[RebuildReason] {
        &self.rebuild
    }
}

/// What a reload sends: the file that was saved, or the file as edited.
#[derive(Debug, Clone, PartialEq)]
pub enum ReloadSource {
    /// The project's resource file on disk, which the application reads.
    Saved(PathBuf),
    /// The resource file's bytes, as edited and not saved.
    Edited(Vec<u8>),
}

/// What the application made of a reload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reloaded {
    /// The forms swapped into its windows.
    pub forms: Vec<String>,
    /// From sending the file to the last window's answer.
    pub elapsed: Duration,
}

/// Asks, from a callback that has no `Ui` handle, for the application to be rebuilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RebuildRequested;

/// Remembers what the application that has just started was built with.
///
/// # Arguments
///
/// * `state` - The application state; its project is the one that runs.
pub(crate) fn started(state: &mut ChassisState) {
    let project = state.project.as_ref();

    state.hot_reload = HotReload {
        built: project.and_then(|project| Some(CodeShape::of(project, project.resource_file()?))),
        sent: project.and_then(|project| project.resource_file().cloned()),
        rebuild: Vec::new(),
        restarting: false,
        restart: std::mem::take(&mut state.hot_reload.restart),
    };
}

/// Forgets the application, which has ended.  A rebuild waiting for it to end is kept.
///
/// # Arguments
///
/// * `state` - The application state.
pub(crate) fn ended(state: &mut ChassisState) {
    let restart = std::mem::take(&mut state.hot_reload.restart);

    state.hot_reload = HotReload {
        restarting: state.hot_reload.restarting,
        // A snapshot still waiting stays for the build that is coming; one not answered is lost.
        restart: restart.ended(),
        ..HotReload::default()
    };
}

/// Sends the project, just saved, to the running application, unless hot reload is off.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub(crate) fn saved(state: &mut ChassisState, host: &mut impl CommandHost) {
    if state.settings.hot_reload.trigger == Trigger::Off {
        return;
    }

    let Some(project) = state.project.as_ref() else {
        return;
    };
    let (Some(file), Some(path)) = (project.resource_file(), project.resource_path()) else {
        return;
    };
    let source = ReloadSource::Saved(project.root().join(path));

    send(state, host, file.clone(), source);
}

/// Sends the resource file, just edited, to the running application when the trigger is
/// [`Trigger::Live`].  An edit that leaves the file as the application has it, such as one in
/// the Code tab, sends nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
pub(crate) fn edited(state: &mut ChassisState, host: &mut impl CommandHost) {
    // Most edits happen with no application to send them to.
    if state.settings.hot_reload.trigger != Trigger::Live || state.hot_reload.built.is_none() {
        return;
    }

    let Some(file) = state.resources.clone() else {
        return;
    };
    let Ok(bytes) = file.to_bytes() else {
        // A file that can't be written can't be sent; saving says why.
        return;
    };

    send(state, host, file, ReloadSource::Edited(bytes));
}

/// Classifies a change and sends it, or says that a rebuild is needed.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The engine or a `Ui` handle.
/// * `file` - The resource file with the change.
/// * `source` - How the application gets it.
fn send(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    file: FormFile,
    source: ReloadSource,
) {
    let (Some(built), Some(project)) = (&state.hot_reload.built, &state.project) else {
        return;
    };

    if state.live.app().is_none() {
        return;
    }

    let reasons = classify(built, &CodeShape::of(project, &file));

    if let Some(first) = reasons.first() {
        let more = match reasons.len() {
            1 => String::new(),
            count => format!(" and {} more", count - 1),
        };

        state.message = format!("Rebuild needed: {first}{more}");
        state.hot_reload.rebuild = reasons;
        app::refresh_status(host.widgets(), state);

        if state.settings.hot_reload.rebuild_automatically {
            state
                .build
                .sender()
                .post(EventTarget::ApplicationOnly, RebuildRequested);
        }

        return;
    }

    let shown = !state.hot_reload.rebuild.is_empty();

    state.hot_reload.rebuild.clear();

    if shown {
        app::refresh_status(host.widgets(), state);
    }

    if state.hot_reload.sent.as_ref() != Some(&file) {
        state.hot_reload.sent = Some(file);
        state.live.ask(Request::Reload(source));
    }
}

/// Says in the status bar how a reload went.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache.
/// * `outcome` - What the application reloaded, or why it refused.
pub(crate) fn receive(
    state: &mut ChassisState,
    cache: &mut WidgetCache,
    outcome: &Result<Reloaded, String>,
) {
    state.message = match outcome {
        Ok(reloaded) => format!(
            "Reloaded {} in {} ms",
            reloaded.forms.join(", "),
            reloaded.elapsed.as_millis()
        ),
        Err(reason) => {
            // It still shows what it had: send the next change whole.
            state.hot_reload.sent = None;
            format!("Hot reload failed: {reason}")
        }
    };
    app::refresh_status(cache, state);
}

/// Returns the text of the status bar field that rebuilds the application.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// [`REBUILD_LABEL`] while a change needs a rebuild; `None` otherwise.
pub(crate) fn status_field(state: &ChassisState) -> Option<&'static str> {
    (!state.hot_reload.rebuild.is_empty()).then_some(REBUILD_LABEL)
}

/// Returns the status bar field that rebuilds the application.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `state` - The application state.
///
/// # Returns
///
/// The field, the one before the message; `None` while no change needs a rebuild.
pub fn button(cache: &WidgetCache, state: &ChassisState) -> Option<WidgetId> {
    status_field(state)?;

    let fields = cache.get_as::<StatusBar>(state.ids.status_bar)?.fields();

    fields.len().checked_sub(2).map(|index| fields[index])
}

/// Rebuilds the application: stops it, then builds and runs it again, as **Run** does.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub(crate) fn rebuild(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    match state.build.phase {
        Phase::Running => {
            state.hot_reload.restarting = true;
            state.message = "Rebuilding…".to_string();
            app::refresh_status(ui.widgets(), state);

            // With a snapshot asked, the application stops when it arrives.
            if !restart::begin(state) {
                build::stop(state);
            }
        }
        Phase::Idle => build::run(state, ui),
        // It is building already.
        _ => {}
    }
}

/// Runs the application again after a rebuild stopped it.  **Run**'s end calls it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
pub(crate) fn finished(state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
    if std::mem::take(&mut state.hot_reload.restarting) {
        build::run(state, ui);
    }
}

/// Makes a click on the **Rebuild** field rebuild the application, as does a change that needs
/// it when the settings rebuild automatically.
///
/// # Arguments
///
/// * `engine` - The engine.
pub(crate) fn connect(engine: &mut Engine<ChassisState>) {
    engine.on_custom::<RebuildRequested, _>(|state, ui, _, _| {
        if !state.hot_reload.rebuild.is_empty() {
            rebuild(state, ui);
        }
    });
    engine.add_event_filter(
        FilterTarget::Subtree(ROOT_WIDGET_ID),
        |state: &mut ChassisState, ui, event| {
            if let Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } = event
                && let Some(field) = button(ui.widgets(), state)
                && ui
                    .widgets()
                    .visible_rect(field)
                    .is_some_and(|rect| rect.contains(position.x, position.y))
            {
                rebuild(state, ui);
                return Propagation::Stop;
            }

            Propagation::Continue
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(handlers: &[&str], constants: &[(&str, u32, &str)], code: &str) -> CodeShape {
        CodeShape {
            handlers: handlers.iter().map(|name| name.to_string()).collect(),
            constants: constants
                .iter()
                .map(|(module, number, name)| ((module.to_string(), *number), name.to_string()))
                .collect(),
            code: code.to_string(),
        }
    }

    #[test]
    fn a_change_the_code_does_not_see_is_reloaded() {
        let built = shape(&["on_ok_button_clicked"], &[("main", 1, "OK_BUTTON")], "");
        // A new widget, and a new string, that no code uses.
        let now = shape(
            &["on_ok_button_clicked"],
            &[
                ("main", 1, "OK_BUTTON"),
                ("main", 2, "LABEL"),
                ("strings", 1, "HELLO"),
            ],
            "fn on_ok_button_clicked() {}",
        );

        assert_eq!(classify(&built, &now), []);
    }

    #[test]
    fn a_new_handler_needs_a_rebuild() {
        let built = shape(&[], &[], "");
        let now = shape(&["on_save_clicked"], &[], "");

        assert_eq!(
            classify(&built, &now),
            [RebuildReason::NewHandler("on_save_clicked".into())]
        );
        assert_eq!(
            classify(&built, &now)[0].to_string(),
            "new handler on_save_clicked"
        );
    }

    #[test]
    fn a_rename_needs_a_rebuild_only_while_the_code_uses_the_old_name() {
        let built = shape(&[], &[("main", 1, "OK_BUTTON")], "");
        let used = shape(&[], &[("main", 1, "SEND_BUTTON")], "ids::main::OK_BUTTON");
        let unused = shape(&[], &[("main", 1, "SEND_BUTTON")], "OK_BUTTONS");

        assert_eq!(
            classify(&built, &used),
            [RebuildReason::Renamed {
                old: "OK_BUTTON".into(),
                new: "SEND_BUTTON".into()
            }]
        );
        assert_eq!(classify(&built, &unused), []);

        let handler = shape(
            &[],
            &[("main", 1, "SEND_BUTTON")],
            "pub fn on_ok_button_clicked() {}",
        );

        assert_eq!(
            classify(&built, &handler).len(),
            1,
            "its handler is named after it"
        );
    }

    #[test]
    fn a_new_id_needs_a_rebuild_only_when_the_code_uses_it() {
        let built = shape(&[], &[], "");
        let used = shape(&[], &[("strings", 3, "GREETING")], "ids::strings::GREETING");
        let unused = shape(&[], &[("strings", 3, "GREETING")], "");

        assert_eq!(
            classify(&built, &used),
            [RebuildReason::NewId("strings::GREETING".into())]
        );
        assert_eq!(classify(&built, &unused), []);
    }

    #[test]
    fn a_widget_that_moves_to_another_number_is_not_new() {
        let built = shape(&[], &[("main", 1, "OK_BUTTON")], "");
        let now = shape(&[], &[("main", 2, "OK_BUTTON")], "OK_BUTTON");

        assert_eq!(classify(&built, &now), []);
    }

    #[test]
    fn the_constants_are_read_from_the_generated_ids() {
        let ids = "pub mod forms {\n    pub const MAIN: FormId = FormId(1);\n}\n\
                   pub mod main {\n    use pushrod::form::FormIndex;\n\n    \
                   /// Object 1 of form `Main`.\n    pub const OK_BUTTON: FormIndex = FormIndex(1);\n}\n";

        assert_eq!(
            constants(ids),
            BTreeMap::from([
                (("forms".to_string(), 1), "MAIN".to_string()),
                (("main".to_string(), 1), "OK_BUTTON".to_string()),
            ])
        );
    }

    #[test]
    fn a_name_is_used_only_as_a_whole_word() {
        assert!(uses("ids::main::OK_BUTTON)", "OK_BUTTON"));
        assert!(uses("OK_BUTTON", "OK_BUTTON"));
        assert!(!uses("MY_OK_BUTTON", "OK_BUTTON"));
        assert!(!uses("OK_BUTTON2", "OK_BUTTON"));
    }

    #[test]
    fn the_settings_survive_a_round_trip_and_default_to_on_save() {
        assert_eq!(
            HotReloadSettings::from_json(None),
            HotReloadSettings {
                trigger: Trigger::OnSave,
                rebuild_automatically: false,
                fast_restart: true,
            }
        );

        for trigger in Trigger::ALL {
            let settings = HotReloadSettings {
                trigger,
                rebuild_automatically: true,
                fast_restart: false,
            };

            assert_eq!(
                HotReloadSettings::from_json(Some(&settings.to_json())),
                settings
            );
        }

        assert_eq!(
            HotReloadSettings::from_json(Some(&json!({ "trigger": "sometimes" }))).trigger,
            Trigger::OnSave
        );
        assert_eq!(Trigger::ALL.map(Trigger::label), ["Off", "On save", "Live"]);
    }
}
