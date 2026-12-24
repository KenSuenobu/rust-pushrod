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
//! * **Undo, change by change.**  With review off, each call that changed the project is an
//!   undo step of its own, and its line has an **Undo** link, so every change can
//!   be taken back on its own.  The turn has an **Undo** link too, which takes all of its
//!   changes back; with review on, the changes a turn's **Apply** kept are one undo step, under
//!   the turn's link ([`undo`]).  The newest step is undone as **Edit ▸ Undo** would.  An older
//!   one is undone by going back through the undo history to it (many edits keep the whole
//!   file from before them, so taking one back out of order would also take back what came
//!   after it), then the assistant's later calls are made again from their arguments, so only
//!   the change asked for is gone.  A later call that needed it fails, and the status bar says
//!   why.  When the person's own edit, or an applied review, came after it, those steps move to
//!   **Redo** instead, and nothing is lost.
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
//!     log -->|a call's Undo| back[undo: back through the history to its step]
//!     log -->|a turn's Undo| back
//!     back -->|only the assistant's calls came after| again[Those calls made again]
//!     back -->|otherwise| redo[The later steps wait on Redo]
//! ```

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use pushrod::engine::Ui;
use serde_json::Value;

use super::safety;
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
    /// Its arguments, kept to make the call again when an earlier change is undone.
    pub(crate) arguments: Value,
    /// The position, in its turn's steps, of the undo step that holds this call's edits alone;
    /// `None` when it changed nothing, or its edits wait for review or were applied with
    /// others.
    pub(crate) step: Option<usize>,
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

/// One undo step that holds some of a turn's edits: one call's, or those an **Apply** kept.
#[derive(Debug, Clone)]
pub(crate) struct TurnStep {
    /// The edits, shared with the undo step.
    pub(crate) edits: SharedEdits,
    /// The edits are in the project: `false` once undone, `true` again once redone.  The undo
    /// step holds the other share while it is in the undo history.
    pub(crate) live: Rc<Cell<bool>>,
}

impl TurnStep {
    /// Returns whether the step can be undone: it holds edits, they are in the project, and the
    /// step is still in the undo history (a long history forgets its oldest steps, and a new
    /// change drops what **Redo** held).
    ///
    /// # Returns
    ///
    /// `true` when it can be undone.
    fn can_undo(&self) -> bool {
        !self.edits.is_empty() && self.live.get() && Rc::strong_count(&self.live) > 1
    }
}

