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
//! What an assistant may never do without the person, whatever it asks:
//!
//! * **Destructive tools ask first.**  Deleting a form or another resource
//!   (`project.delete_resource`) opens an alert that names the assistant and the resource; the
//!   call waits for the answer.  **Delete** deletes it as one undo step, listed under the call
//!   in the Assistant panel with its own **Undo**; **Cancel** (the default) tells the assistant
//!   the person declined.
//! * **Only the open project.**  No tool takes a file path: forms, handlers, and resources are
//!   named, and found inside the open project.  The commands that would reach outside it, or
//!   run anything but the project's build, are refused ([`refusal`]): **New**, **New from
//!   Template**, and **Open** (another project), and **Run** (the application itself).  The
//!   `build` tool builds the project and runs nothing.
//! * **Only the person ends Chassis or saves held changes.**  **Quit** is refused, and so is
//!   **Save** while changes wait for review: held changes reach the project file only after
//!   **Apply**.
//!
//! ```mermaid
//! flowchart LR
//!     call[Tool call] --> outside{Reaches outside the project, runs the app, quits, or saves held changes?}
//!     outside -->|yes| refused[Refused, with the reason]
//!     outside -->|no| destructive{Deletes a resource?}
//!     destructive -->|yes| ask[Alert: Delete or Cancel]
//!     ask -->|Delete| delete[Deleted: one undo step]
//!     ask -->|Cancel| declined[The assistant is told the person declined]
//!     destructive -->|no| run[The tool runs]
//! ```

use pushrod::engine::Ui;
use pushrod::undo::Command as UndoCommand;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use serde_json::json;

use super::activity;
use super::server::LaterReply;
use super::tools_write::undo_name;
use crate::app::{self, ChassisState, Command};
use crate::commands::catalog::name_of;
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

/// The commands that destroy part of the project, so they ask the person first.
const DESTRUCTIVE: [Command; 1] = [Command::DeleteResource];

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

/// Returns whether a tool destroys part of the project, so it asks the person first.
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

/// Asks the person before a destructive tool runs: an alert names the assistant and the
/// resource the project drawer has selected.  The call is answered once the person chooses.
/// A resource still in use, or none selected, is refused without asking.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `reply` - Answers the tool call.
pub(crate) fn confirm(state: &mut ChassisState, ui: &mut Ui<ChassisState>, reply: LaterReply) {
    let Some((kind, name)) = state.drawer_selection.clone() else {
        reply.answer(Err(
            "no resource is selected in the project drawer; nothing was deleted".to_string(),
        ));
        return;
    };
    let users = state
        .resources
        .as_ref()
        .map(|file| resources::users(file, kind, &name))
        .unwrap_or_default();

    if !users.is_empty() {
        reply.answer(Err(format!(
            "{name} is used by {}; change or delete that first",
            users.join(", ")
        )));
        return;
    }

    let client = state
        .assistant
        .activity
        .client()
        .filter(|client| !client.is_empty())
        .unwrap_or("The assistant")
        .to_string();
    let call = state.assistant.activity.last_call();
    let title = format!("{client} wants to delete the {} {name}", kind.noun());
    let message = format!(
        "Delete it? {}",
        resource_commands::delete_message(state, kind, &name)
    );
    let alert = ui.alert(
        AlertKind::Warning,
        &title,
        &message,
        &BUTTONS,
        CANCEL_CHOICE,
        move |state: &mut ChassisState, ui, choice| {
            if choice != DELETE_CHOICE {
                reply.answer(Err(format!(
                    "the person declined: the {} {name} was not deleted",
                    kind.noun()
                )));
                return;
            }

            match delete(state, ui, kind, &name, call) {
                Ok(()) => reply.answer(Ok(json!({
                    "deleted": name,
                    "undo_step": ui.undo_stack().undo_description(),
                }))),
                Err(message) => reply.answer(Err(message)),
            }

            app::refresh(ui, state);
        },
    );

    app::float(ui, alert.id());
}

/// Deletes a resource for the assistant, as one undo step listed under the call that asked,
/// so the call's **Undo** in the Assistant panel brings it back.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `kind` - The resource's kind.
/// * `name` - The resource's name.
/// * `call` - The call that asked, as [`activity::Activity::last_call`] gave it.
///
/// # Errors
///
/// Why it can't be deleted, such as a resource that is still in use; nothing changed then.
fn delete(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    kind: ResourceKind,
    name: &str,
    call: Option<(usize, usize)>,
) -> Result<(), String> {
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
    activity::record(
        state,
        ui,
        undo_name("", &description),
        "",
        call,
        vec![Box::new(edit)],
    );
    Ok(())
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
