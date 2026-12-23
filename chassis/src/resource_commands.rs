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

//! # Resource commands
//!
//! The **Project** menu's resource commands, which work on the project drawer:
//!
//! | Command | What it does |
//! |---|---|
//! | **Add Form…** … **Add File…** | asks for a name ([name prompt](crate::name_prompt)) and adds an empty resource of that kind |
//! | **Add Derived Form…** | asks for a name and adds a form derived from the open form ([`inheritance`](crate::designer::inheritance)) |
//! | **Rename…** (F2) | asks for the selected resource's new name |
//! | **Duplicate** | copies the selected resource as `<name>Copy` (or `<NAME>_COPY`) |
//! | **Delete Resource…** | asks first; for a form, says that its handler file is kept |
//! | **Copy ID Constant** | puts the selected resource's generated constant, such as `ids::images::LOGO`, on the clipboard |
//!
//! The Strings editor's **Add Language** uses the same prompt for a language tag
//! ([`NameRequest::AddLanguage`]).
//!
//! Every change is one [`ResourceEdit`] on Pushrod's undo stack, so **Undo** and **Redo** take
//! it back and bring it again.  The rules for names and IDs are in
//! [`crate::project::resources`]; the files on disk follow on **Save**.
//!
//! ```mermaid
//! flowchart LR
//!     cmd[Add or Rename] --> prompt[Name prompt]
//!     prompt -->|typing| check[validate_name: OK enabled or message]
//!     prompt -->|OK| edit[ResourceEdit pushed]
//!     dup[Duplicate] --> edit
//!     del[Delete Resource] --> confirm[Alert: Delete or Cancel] -->|Delete| edit
//!     edit --> install[Drawer, open form, selection, modified]
//!     undo[Undo or Redo] --> install
//! ```

use std::path::Path;

use pushrod::engine::Ui;
use pushrod::form::FormFile;
use pushrod::undo::Command as UndoCommand;
use pushrod::widget::{ROOT_WIDGET_ID, WidgetId};
use pushrod_widgets::alert::{AlertExt, AlertKind};

use crate::app::{self, ChassisState, OpenForm};
use crate::commands::{Command, CommandHost};
use crate::name_prompt;
use crate::project::languages;
use crate::project::resources::{self, ResourceError, ResourceKind, id_constant, validate_name};
use crate::project::{HANDLERS_DIR, form_module};
use crate::project_drawer;

/// What the name prompt is asking for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameRequest {
    /// A new resource of this kind.
    Add(ResourceKind),
    /// A new form derived from the form of this name.
    AddDerived(String),
    /// A new name for this resource.
    Rename(ResourceKind, String),
    /// The tag of a new language for the string table, such as `fr`
    /// ([`languages`]).
    AddLanguage,
}

impl NameRequest {
    /// Returns the kind of resource being named.
    ///
    /// # Returns
    ///
    /// The kind.
    pub fn kind(&self) -> ResourceKind {
        match self {
            NameRequest::Add(kind) | NameRequest::Rename(kind, _) => *kind,
            NameRequest::AddDerived(_) => ResourceKind::Forms,
            NameRequest::AddLanguage => ResourceKind::Strings,
        }
    }

    /// Returns the prompt's title.
    ///
    /// # Returns
    ///
    /// `Add string`, `Add form derived from BaseDialog`, `Rename string SAVE_FAILED`, or
    /// `Add language`.
    pub fn title(&self) -> String {
        match self {
            NameRequest::Add(kind) => format!("Add {}", kind.noun()),
            NameRequest::AddDerived(base) => format!("Add form derived from {base}"),
            NameRequest::Rename(kind, old) => format!("Rename {} {old}", kind.noun()),
            NameRequest::AddLanguage => "Add language".to_string(),
        }
    }

    /// Checks a name for this request.
    ///
    /// # Arguments
    ///
    /// * `file` - The resource file.
    /// * `name` - The name typed.
    ///
    /// # Returns
    ///
    /// `Ok(())` when the name can be used.
    ///
    /// # Errors
    ///
    /// A [`ResourceError`] saying why it cannot.
    pub fn check(&self, file: &FormFile, name: &str) -> Result<(), ResourceError> {
        match self {
            NameRequest::Add(kind) => validate_name(file, *kind, name, None),
            NameRequest::AddDerived(_) => validate_name(file, ResourceKind::Forms, name, None),
            NameRequest::Rename(kind, old) => validate_name(file, *kind, name, Some(old)),
            NameRequest::AddLanguage => languages::validate_language(file, name),
        }
    }
}

