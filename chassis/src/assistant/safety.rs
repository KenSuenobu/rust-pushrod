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

//! # Assistant safety
//!
//! What an assistant does not do without the person:
//!
//! * **Destructive calls ask first.**  Deleting a form or another resource
//!   (`project.delete_resource`), deleting a widget that holds others, or replacing a form's
//!   widgets when some hold others opens an alert that names the assistant and what would go
//!   (`destroys`); the call waits for the answer.  **Delete** runs it, listed under the call in
//!   the Assistant panel; **Cancel** (the default) tells the assistant the person declined.
//!   Whether it asks is the person's **Confirm destructive actions**
//!   ([`AssistantPolicy::confirms`](super::policy::AssistantPolicy::confirms)).
//! * **Only the open project.**  Forms, handlers, and resources are named, and found inside the
//!   open project; `read_file` reads the project's folder and those the person listed
//!   ([`AssistantPolicy::folder_of`](super::policy::AssistantPolicy::folder_of)).  The commands
//!   that would open another project (**New**, **New from Template**, **Open**), and **Run** (the
//!   application itself), are always refused ([`refusal`]).  The `build` tool runs the project's
//!   build, or a command the person listed.
//! * **Only the person ends Chassis or saves held changes.**  **Quit** is refused, and so is
//!   **Save** while changes wait for review: held changes reach the project file only after
//!   **Apply**.
//!
//! ```mermaid
//! flowchart LR
//!     call[Tool call] --> outside{Opens another project, runs the app, quits, or saves held changes?}
//!     outside -->|yes| refused[Refused, with the reason]
//!     outside -->|no| destructive{Deletes a form, a widget tree, or a resource?}
//!     destructive -->|yes, and the policy confirms| ask[Alert: Delete or Cancel]
//!     ask -->|Delete| run
//!     ask -->|Cancel| declined[The assistant is told the person declined]
//!     destructive -->|no| run[The tool runs]
//! ```

use pushrod::cache::WidgetCache;
use pushrod::engine::Ui;
use pushrod::form::FormFile;
use pushrod::undo::Command as UndoCommand;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use serde_json::{Value, json};

use super::server::{ToolCall, ToolReply};
use super::tools_view::selected_objects;
use super::tools_write::{self, undo_name};
use super::{activity, panel, policy, review};
use crate::app::{self, ChassisState, Command};
use crate::commands::catalog::{Change, DELETE_WIDGET, Outcome, find_widget, name_of};
use crate::editors::references::widget_name;
use crate::project::resources::{self, ResourceKind};
use crate::resource_commands::{self, ResourceEdit};

/// The commands an assistant may never run: they open another project, run the application,
/// or end Chassis.
const OUTSIDE: [Command; 5] = [
    Command::New,
    Command::NewFromTemplate,
    Command::Open,
    Command::Run,
    Command::Quit,
];

/// The commands that delete a resource: a client's are run by [`delete`], not by the menu's own
/// command, which asks in an alert of its own.
const DESTRUCTIVE: [Command; 1] = [Command::DeleteResource];

/// The menu commands that delete the selected widgets.
const DELETE_SELECTED: [Command; 2] = [Command::Delete, Command::Cut];

/// The alert's buttons, left to right.
const BUTTONS: [&str; 2] = ["Delete", "Cancel"];

/// The position of **Delete** in [`BUTTONS`].
const DELETE_CHOICE: usize = 0;

/// The position of **Cancel** in [`BUTTONS`], the default.
const CANCEL_CHOICE: usize = 1;

/// Returns why a tool is refused: it reaches outside the open project, runs anything but the
/// project's build, ends Chassis, or saves while changes wait for the person's review.
///
/// # Arguments
///
/// * `tool` - The tool's name, such as `file.open`.
/// * `review_pending` - Whether changes are waiting for review; `file.save` is refused then,
///   so held changes never reach the project file before **Apply** or **Discard**.
///
/// # Returns
///
/// The reason the assistant is told; `None` when the tool may run.
pub fn refusal(tool: &str, review_pending: bool) -> Option<String> {
    if review_pending && tool == name_of(Command::Save) {
        return Some(format!(
            "`{tool}` is not available while changes wait for the person's review: they are \
             saved once the person applies them"
        ));
    }

    let command = OUTSIDE.iter().find(|&&command| name_of(command) == tool)?;
    let what = match command {
        Command::Run => "it runs the application; use `build` to check that the project compiles",
        Command::Quit => "it ends Chassis; only the person may quit",
        _ => "it would leave the open project; an assistant works on the open project only",
    };

    Some(format!("`{tool}` is not available to an assistant: {what}"))
}

