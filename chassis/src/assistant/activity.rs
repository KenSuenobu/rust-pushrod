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

//! # Assistant activity
//!
//! The person always knows when an assistant is working on their project, sees what it did, and
//! can take it back.  This module keeps the record the [Assistant panel](super::panel) and the
//! status bar show:
//!
//! * **The client.**  When an MCP client connects, the status bar says
//!   `Assistant connected: <client>` ([`status_fields`]), with the name the client gave in its
//!   `initialize` request.  Clicking it opens the panel.
//! * **Turns.**  The calls an assistant makes for one of the person's requests are one turn.
//!   A write tool's `request` names the turn; a call that names another request starts the next
//!   one.  Calls that name none (the read tools, the code tools, the catalog's commands) belong
//!   to the turn under way.  Each turn lists its tool calls, such as `add_widget  Button
//!   HelpButton`.
//! * **Undo, turn by turn.**  Each turn that changed the project is one undo step, with an
//!   **Undo** link ([`undo_turn`]).  The newest is undone as **Edit ▸ Undo** would.  An older
//!   one is undone by going back through the undo history to it, so the steps after it move to
//!   **Redo** and nothing is lost: many edits keep the whole file from before them, so taking
//!   one back out of order would also take back what came after it.
//! * **Stop.**  [`Activity::stop`] refuses every further call of the turn that changes
//!   something; looking (the read and view tools) still works.  The assistant is told why.  A
//!   call that names a new request, or a client connecting again, starts a new turn.
//!
//! ```mermaid
//! flowchart LR
//!     call[Tool call] --> begin[Activity::begin]
//!     begin -->|names a new request| turn[New turn]
//!     begin -->|names none, or the same| same[The turn under way]
//!     begin -->|turn stopped, call changes something| refused[Refused: the person pressed Stop]
//!     turn --> log[Listed in the Assistant panel]
//!     same --> log
//!     log -->|Undo| undo[undo_turn: Edit ▸ Undo, back through the history to the turn]
//! ```

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use pushrod::engine::Ui;
use serde_json::Value;

use super::tools_write::{self, UNDO_PREFIX};
use crate::app::ChassisState;
use crate::commands::catalog::Applied;
use crate::resource_commands;

/// What the status bar says while a client is connected, before the client's name.
pub const CONNECTED: &str = "Assistant connected";

/// The longest argument value a call's line in the log shows, in characters.
const DETAIL_MAX: usize = 32;

/// What a call refused after **Stop** answers the assistant.
pub const STOPPED: &str = "The person pressed Stop in Chassis: calls that change the project \
are refused for this request. Tell the person, and pass a new `request` when they ask for \
something else.";

/// Edits already made, shared by the undo step that holds them and the turn that lists them,
/// so the turn's **Undo** can take them back even when other steps came after it.
#[derive(Clone, Default)]
pub(crate) struct SharedEdits(pub(crate) Rc<RefCell<Applied>>);

impl SharedEdits {
    /// Shares edits already made.
    ///
    /// # Arguments
    ///
    /// * `applied` - The edits, in the order made.
    ///
    /// # Returns
    ///
    /// The shared edits.
    pub(crate) fn new(applied: Applied) -> Self {
        Self(Rc::new(RefCell::new(applied)))
    }

    /// Makes every edit again, in the order made.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    pub(crate) fn apply(&self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for step in self.0.borrow_mut().iter_mut() {
            step.apply(state, ui);
        }
    }

    /// Takes every edit back, the last first.
    ///
    /// # Arguments
    ///
    /// * `state` - The application state.
    /// * `ui` - The window.
    pub(crate) fn revert(&self, state: &mut ChassisState, ui: &mut Ui<ChassisState>) {
        for step in self.0.borrow_mut().iter_mut().rev() {
            step.revert(state, ui);
        }
    }

    /// Returns whether there are no edits.  Edits being made again or taken back right now
    /// are not empty.
    ///
    /// # Returns
    ///
    /// `true` when nothing is held.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.try_borrow().is_ok_and(|applied| applied.is_empty())
    }
}

impl fmt::Debug for SharedEdits {
    /// Writes how many edits are held; the edits themselves can't be written.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SharedEdits({})", self.0.borrow().len())
    }
}

/// One tool call, as the log lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallEntry {
    /// The tool's name, such as `add_widget`.
    pub tool: String,
    /// Its main arguments, such as `Button  HelpButton`; empty for none.
    pub detail: String,
}