/// One undoable change to the resource file: the whole file before and after, and the entry
/// to select in the drawer afterwards.
#[derive(Debug, Clone)]
pub struct ResourceEdit {
    /// What the change was, such as `Rename string SAVE_FAILED`.
    pub description: String,
    /// The file before the change.
    pub before: FormFile,
    /// The file after the change.
    pub after: FormFile,
    /// The entry to select after the change (and after a redo); `None` for none.
    pub select: Option<(ResourceKind, String)>,
    /// The entry that was selected before the change, selected again by an undo.
    pub selected_before: Option<(ResourceKind, String)>,
}

impl UndoCommand<ChassisState> for ResourceEdit {
    /// Returns what the change was.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> String {
        self.description.clone()
    }

    /// Makes the change: installs the file after it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn apply(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        install(state, ui, self.after.clone(), self.select.clone());
    }

    /// Takes the change back: installs the file before it.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    fn revert(&mut self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        install(state, ui, self.before.clone(), self.selected_before.clone());
    }
}

/// Returns the kind of resource an Add command adds.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// The kind, or `None` if `command` is not an Add command.
pub fn add_kind(command: Command) -> Option<ResourceKind> {
    match command {
        Command::AddForm => Some(ResourceKind::Forms),
        Command::AddMenu => Some(ResourceKind::Menus),
        Command::AddString => Some(ResourceKind::Strings),
        Command::AddImage => Some(ResourceKind::Images),
        Command::AddIcon => Some(ResourceKind::Icons),
        Command::AddFile => Some(ResourceKind::Files),
        _ => None,
    }
}

/// Returns whether a command is one of the resource commands this module runs.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// `true` for the Add commands (with Add Derived Form), Rename, Duplicate, Delete Resource, and
/// Copy ID Constant.
pub fn handles(command: Command) -> bool {
    add_kind(command).is_some()
        || matches!(
            command,
            Command::AddDerivedForm
                | Command::RenameResource
                | Command::DuplicateResource
                | Command::DeleteResource
                | Command::CopyIdConstant
        )
}

/// Runs a resource command.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `command` - The command; others are ignored.
pub fn run(state: &mut ChassisState, ui: &mut Ui<ChassisState>, command: Command) {
    state.last_command = Some(command);

    if state.resources.is_none() {
        return;
    }

    if let Some(kind) = add_kind(command) {
        ask_name(state, ui, NameRequest::Add(kind));
        return;
    }

    if command == Command::AddDerivedForm {
        // The open form is the base.
        if let Some(base) = state.status.form.as_ref().map(|form| form.name.clone()) {
            ask_name(state, ui, NameRequest::AddDerived(base));
        }

        return;
    }

    let Some((kind, name)) = state.drawer_selection.clone() else {
        return;
    };

    match command {
        Command::RenameResource => ask_name(state, ui, NameRequest::Rename(kind, name)),
        Command::DuplicateResource => duplicate(state, ui, kind, &name),
        Command::DeleteResource => confirm_delete(state, ui, kind, &name),
        Command::CopyIdConstant => copy_id_constant(state, ui, kind, &name),
        _ => {}
    }
}

/// Opens the name prompt for a request.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `request` - What is being named.
pub fn ask_name(state: &mut ChassisState, ui: &mut Ui<ChassisState>, request: NameRequest) {
    let ids = state.ids.name_prompt;

    if ui.widgets().top_modal().is_some() {
        return;
    }

    let window = ui
        .widgets()
        .get(ROOT_WIDGET_ID)
        .map_or_else(app::window_size, |root| root.get_size());
    let start = match &request {
        NameRequest::Add(_) | NameRequest::AddDerived(_) | NameRequest::AddLanguage => {
            String::new()
        }
        NameRequest::Rename(_, old) => old.clone(),
    };

    name_prompt::show(ui.widgets(), &ids, window, &request.title(), &start);
    state.name_request = Some(request);
    name_changed(state, ui);

    if ui
        .open_modal(ids.root, |state: &mut ChassisState, ui, by| {
            name_dismissed(state, ui, by);
        })
        .is_err()
    {
        state.name_request = None;
    }
}