/// The calls an assistant made for one of the person's requests.
#[derive(Debug, Clone)]
pub struct Turn {
    /// The person's request, as the assistant passed it; empty until a call names one.
    pub request: String,
    /// The calls, in the order made.
    pub calls: Vec<CallEntry>,
    /// The undo steps that hold the turn's edits, oldest first; empty while it changed nothing.
    pub(crate) steps: Vec<TurnStep>,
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
            steps: Vec::new(),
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
        self.steps.iter().any(|step| !step.edits.is_empty())
    }

    /// Returns whether the turn's **Undo** can run: one of its undo steps still holds edits that
    /// are in the project, and is still in the undo history.
    ///
    /// # Returns
    ///
    /// `true` when it can be undone.
    pub fn can_undo(&self) -> bool {
        self.steps.iter().any(TurnStep::can_undo)
    }

    /// Returns whether a call changed the project in an undo step of its own, so its line has
    /// an **Undo** link or says `Undone`.
    ///
    /// # Arguments
    ///
    /// * `call` - The call's position in [`calls`](Turn::calls).
    ///
    /// # Returns
    ///
    /// `true` when the call's edits were recorded alone.
    pub fn call_changed(&self, call: usize) -> bool {
        self.call_step(call)
            .is_some_and(|step| !step.edits.is_empty())
    }

    /// Returns whether a call's **Undo** can run: its edits are an undo step of their own, they
    /// are in the project, and the step is still in the undo history.
    ///
    /// # Arguments
    ///
    /// * `call` - The call's position in [`calls`](Turn::calls).
    ///
    /// # Returns
    ///
    /// `true` when the call can be undone.
    pub fn can_undo_call(&self, call: usize) -> bool {
        self.call_step(call).is_some_and(TurnStep::can_undo)
    }

    /// Returns the undo step that holds a call's edits alone.
    ///
    /// # Arguments
    ///
    /// * `call` - The call's position in [`calls`](Turn::calls).
    ///
    /// # Returns
    ///
    /// The step; `None` when the call has none of its own.
    fn call_step(&self, call: usize) -> Option<&TurnStep> {
        self.calls
            .get(call)
            .and_then(|entry| entry.step)
            .and_then(|step| self.steps.get(step))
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
    /// The call being made again after an earlier change was undone, by its turn and its
    /// position in the turn's calls; its new edits become its step.
    replaying: Option<(usize, usize)>,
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
            arguments: arguments.clone(),
            step: None,
        });
        Ok(self.turns.len() - 1)
    }

    /// Returns the call listed last: the one running while a client's call runs.
    ///
    /// # Returns
    ///
    /// Its turn's position in [`turns`](Activity::turns) and its position in the turn's calls;
    /// `None` before the first call.
    pub fn last_call(&self) -> Option<(usize, usize)> {
        let turn = self.turns.len().checked_sub(1)?;
        let call = self.turns[turn].calls.len().checked_sub(1)?;

        Some((turn, call))
    }

    /// Adds an undo step that was just recorded to its turn, and returns the flag that says
    /// whether its edits are in the project.  The undo step keeps the flag up to date as it is
    /// undone and redone.
    ///
    /// # Arguments
    ///
    /// * `request` - The request the edits were made for; empty for the turn under way.  Used
    ///   when `call` is `None`.
    /// * `call` - The call whose edits these are, alone, by its turn and its position in the
    ///   turn's calls, so its line gets an **Undo** of its own; `None` for edits of several
    ///   calls, as **Apply** records.
    /// * `edits` - The edits.
    ///
    /// # Returns
    ///
    /// The step's flag; a flag of its own when there is no turn (a tool run outside a client's
    /// call, as tests do).
    pub(crate) fn record_edits(
        &mut self,
        request: &str,
        call: Option<(usize, usize)>,
        edits: SharedEdits,
    ) -> Rc<Cell<bool>> {
        let live = Rc::new(Cell::new(true));
        let request = request.trim();
        let index = call.map(|(turn, _)| turn).or_else(|| {
            self.turns
                .iter()
                .rposition(|turn| !request.is_empty() && turn.request == request)
                .or_else(|| self.turns.len().checked_sub(1))
        });
        let Some(turn) = index.and_then(|index| self.turns.get_mut(index)) else {
            return live;
        };

        turn.steps.push(TurnStep {
            edits,
            live: live.clone(),
        });

        let step = turn.steps.len() - 1;

        // A call made again gets its new step.
        if let Some(entry) = call.and_then(|(_, call)| turn.calls.get_mut(call)) {
            entry.step = Some(step);
        }

        live
    }

    /// Returns the calls whose own undo step can be undone now, oldest first.
    ///
    /// # Returns
    ///
    /// Each call's turn, its position in the turn's calls, and its step's flag.
    fn undoable_calls(&self) -> Vec<(usize, usize, Rc<Cell<bool>>)> {
        let mut calls = Vec::new();

        for (index, turn) in self.turns.iter().enumerate() {
            for call in 0..turn.calls.len() {
                if turn.can_undo_call(call)
                    && let Some(step) = turn.call_step(call)
                {
                    calls.push((index, call, step.live.clone()));
                }
            }
        }

        calls
    }
}

/// Records edits an assistant just made, already applied, as one undo step named for its
/// request, and lists the step in its turn.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `description` - The step's name, such as `Assistant: add a Help button`.
/// * `request` - The request the edits were made for; empty for the turn under way.
/// * `call` - The call whose edits these are, alone, as [`Activity::last_call`] gives it; `None`
///   for edits of several calls.
/// * `applied` - The edits, already made, in order.
pub(crate) fn record(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    description: String,
    request: &str,
    call: Option<(usize, usize)>,
    applied: Applied,
) {
    let edits = SharedEdits::new(applied);
    let live = state
        .assistant
        .activity
        .record_edits(request, call, edits.clone());

    ui.record_command(tools_write::assistant_edit(description, edits, live));
    resource_commands::sync_history(state, ui);
}