/// Returns whether a tool deletes a resource, whatever its arguments.  Its deletion is never made
/// again from its arguments: see [`activity::undo`].
///
/// # Arguments
///
/// * `tool` - The tool's name.
///
/// # Returns
///
/// `true` for `project.delete_resource`.
pub fn is_destructive(tool: &str) -> bool {
    DESTRUCTIVE.iter().any(|&command| name_of(command) == tool)
}

/// What a call would delete, for the alert that asks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deletion {
    /// What goes, such as `the form AboutDialog`.
    what: String,
    /// What the person should know about it.
    message: String,
    /// The arguments to run the call with: a resource is named, so a selection that changes
    /// while the alert is open can't delete another.
    pub(crate) arguments: Value,
    /// The deletion can wait for review.  The menus' own commands can't.
    pub(crate) reviewable: bool,
}

/// Describes a widget and the ones inside it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget.
///
/// # Returns
///
/// Such as `DetailsBox and the 3 widgets inside it`; `None` when it holds none.
fn tree(file: &FormFile, object: u32) -> Option<String> {
    match app::count_widgets(file, object) {
        0 => None,
        1 => Some(format!(
            "{} and the widget inside it",
            widget_name(file, object)
        )),
        inside => Some(format!(
            "{} and the {inside} widgets inside it",
            widget_name(file, object)
        )),
    }
}

/// Finds what a call would delete that the person may want to confirm: a form or another
/// resource, or a widget with others inside it.  A widget on its own is deleted without asking,
/// as in the Designer.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `cache` - The widget cache, for the selection.
/// * `tool` - The tool's name.
/// * `arguments` - Its arguments.
///
/// # Returns
///
/// What would go; `None` when nothing worth asking about would.  A call with wrong arguments
/// gives `None` too: running it says what is wrong.
///
/// # Errors
///
/// Why a resource can't be deleted: none is selected in the project drawer, or it is in use.
pub(crate) fn destroys(
    state: &ChassisState,
    cache: &WidgetCache,
    tool: &str,
    arguments: &Value,
) -> Result<Option<Deletion>, String> {
    if is_destructive(tool) {
        return resource_deletion(state, tool, arguments).map(Some);
    }

    let Some(file) = &state.resources else {
        return Ok(None);
    };
    let reviewable = !DELETE_SELECTED.iter().any(|&c| name_of(c) == tool);
    let trees: Vec<String> = if tool == "delete_widget" || tool == DELETE_WIDGET {
        arguments
            .get("widget")
            .and_then(Value::as_str)
            .and_then(|name| find_widget(state, name).ok())
            .and_then(|object| tree(file, object))
            .into_iter()
            .collect()
    } else if !reviewable {
        selected_objects(state, cache)
            .into_iter()
            .filter_map(|object| tree(file, object))
            .collect()
    } else if tool == "apply_form" {
        tools_write::replaced(file, arguments)
            .into_iter()
            .filter_map(|object| tree(file, object))
            .collect()
    } else {
        Vec::new()
    };

    if trees.is_empty() {
        return Ok(None);
    }

    Ok(Some(Deletion {
        what: trees.join(", "),
        message: "Their handlers stay in your code. Undo brings the widgets back.".to_string(),
        arguments: arguments.clone(),
        reviewable,
    }))
}

/// Describes the resource `project.delete_resource` would delete: the one selected in the
/// project drawer.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `tool` - The tool's name.
/// * `arguments` - Its arguments; it takes none.
///
/// # Returns
///
/// The deletion, with the resource named in its arguments.
///
/// # Errors
///
/// A message when the call has arguments, no resource is selected, or the resource is in use.
fn resource_deletion(
    state: &ChassisState,
    tool: &str,
    arguments: &Value,
) -> Result<Deletion, String> {
    if arguments.as_object().is_some_and(|given| !given.is_empty()) {
        return Err(format!(
            "`{tool}` takes no arguments: it deletes the resource selected in the project drawer"
        ));
    }

    let (kind, name) = state
        .drawer_selection
        .clone()
        .ok_or("no resource is selected in the project drawer; nothing was deleted")?;
    let users = state
        .resources
        .as_ref()
        .map(|file| resources::users(file, kind, &name))
        .unwrap_or_default();

    if !users.is_empty() {
        return Err(format!(
            "{name} is used by {}; change or delete that first",
            users.join(", ")
        ));
    }

    Ok(Deletion {
        what: format!("the {} {name}", kind.noun()),
        message: resource_commands::delete_message(state, kind, &name),
        arguments: json!({ "kind": kind.noun(), "name": name }),
        reviewable: true,
    })
}