/// Checks the name as it is typed: shows why it cannot be used, and enables **OK** only when it
/// can.  An empty name disables **OK** without a message.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window, or the engine.
pub fn name_changed(state: &mut ChassisState, ui: &mut impl CommandHost) {
    let ids = state.ids.name_prompt;
    let (Some(request), Some(file)) = (&state.name_request, &state.resources) else {
        return;
    };
    let name = name_prompt::text(ui.widgets(), &ids);
    let result = request.check(file, &name);
    let message = match (&result, name.is_empty()) {
        (_, true) => Some(String::new()),
        (Ok(()), false) => None,
        (Err(error), false) => Some(error.to_string()),
    };

    name_prompt::set_message(ui.widgets(), &ids, message.as_deref());
}

/// Runs when the name prompt closes: **OK** adds or renames, **Cancel** does nothing.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `by` - The button that closed the prompt.
pub fn name_dismissed(state: &mut ChassisState, ui: &mut Ui<ChassisState>, by: WidgetId) {
    let Some(request) = state.name_request.take() else {
        return;
    };

    if by != state.ids.name_prompt.ok {
        return;
    }

    let name = name_prompt::text(ui.widgets(), &state.ids.name_prompt);
    let Some(mut file) = state.resources.clone() else {
        return;
    };
    let result = match &request {
        NameRequest::Add(kind) => resources::add(&mut file, *kind, &name).map(|_| ()),
        NameRequest::AddDerived(base) => {
            crate::designer::inheritance::derive_form(&mut file, base, &name).map(|_| ())
        }
        NameRequest::Rename(kind, old) => resources::rename(&mut file, *kind, old, &name),
        NameRequest::AddLanguage => languages::add_language(&mut file, &name),
    };

    match result {
        Ok(()) if request == NameRequest::AddLanguage => {
            // The new column is the one a double-click edits, and the designer shows it.
            push_edit(state, ui, format!("Add language {name}"), file, None);
            app::set_preview_language(state, ui, Some(name));
        }
        Ok(()) => {
            let kind = request.kind();

            push_edit(state, ui, request.title(), file, Some((kind, name)));
        }
        Err(error) => report(state, ui, &error.to_string()),
    }
}

/// Duplicates a resource and selects the copy.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name.
fn duplicate(state: &mut ChassisState, ui: &mut Ui<ChassisState>, kind: ResourceKind, name: &str) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };

    match resources::duplicate(&mut file, kind, name) {
        Ok(copy) => push_edit(
            state,
            ui,
            format!("Duplicate {} {name}", kind.noun()),
            file,
            Some((kind, copy)),
        ),
        Err(error) => report(state, ui, &error.to_string()),
    }
}

/// Returns the handler file a form has on disk.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The form's name.
///
/// # Returns
///
/// The path relative to the project, such as `src/forms/contact_dialog.rs`, or `None` if the
/// form has no handler file.
pub fn handler_file(state: &ChassisState, form: &str) -> Option<String> {
    let project = state.project.as_ref()?;
    let rel = Path::new(HANDLERS_DIR).join(format!("{}.rs", form_module(form)));

    project
        .has_file(&rel)
        .then(|| rel.to_string_lossy().replace('\\', "/"))
}

/// Returns what the delete confirmation says under its title.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name.
///
/// # Returns
///
/// For a form, what happens to its handler file; for the other kinds, that the ID is retired.
pub fn delete_message(state: &ChassisState, kind: ResourceKind, name: &str) -> String {
    match kind {
        ResourceKind::Forms => match handler_file(state, name) {
            Some(path) => {
                format!("Its handler file {path} is kept: Chassis never deletes your code.")
            }
            None => "It has no handler file. Its ID is never reused.".to_string(),
        },
        _ => "Its ID is never reused. Undo brings it back.".to_string(),
    }
}

/// Asks before deleting a resource, then deletes it.  A resource still used by an icon, an
/// alert, or a widget is not deleted, and the status bar says why; for a string, a warning also
/// lists everything that uses it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name.
pub fn confirm_delete(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    kind: ResourceKind,
    name: &str,
) {
    let Some(file) = &state.resources else {
        return;
    };
    let users = resources::users(file, kind, name);

    if !users.is_empty() {
        let message = format!(
            "{name} is used by {}; change or delete that first",
            users.join(", ")
        );

        report(state, ui, &message);

        // A string can be used by many alerts and widgets, so a warning lists them all.
        if kind != ResourceKind::Strings {
            return;
        }

        let title = format!("The {} {name} is in use", kind.noun());
        let message = in_use_message(&users);
        let alert = ui.alert(
            AlertKind::Warning,
            &title,
            &message,
            &["OK"],
            0,
            |_: &mut ChassisState, _, _| {},
        );

        app::float(ui, alert.id());
        return;
    }

    let title = format!("Delete the {} {name}?", kind.noun());
    let message = delete_message(state, kind, name);
    let name = name.to_string();
    let alert = ui.alert(
        AlertKind::Warning,
        &title,
        &message,
        &["Delete", "Cancel"],
        1,
        move |state: &mut ChassisState, ui, choice| {
            if choice == 0 {
                delete(state, ui, kind, &name);
            }
        },
    );

    app::float(ui, alert.id());
}