/// Returns the call running now, when a client's call is running or a call is being made
/// again: the edits it makes are its own undo step.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The call, as [`Activity::last_call`] gives it; `None` outside a client's call.
pub(crate) fn running_call(state: &ChassisState) -> Option<(usize, usize)> {
    let activity = &state.assistant.activity;

    activity.replaying.or_else(|| {
        state
            .assistant
            .review
            .call
            .as_ref()
            .and_then(|_| activity.last_call())
    })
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

/// Takes one turn, or one of its calls, back, as its **Undo** link does.  The newest step is
/// undone as **Edit ▸ Undo** would.  An older one is undone by going back through the undo
/// history to it, then making the assistant's later calls again from their arguments, so only
/// the change asked for is gone; a later call that needed it fails, and the status bar says
/// why.  When a step that is not one call's own came after it (the person's edit, an applied
/// review, a deleted resource), the later steps are left on **Redo** instead, so **Redo**
/// brings them back and nothing is lost.  A turn or call with nothing to undo is left as it is.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `turn` - The turn's position in [`Activity::turns`].
/// * `call` - The call's position in the turn's calls; `None` for the whole turn.
///
/// # Returns
///
/// How many undo steps were undone; 0 when there was nothing to undo.
pub fn undo(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    turn: usize,
    call: Option<usize>,
) -> usize {
    let Some(entry) = state.assistant.activity.turns.get(turn) else {
        return 0;
    };
    let (targets, name): (Vec<Rc<Cell<bool>>>, String) = match call {
        Some(call) => match entry.call_step(call).filter(|step| step.can_undo()) {
            Some(step) => (vec![step.live.clone()], entry.calls[call].line()),
            None => return 0,
        },
        None => {
            if !entry.can_undo() {
                return 0;
            }

            let targets = entry
                .steps
                .iter()
                .filter(|step| step.can_undo())
                .map(|step| step.live.clone())
                .collect();
            let name = entry.undo_name();

            (targets, name.trim_start_matches(UNDO_PREFIX).to_string())
        }
    };
    let before = state.assistant.activity.undoable_calls();
    let mut undone = 0;

    // Each target is in the history (`can_undo`), so this ends at the oldest of them.
    while targets.iter().any(|live| live.get()) && ui.undo(state) {
        undone += 1;
    }

    let is_target = |live: &Rc<Cell<bool>>| targets.iter().any(|target| Rc::ptr_eq(target, live));
    let later: Vec<(usize, usize)> = before
        .iter()
        .filter(|(.., live)| !live.get() && !is_target(live))
        .map(|&(turn, call, _)| (turn, call))
        .collect();
    // Only the assistant's own calls came after the targets: they can be made again.
    let only_calls = undone == targets.len() + later.len()
        && later.iter().all(|&(turn, call)| {
            let tool = &state.assistant.activity.turns[turn].calls[call].tool;

            !safety::is_destructive(tool)
        });
    let failures = if only_calls && !later.is_empty() {
        replay(state, ui, &later)
    } else {
        Vec::new()
    };

    resource_commands::sync_history(state, ui);

    state.message = if only_calls {
        match failures.first() {
            Some(failure) => {
                format!("Undid {name}; a later change could not be made again: {failure}")
            }
            None => format!("Undid {name}"),
        }
    } else {
        format!("Undid {undone} steps, back to {name}; Redo brings them back")
    };
    undone
}

/// Makes calls again, in order, from their arguments, each as its own undo step under its
/// line, after an earlier change was undone.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `calls` - The calls, oldest first, by their turn and their position in the turn's calls.
///
/// # Returns
///
/// The message of each call that failed.
fn replay(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    calls: &[(usize, usize)],
) -> Vec<String> {
    let mut failures = Vec::new();

    for &(turn, call) in calls {
        let entry = &state.assistant.activity.turns[turn].calls[call];
        let (tool, arguments) = (entry.tool.clone(), entry.arguments.clone());

        state.assistant.activity.replaying = Some((turn, call));
        state.assistant.review.holding = false;
        state.assistant.review.call = Some((tool.clone(), arguments.clone()));

        let reply = super::run_tool(state, ui, &tool, &arguments);

        state.assistant.review.call = None;
        state.assistant.activity.replaying = None;

        if let Err(message) = reply {
            failures.push(message);
        }
    }

    failures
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

        let live = activity.record_edits("add Help", None, SharedEdits::default());

        assert!(live.get());
        assert_eq!(Rc::strong_count(&live), 2);
        assert_eq!(activity.turns()[0].steps.len(), 1);
        assert!(activity.turns()[1].steps.is_empty());
        // Empty edits change nothing, so there is nothing to undo.
        assert!(!activity.turns()[0].can_undo());
    }

    #[test]
    fn a_call_gets_the_step_of_its_own_edits() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true)
            .unwrap();
        activity.begin("get_form", &json!({}), false).unwrap();
        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true)
            .unwrap();
        assert_eq!(activity.last_call(), Some((0, 2)));

        let first = activity.record_edits("", Some((0, 0)), SharedEdits::default());
        let last = activity.record_edits("", Some((0, 2)), SharedEdits::default());
        let turn = &activity.turns()[0];

        assert!(!Rc::ptr_eq(&first, &last));
        assert_eq!(turn.steps.len(), 2);
        assert_eq!(turn.calls[0].step, Some(0));
        assert_eq!(turn.calls[1].step, None);
        assert_eq!(turn.calls[2].step, Some(1));
        // Empty edits change nothing, so neither call has anything to undo.
        assert!(!turn.call_changed(0) && !turn.can_undo_call(2));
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