/// Asks the person before a call deletes something: an alert names the assistant and what would
/// go.  The call is answered once the person chooses.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `call` - The tool call.
/// * `deletion` - What it would delete.
pub(crate) fn confirm(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    call: &ToolCall,
    deletion: Deletion,
) {
    let client = state
        .assistant
        .activity
        .client()
        .filter(|client| !client.is_empty() && call.chat.is_none())
        .unwrap_or("The assistant")
        .to_string();
    let listed = state.assistant.activity.last_call();
    let (reply, tool) = (call.later(), call.name.clone());
    let title = format!("{client} wants to delete {}", deletion.what);
    let message = format!("Delete it? {}", deletion.message);
    let alert = ui.alert(
        AlertKind::Warning,
        &title,
        &message,
        &BUTTONS,
        CANCEL_CHOICE,
        move |state: &mut ChassisState, ui, choice| {
            if choice != DELETE_CHOICE {
                reply.answer(Err(format!(
                    "the person declined: {} was not deleted",
                    deletion.what
                )));
                return;
            }

            let held = deletion.reviewable && policy::of(state).reviews(&tool);

            state.assistant.activity.set_running(listed);
            reply.answer(super::perform(state, ui, &tool, &deletion.arguments, held));
            state.assistant.activity.set_running(None);
            app::refresh(ui, state);
            panel::refresh(state, ui);
        },
    );

    app::float(ui, alert.id());
}

/// Deletes a resource for the assistant: held for review, or recorded in the undo history and
/// listed under the call that asked.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `arguments` - The resource's `kind`, such as `form`, and its `name`.
///
/// # Returns
///
/// The resource's name, with the undo step's name or that it waits for review.
///
/// # Errors
///
/// Why it can't be deleted, such as a resource that is still in use; nothing changed then.
pub(crate) fn delete(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    arguments: &Value,
) -> ToolReply {
    let text = |key: &str| arguments.get(key).and_then(Value::as_str);
    let (kind, name) = text("kind")
        .and_then(|noun| ResourceKind::ALL.into_iter().find(|k| k.noun() == noun))
        .zip(text("name"))
        .ok_or("no resource is named")?;
    let before = state.resources.clone().ok_or("no project is open")?;
    let mut after = before.clone();

    resources::delete(&mut after, kind, name).map_err(|error| error.to_string())?;

    let description = format!("Delete {} {name}", kind.noun());
    let mut edit = ResourceEdit {
        description: description.clone(),
        before,
        after,
        select: None,
        selected_before: state.drawer_selection.clone(),
    };

    state.message.clear();
    edit.apply(state, ui);

    if review::is_holding(state) {
        let outcome = Outcome {
            command: description,
            changes: vec![Change::ResourceDeleted {
                kind: kind.noun().to_string(),
                name: name.to_string(),
            }],
        };

        review::hold_edits(state, "", "", vec![Box::new(edit)], &[outcome]);
        app::refresh(ui, state);
        return Ok(json!({ "deleted": name, "review": review::WAITING }));
    }

    let call = activity::running_call(state);

    activity::record(
        state,
        ui,
        undo_name("", &description),
        "",
        call,
        vec![Box::new(edit)],
        1,
    );
    app::refresh(ui, state);
    Ok(json!({
        "deleted": name,
        "undo_step": ui.undo_stack().undo_description(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_that_leave_the_project_are_refused() {
        for tool in ["file.new", "file.new_from_template", "file.open", "run.run"] {
            assert!(refusal(tool, false).is_some(), "{tool}");
        }

        assert!(refusal("run.run", false).unwrap().contains("build"));
        assert_eq!(refusal("file.save", false), None);
        assert_eq!(refusal("build", false), None);
        assert_eq!(refusal("add_widget", false), None);
    }

    #[test]
    fn quitting_chassis_is_refused() {
        for pending in [false, true] {
            let reason = refusal("file.quit", pending).expect("file.quit is refused");

            assert!(reason.contains("ends Chassis"), "{reason}");
        }
    }

    #[test]
    fn saving_is_refused_while_changes_wait_for_review() {
        let reason = refusal("file.save", true).expect("file.save is refused");

        assert!(reason.contains("review"), "{reason}");
        assert_eq!(refusal("file.save", false), None);
        assert_eq!(refusal("add_widget", true), None);
    }

    #[test]
    fn deleting_a_resource_asks_first() {
        assert!(is_destructive("project.delete_resource"));
        assert!(!is_destructive("delete_widget"));
        assert!(!is_destructive("file.save"));
    }
}