/// Returns what the warning about deleting a resource in use says under its title.
///
/// # Arguments
///
/// * `users` - What uses it, as [`resources::users`] describes them.
///
/// # Returns
///
/// The message: what uses it, and what to do first.  The alert wraps it onto two lines.
pub fn in_use_message(users: &[String]) -> String {
    format!(
        "Used by {}. Change or delete those first.",
        users.join(", ")
    )
}

/// Deletes a resource.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name.
pub fn delete(state: &mut ChassisState, ui: &mut Ui<ChassisState>, kind: ResourceKind, name: &str) {
    let Some(mut file) = state.resources.clone() else {
        return;
    };

    match resources::delete(&mut file, kind, name) {
        Ok(()) => push_edit(
            state,
            ui,
            format!("Delete {} {name}", kind.noun()),
            file,
            None,
        ),
        Err(error) => report(state, ui, &error.to_string()),
    }
}

/// Puts a resource's generated ID constant on the clipboard, and says so in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name.
pub fn copy_id_constant(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    kind: ResourceKind,
    name: &str,
) {
    match id_constant(kind, name) {
        Ok(constant) => {
            host.widgets().set_clipboard_text(constant.clone());
            report(state, host, &format!("Copied {constant}"));
        }
        Err(error) => report(state, host, &error.to_string()),
    }
}

/// Shows a message in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `message` - The message.
fn report(state: &mut ChassisState, host: &mut impl CommandHost, message: &str) {
    state.message = message.to_string();
    app::refresh_status(host.widgets(), state);
}

/// Pushes a change onto the undo stack, which applies it.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `description` - What the change is.
/// * `after` - The resource file after the change.
/// * `select` - The entry to select afterwards.
pub fn push_edit(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    description: String,
    after: FormFile,
    select: Option<(ResourceKind, String)>,
) {
    let Some(before) = state.resources.clone() else {
        return;
    };
    let edit = ResourceEdit {
        description,
        before,
        after,
        select,
        selected_before: state.drawer_selection.clone(),
    };

    state.message.clear();
    ui.push_command(edit, state);
    sync_history(state, ui);
}

/// Tells the commands about the undo history.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
pub fn sync_history(state: &mut ChassisState, host: &mut impl CommandHost) {
    let (can_undo, can_redo) = host.history();

    app::set_history(state, host, can_undo, can_redo);
}

/// Makes a resource file the one being edited: the drawer shows it, the open form stays open
/// (followed by its ID, so a rename keeps it open under its new name) or, if it is gone, the
/// first form opens, an entry is selected, and the project is marked modified.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `file` - The resource file.
/// * `select` - The entry to select; `None` to leave the open form selected.
pub fn install(
    state: &mut ChassisState,
    host: &mut impl CommandHost,
    file: FormFile,
    select: Option<(ResourceKind, String)>,
) {
    let open_id = state
        .status
        .form
        .as_ref()
        .zip(state.resources.as_ref())
        .and_then(|(form, old)| old.form(&form.name).map(|f| f.id));
    let form = open_id
        .and_then(|id| file.form_by_id(id))
        .or_else(|| file.forms.first())
        .map(|entry| OpenForm {
            name: entry.name.clone(),
            widgets: app::count_widgets(&file, entry.root),
        });

    state.vcs = state
        .project
        .as_ref()
        .and_then(|project| app::read_vcs(project, Some(&file)));
    project_drawer::show_with(
        host.widgets(),
        &state.ids.project_drawer,
        state.status.resource_file.as_deref(),
        Some(&file),
        state.vcs.as_ref(),
    );
    state.resources = Some(file);
    app::set_open_form(state, host, form);

    if let Some((kind, name)) = &select {
        project_drawer::select_entry(host.widgets(), &state.ids.project_drawer, *kind, name);
    }

    sync_selection(state, host);
    app::set_modified(state, host, true);
}

/// Reads the drawer's selection into the state, and enables or disables the commands that need
/// one.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
pub fn sync_selection(state: &mut ChassisState, host: &mut impl CommandHost) {
    state.drawer_selection = project_drawer::selection(host.widgets(), &state.ids.project_drawer);
    app::refresh(host, state);
}