impl CallEntry {
    /// Returns the call's line in the log: the tool, then its main arguments.
    ///
    /// # Returns
    ///
    /// The line, such as `add_widget  Button  HelpButton`.
    pub fn line(&self) -> String {
        if self.detail.is_empty() {
            self.tool.clone()
        } else {
            format!("{}  {}", self.tool, self.detail)
        }
    }
}

/// The calls an assistant made for one of the person's requests.
#[derive(Debug, Clone)]
pub struct Turn {
    /// The person's request, as the assistant passed it; empty until a call names one.
    pub request: String,
    /// The calls, in the order made.
    pub calls: Vec<CallEntry>,
    /// The turn's edits, one group per recorded call; empty while it changed nothing.
    pub(crate) edits: Vec<SharedEdits>,
    /// The turn's edits are in the project: `false` once undone, `true` again once redone.
    pub(crate) live: Rc<Cell<bool>>,
    /// The person pressed **Stop** during this turn.
    pub stopped: bool,
}

impl Turn {
    /// Starts a turn with no calls yet.
    ///
    /// # Arguments
    ///
    /// * `request` - The person's request; empty for none yet.
    ///
    /// # Returns
    ///
    /// The turn.
    fn new(request: &str) -> Self {
        Self {
            request: request.to_string(),
            calls: Vec::new(),
            edits: Vec::new(),
            live: Rc::new(Cell::new(true)),
            stopped: false,
        }
    }

    /// Returns the turn's title in the log: its request, or `Assistant` before one is named.
    ///
    /// # Returns
    ///
    /// The title, with its first letter capitalized, such as `Add a Help button`.
    pub fn title(&self) -> String {
        let request = self.request.trim();
        let mut chars = request.chars();

        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => "Assistant".to_string(),
        }
    }

    /// Returns whether the turn changed the project, so it has something to undo.
    ///
    /// # Returns
    ///
    /// `true` when it holds edits.
    pub fn changed(&self) -> bool {
        self.edits.iter().any(|edits| !edits.is_empty())
    }

    /// Returns whether the turn's **Undo** can run: it changed the project, its edits are still
    /// in it, and its undo step is still in the undo history (a long history forgets its oldest
    /// steps).
    ///
    /// # Returns
    ///
    /// `true` when it can be undone.
    pub fn can_undo(&self) -> bool {
        // The undo step holds the other share of the flag while it is in the history.
        self.changed() && self.live.get() && Rc::strong_count(&self.live) > 1
    }

    /// Returns the name of the undo step that holds the turn's edits.
    ///
    /// # Returns
    ///
    /// The name, such as `Assistant: add a Help button`.
    pub fn undo_name(&self) -> String {
        tools_write::undo_name(&self.request, "edit")
    }
}

/// What the assistant has done in this window: who is connected, and each turn's calls.
#[derive(Debug, Clone, Default)]
pub struct Activity {
    /// The connected client's name, such as `Claude Code`; `None` while none is connected.
    client: Option<String>,
    /// The turns, oldest first.
    turns: Vec<Turn>,
    /// The next call starts a new turn whatever its request: a client connected again.
    fresh: bool,
}

impl Activity {
    /// Returns the connected client's name.
    ///
    /// # Returns
    ///
    /// The name; `None` while no client is connected.
    pub fn client(&self) -> Option<&str> {
        self.client.as_deref()
    }

    /// Notes that a client connected, or that the connected one went away.  A client that
    /// connects starts a new turn with its next call, so a stopped turn stays stopped only for
    /// the connection that was stopped.
    ///
    /// # Arguments
    ///
    /// * `client` - The client's name; `None` when it went away.
    pub fn set_client(&mut self, client: Option<String>) {
        if client.is_some() {
            self.fresh = true;
        }

        self.client = client;
    }

    /// Returns the turns, oldest first.
    ///
    /// # Returns
    ///
    /// The turns.
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// Returns the turn under way: the last one.
    ///
    /// # Returns
    ///
    /// The turn; `None` before the first call.
    pub fn current(&self) -> Option<&Turn> {
        self.turns.last()
    }

    /// Returns whether **Stop** has anything to stop: a turn is under way and not stopped.
    ///
    /// # Returns
    ///
    /// `true` when Stop is enabled.
    pub fn can_stop(&self) -> bool {
        self.current().is_some_and(|turn| !turn.stopped) && !self.fresh
    }

    /// Stops the turn under way: its further calls that change something are refused.
    pub fn stop(&mut self) {
        if let Some(turn) = self.turns.last_mut() {
            turn.stopped = true;
        }
    }

