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
//!   call waits for the answer.  **Delete** deletes it as one undo step; **Cancel**
//!   (the default) tells the assistant the person declined.
//! * **Only the open project.**  No tool takes a file path: forms, handlers, and resources are
//!   named, and found inside the open project.  The commands that would reach outside it, or
//!   run anything but the project's build, are refused ([`refusal`]): **New**, **New from
//!   Template**, and **Open** (another project), and **Run** (the application itself).  The
//!   `build` tool builds the project and runs nothing.
//!
//! ```mermaid
//! flowchart LR
//!     call[Tool call] --> outside{Reaches outside the project, or runs the app?}
//!     outside -->|yes| refused[Refused, with the reason]
//!     outside -->|no| destructive{Deletes a resource?}
//!     destructive -->|yes| ask[Alert: Delete or Cancel]
//!     ask -->|Delete| delete[Deleted: one undo step]
//!     ask -->|Cancel| declined[The assistant is told the person declined]
//!     destructive -->|no| run[The tool runs]
//! ```

use pushrod::engine::Ui;
use pushrod_widgets::alert::{AlertExt, AlertKind};
use serde_json::json;

use super::server::LaterReply;
use crate::app::{self, ChassisState, Command};
use crate::commands::catalog::name_of;
use crate::project::resources;
use crate::resource_commands;

/// The commands an assistant may never run: they open another project, or run the application.
const OUTSIDE: [Command; 4] = [
    Command::New,
    Command::NewFromTemplate,
    Command::Open,
    Command::Run,
];

/// The commands that destroy part of the project, so they ask the person first.
const DESTRUCTIVE: [Command; 1] = [Command::DeleteResource];

/// The alert's buttons, left to right.
const BUTTONS: [&str; 2] = ["Delete", "Cancel"];

/// The position of **Delete** in [`BUTTONS`].
const DELETE_CHOICE: usize = 0;

/// The position of **Cancel** in [`BUTTONS`], the default.
const CANCEL_CHOICE: usize = 1;

/// Returns why a tool is refused, when it reaches outside the open project or runs anything
/// but the project's build.
///
/// # Arguments
///
/// * `tool` - The tool's name, such as `file.open`.
///
/// # Returns
///
/// The reason the assistant is told; `None` when the tool may run.
pub fn refusal(tool: &str) -> Option<String> {
    let command = OUTSIDE.iter().find(|&&command| name_of(command) == tool)?;
    let what = if *command == Command::Run {
        "it runs the application; use `build` to check that the project compiles"
    } else {
        "it would leave the open project; an assistant works on the open project only"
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

            resource_commands::delete(state, ui, kind, &name);
            reply.answer(Ok(json!({
                "deleted": name,
                "undo_step": ui.undo_stack().undo_description(),
            })));
            app::refresh(ui, state);
        },
    );

    app::float(ui, alert.id());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_that_leave_the_project_are_refused() {
        for tool in ["file.new", "file.new_from_template", "file.open", "run.run"] {
            assert!(refusal(tool).is_some(), "{tool}");
        }

        assert!(refusal("run.run").unwrap().contains("build"));
        assert_eq!(refusal("file.save"), None);
        assert_eq!(refusal("build"), None);
        assert_eq!(refusal("add_widget"), None);
    }

    #[test]
    fn deleting_a_resource_asks_first() {
        assert!(is_destructive("project.delete_resource"));
        assert!(!is_destructive("delete_widget"));
        assert!(!is_destructive("file.save"));
    }
}