    /// Lists a call in its turn, starting a new turn when it names a new request, or refuses
    /// it when its turn was stopped.
    ///
    /// # Arguments
    ///
    /// * `tool` - The tool's name.
    /// * `arguments` - Its arguments; a `request` string names the turn.
    /// * `changes` - The call can change the project (it is not a read or view tool).
    ///
    /// # Returns
    ///
    /// The turn's position in [`turns`](Activity::turns).
    ///
    /// # Errors
    ///
    /// [`STOPPED`] when the call changes something and its turn was stopped; it is not listed.
    pub fn begin(&mut self, tool: &str, arguments: &Value, changes: bool) -> Result<usize, String> {
        let request = arguments
            .get("request")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|request| !request.is_empty());
        let fresh = std::mem::take(&mut self.fresh);
        let same = |turn: &Turn| match request {
            None => true,
            Some(request) => turn.request == request || turn.request.is_empty() && !turn.stopped,
        };
        let joins = !fresh && self.turns.last().is_some_and(same);

        if joins {
            let turn = self.turns.last_mut().expect("joins needs a turn");

            if turn.stopped && changes {
                return Err(STOPPED.to_string());
            }

            if let Some(request) = request {
                turn.request = request.to_string();
            }
        } else {
            self.turns.push(Turn::new(request.unwrap_or_default()));
        }

        let turn = self.turns.last_mut().expect("a turn was just made");

        turn.calls.push(CallEntry {
            tool: tool.to_string(),
            detail: detail(arguments),
        });
        Ok(self.turns.len() - 1)
    }

    /// Adds edits that were just recorded to the turn of their request, and returns the flag
    /// that says whether the turn's edits are in the project.  The undo step that holds the
    /// edits keeps the flag up to date as it is undone and redone.
    ///
    /// # Arguments
    ///
    /// * `request` - The request the edits were made for; empty for the turn under way.
    /// * `edits` - The edits.
    ///
    /// # Returns
    ///
    /// The turn's flag; a flag of its own when there is no turn (a tool run outside a client's
    /// call, as tests do).
    pub(crate) fn record_edits(&mut self, request: &str, edits: SharedEdits) -> Rc<Cell<bool>> {
        let request = request.trim();
        let index = self
            .turns
            .iter()
            .rposition(|turn| !request.is_empty() && turn.request == request)
            .or_else(|| self.turns.len().checked_sub(1));

        match index.and_then(|index| self.turns.get_mut(index)) {
            Some(turn) => {
                turn.edits.push(edits);
                turn.live.set(true);
                turn.live.clone()
            }
            None => Rc::new(Cell::new(true)),
        }
    }
}

/// Returns a call's main arguments for its line in the log: each short text value, and the
/// names of an object's keys (such as the properties `set_properties` sets), in order.  The
/// request and a handler's body are left out.
///
/// # Arguments
///
/// * `arguments` - The call's arguments.
///
/// # Returns
///
/// The values, two spaces apart, such as `Button  HelpButton`.
pub fn detail(arguments: &Value) -> String {
    let Some(object) = arguments.as_object() else {
        return String::new();
    };
    let mut parts: Vec<String> = Vec::new();

    for (key, value) in object {
        if key == "request" || key == "body" {
            continue;
        }

        match value {
            Value::String(text) if !text.is_empty() && text.chars().count() <= DETAIL_MAX => {
                parts.push(text.clone());
            }
            Value::Object(map) => parts.extend(map.keys().cloned()),
            _ => {}
        }
    }

    parts.join("  ")
}

/// Returns the status bar's assistant fields: `Assistant connected: <client>` while a client is
/// connected, then how many changes wait for review, when any do.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The fields' text; empty while no client is connected and nothing waits.
pub fn status_fields(state: &ChassisState) -> Vec<String> {
    let mut fields = Vec::new();

    if let Some(client) = state.assistant.activity.client() {
        fields.push(if client.is_empty() {
            CONNECTED.to_string()
        } else {
            format!("{CONNECTED}: {client}")
        });
    }

    let waiting = state.assistant.review.count();

    if waiting > 0 {
        let noun = if waiting == 1 { "change" } else { "changes" };

        fields.push(format!("{waiting} {noun} waiting for review"));
    }

    fields
}

/// Takes one turn back, as its **Undo** link does.  The newest turn is undone as **Edit ▸
/// Undo** would.  An older one is undone by going back through the undo history to it: the
/// steps after it, the person's own among them, move to **Redo**, so **Redo** brings them back
/// and nothing is lost.  A turn with nothing to undo is left as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `index` - The turn's position in [`Activity::turns`].
///
/// # Returns
///
/// How many undo steps were undone; 0 when the turn had nothing to undo.
pub fn undo_turn(state: &mut ChassisState, ui: &mut Ui<ChassisState>, index: usize) -> usize {
    let Some(turn) = state.assistant.activity.turns.get(index) else {
        return 0;
    };

    if !turn.can_undo() {
        return 0;
    }

    let name = turn.undo_name();
    let live = turn.live.clone();
    let mut undone = 0;

    // The turn's step is in the history (`can_undo`), so this ends at it.
    while live.get() && ui.undo(state) {
        undone += 1;
    }

    resource_commands::sync_history(state, ui);

    let name = name.trim_start_matches(UNDO_PREFIX);

    state.message = if undone > 1 {
        format!("Undid {undone} steps, back to {name}; Redo brings them back")
    } else {
        format!("Undid {name}")
    };
    undone
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn calls_for_one_request_are_one_turn() {
        let mut activity = Activity::default();

        activity
            .begin("get_form", &json!({ "name": "ContactDialog" }), false)
            .unwrap();
        activity
            .begin(
                "add_widget",
                &json!({ "request": "add a Help button", "type": "Button", "name": "HelpButton" }),
                true,
            )
            .unwrap();
        activity.begin("render_form", &json!({}), false).unwrap();

        assert_eq!(activity.turns().len(), 1);

        let turn = &activity.turns()[0];

        assert_eq!(turn.title(), "Add a Help button");
        assert_eq!(
            turn.calls.iter().map(CallEntry::line).collect::<Vec<_>>(),
            [
                "get_form  ContactDialog",
                "add_widget  Button  HelpButton",
                "render_form"
            ]
        );
    }

    #[test]
    fn a_new_request_starts_a_new_turn() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true)
            .unwrap();
        activity
            .begin(
                "set_properties",
                &json!({ "request": "make OK default" }),
                true,
            )
            .unwrap();

        assert_eq!(activity.turns().len(), 2);
        assert_eq!(activity.turns()[1].request, "make OK default");
    }

    #[test]
    fn stop_refuses_changes_until_a_new_request() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true)
            .unwrap();
        assert!(activity.can_stop());
        activity.stop();
        assert!(!activity.can_stop());

        assert_eq!(
            activity.begin("set_properties", &json!({ "request": "add Help" }), true),
            Err(STOPPED.to_string())
        );
        assert_eq!(
            activity.begin("build", &json!({}), true),
            Err(STOPPED.to_string())
        );
        // Looking changes nothing, so it still works.
        assert!(activity.begin("get_form", &json!({}), false).is_ok());
        assert_eq!(activity.turns()[0].calls.len(), 2);

        assert_eq!(
            activity.begin("add_widget", &json!({ "request": "add Cancel" }), true),
            Ok(1)
        );
        assert!(activity.can_stop());
    }

    #[test]
    fn a_client_connecting_again_starts_a_new_turn() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true)
            .unwrap();
        activity.stop();
        activity.set_client(Some("Claude Code".into()));

        assert_eq!(activity.begin("build", &json!({}), true), Ok(1));
        assert_eq!(activity.client(), Some("Claude Code"));
    }

    #[test]
    fn edits_go_to_the_turn_of_their_request() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true)
            .unwrap();
        activity
            .begin("add_widget", &json!({ "request": "add Cancel" }), true)
            .unwrap();

        let live = activity.record_edits("add Help", SharedEdits::default());

        assert!(live.get());
        assert_eq!(Rc::strong_count(&live), 2);
        assert_eq!(activity.turns()[0].edits.len(), 1);
        assert!(activity.turns()[1].edits.is_empty());
        // Empty edits change nothing, so there is nothing to undo.
        assert!(!activity.turns()[0].can_undo());
    }

    #[test]
    fn the_detail_shows_short_values_and_property_names() {
        assert_eq!(
            detail(&json!({
                "request": "rename it",
                "widget": "HelpButton",
                "properties": { "text": "Help", "enabled": true },
                "x": 10,
                "body": "ui.close();",
            })),
            "HelpButton  text  enabled"
        );
        assert_eq!(detail(&Value::Null), "");
    }

    #[test]
    fn a_turn_without_a_request_is_titled_assistant() {
        assert_eq!(Turn::new("").title(), "Assistant");
        assert_eq!(
            Turn::new("make OK the default").title(),
            "Make OK the default"
        );
        assert_eq!(Turn::new("add Help").undo_name(), "Assistant: add Help");
    }
}
