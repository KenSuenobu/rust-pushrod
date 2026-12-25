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
//!   to the turn under way.  Each reply in the [chat](super::chat) is a turn of its own, also
//!   while a client works.  Each turn lists its tool calls, such as `add_widget  Button
//!   HelpButton`.
//! * **Undo.**  With **Group each turn as one undo step** on (the default), a turn's changes
//!   are one undo step, and the turn has an **Undo** link that takes them back ([`undo`]).  An
//!   edit of the person's in between starts another step; the turn's link takes back both.
//!   With it off, each change is an undo step of its own, and its line has an **Undo** link
//!   too, so every change can be taken back on its own.  The newest step is undone as
//!   **Edit ▸ Undo** would.  An older one is undone by going back through the undo history to
//!   it (many edits keep the whole file from before them, so taking one back out of order would
//!   also take back what came after it), then the assistant's later calls are made again from
//!   their arguments, so only the change asked for is gone.  A later call that needed it fails,
//!   and the status bar says why.  When the person's own edit, or an applied review, came after
//!   it, those steps move to **Redo** instead, and nothing is lost.
//! * **Stop.**  [`Activity::stop`] refuses every further call of the turn that changes
//!   something; looking (the read and view tools) still works.  The assistant is told why.  A
//!   call that names a new request, or a client connecting again, starts a new turn.
//! * **The limit.**  A turn makes at most the calls the [policy](super::policy::AssistantPolicy) allows; the
//!   assistant is told when it has made them all.
//! * **The log.**  It lasts for the session, or is saved with what Chassis remembers about the
//!   project ([`Activity::saved`]), or is not kept, as the policy says.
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

use super::policy;
use super::safety;
use super::tools_write::{self, AssistantEdit, UNDO_PREFIX};
use crate::app::ChassisState;
use crate::commands::catalog::Applied;
use crate::resource_commands;

/// What the status bar says while a client is connected, before the client's name.
pub const CONNECTED: &str = "Assistant connected";

/// What the status bar says while the [chat](super::chat) is on and no client is connected.
pub const BUILT_IN: &str = "Assistant: built in";

/// The longest argument value a call's line in the log shows, in characters.
const DETAIL_MAX: usize = 32;

/// What a call refused after **Stop** answers the assistant.
pub const STOPPED: &str = "The person pressed Stop in Chassis: calls that change the project \
are refused for this request. Tell the person, and pass a new `request` when they ask for \
something else.";

/// How many turns are saved with the workspace, the newest.
pub const MAX_SAVED_TURNS: usize = 50;

/// One turn of a log saved with the workspace: what was asked, and each call's line.  It has no
/// **Undo**: the undo history is not saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedTurn {
    /// The person's request; empty when no call named one.
    pub request: String,
    /// Each call's tool and its main arguments, as [`CallEntry`] has them.
    pub calls: Vec<(String, String)>,
}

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
    /// The position, in its turn's steps, of the undo step that holds this call's edits;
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
    /// The step holds the whole turn's edits, so none of its calls has an **Undo** of its own.
    grouped: bool,
    /// Every edit was made by a call listed in the turn, so the step can be made again from
    /// the calls' arguments; an applied review can't.
    replayable: bool,
    /// How many changes it holds: one for each call that made some of its edits.
    changes: usize,
    /// Its place among the steps of every turn, in the order recorded.
    order: usize,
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
    /// The turn is a reply's in the [chat](super::chat), so a client's calls never join it.
    chat: bool,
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
            chat: false,
        }
    }

    /// Checks that a call may be made in this turn.
    ///
    /// # Arguments
    ///
    /// * `changes` - The call can change the project.
    /// * `max_calls` - How many such calls a turn may make.
    ///
    /// # Returns
    ///
    /// `Ok` when it may be made.
    ///
    /// # Errors
    ///
    /// As [`Activity::begin`] has them.
    fn check(&self, changes: bool, max_calls: u32) -> Result<(), String> {
        if !changes {
            return Ok(());
        }

        if self.stopped {
            return Err(STOPPED.to_string());
        }

        let made = self
            .calls
            .iter()
            .filter(|call| !super::changes_nothing(&call.tool))
            .count();

        if made >= max_calls as usize {
            return Err(format!(
                "this request has made {max_calls} calls that can change something, the \
                 most the person allows for one: tell the person what is done and what is left"
            ));
        }

        Ok(())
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

    /// Returns how many of the turn's changes its **Undo** would take back now.
    ///
    /// # Returns
    ///
    /// The count: one for each call whose edits are in the project; 0 when there is nothing to
    /// undo.
    pub fn changes(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| step.can_undo())
            .map(|step| step.changes)
            .sum()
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
            .filter(|step| !step.grouped)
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
    /// The call running now that is not the last listed: one that waited for the person, or one
    /// made again after an earlier change was undone.  By its turn and its position in the
    /// turn's calls; its new edits become its step.
    replaying: Option<(usize, usize)>,
    /// The call listed last, by its turn and its position in the turn's calls.
    listed: Option<(usize, usize)>,
    /// How many undo steps were recorded.
    recorded: usize,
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

    /// Starts a turn for a request sent in the [chat](super::chat), before its first call.  The
    /// reply's calls are listed in it with [`begin_in`](Activity::begin_in).
    ///
    /// # Arguments
    ///
    /// * `request` - The request, which the reply's calls name too.
    ///
    /// # Returns
    ///
    /// The turn's position in [`turns`](Activity::turns).
    pub(crate) fn start(&mut self, request: &str) -> usize {
        self.fresh = false;
        self.turns.push(Turn {
            chat: true,
            ..Turn::new(request)
        });
        self.turns.len() - 1
    }

    /// Ends the turn of a chat's reply, so there is nothing of it left to stop.  A client's turn
    /// that started meanwhile goes on.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position, as [`start`](Activity::start) gave it.
    pub(crate) fn finish(&mut self, turn: usize) {
        if turn + 1 == self.turns.len() {
            self.fresh = true;
        }
    }

    /// Stops the turn of a chat's reply, and ends it.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position, as [`start`](Activity::start) gave it.
    pub(crate) fn stop_reply(&mut self, turn: usize) {
        if let Some(reply) = self.turns.get_mut(turn) {
            reply.stopped = true;
        }

        self.finish(turn);
    }

    /// Lists a call of a chat's reply in the reply's own turn, also when a client's turn
    /// started meanwhile, or refuses it as [`begin`](Activity::begin) does.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position, as [`start`](Activity::start) gave it.
    /// * `tool` - The tool's name.
    /// * `arguments` - Its arguments.
    /// * `changes` - The call can change the project.
    /// * `max_calls` - How many such calls a turn may make.
    ///
    /// # Returns
    ///
    /// `Ok` once the call is listed.
    ///
    /// # Errors
    ///
    /// As [`begin`](Activity::begin) has them; the call is not listed.
    pub(crate) fn begin_in(
        &mut self,
        turn: usize,
        tool: &str,
        arguments: &Value,
        changes: bool,
        max_calls: u32,
    ) -> Result<(), String> {
        self.turns
            .get(turn)
            .ok_or_else(|| STOPPED.to_string())?
            .check(changes, max_calls)?;
        self.list(turn, tool, arguments);

        // A client that connected meanwhile starts a turn of its own anyway, and Stop must still
        // have the reply to stop.
        if turn + 1 == self.turns.len() {
            self.fresh = false;
        }

        Ok(())
    }

    /// Adds a call to a turn.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position.
    /// * `tool` - The tool's name.
    /// * `arguments` - Its arguments.
    fn list(&mut self, turn: usize, tool: &str, arguments: &Value) {
        let calls = &mut self.turns[turn].calls;

        calls.push(CallEntry {
            tool: tool.to_string(),
            detail: detail(arguments),
            arguments: arguments.clone(),
            step: None,
        });
        self.listed = Some((turn, calls.len() - 1));
    }

    /// Lists a call in its turn, starting a new turn when it names a new request, or refuses
    /// it when its turn was stopped.
    ///
    /// # Arguments
    ///
    /// * `tool` - The tool's name.
    /// * `arguments` - Its arguments; a `request` string names the turn.
    /// * `changes` - The call can change the project (it is not a read or view tool).
    /// * `max_calls` - How many calls that can change something a turn may make, from the
    ///   [policy](super::policy::AssistantPolicy::max_calls).  Calls that only look are neither
    ///   counted nor refused: they can't name a request, so they could never start a new turn.
    ///
    /// # Returns
    ///
    /// The turn's position in [`turns`](Activity::turns).
    ///
    /// # Errors
    ///
    /// [`STOPPED`] when the call changes something and its turn was stopped, or a message when
    /// it changes something and the turn has made all such calls; the call is not listed.
    pub fn begin(
        &mut self,
        tool: &str,
        arguments: &Value,
        changes: bool,
        max_calls: u32,
    ) -> Result<usize, String> {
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
        let last = self
            .turns
            .last_mut()
            .filter(|turn| !fresh && !turn.chat && same(turn));

        if let Some(turn) = last {
            turn.check(changes, max_calls)?;

            if let Some(request) = request {
                turn.request = request.to_string();
            }
        } else {
            self.turns.push(Turn::new(request.unwrap_or_default()));
        }

        let turn = self.turns.len() - 1;

        self.list(turn, tool, arguments);
        Ok(turn)
    }

    /// Returns the call listed last: the one running while a client's or the chat's call runs.
    ///
    /// # Returns
    ///
    /// Its turn's position in [`turns`](Activity::turns) and its position in the turn's calls;
    /// `None` before the first call.
    pub fn last_call(&self) -> Option<(usize, usize)> {
        self.listed
    }

    /// Finds the turn edits belong to.
    ///
    /// # Arguments
    ///
    /// * `request` - The request they were made for; empty for the turn under way.  Used when
    ///   `call` is `None`.
    /// * `call` - The call that made them, by its turn and its position in the turn's calls.
    ///
    /// # Returns
    ///
    /// The turn's position; `None` when there is no turn (a tool run outside a client's call,
    /// as tests do).
    pub(crate) fn turn_of(&self, request: &str, call: Option<(usize, usize)>) -> Option<usize> {
        let request = request.trim();

        call.map(|(turn, _)| turn)
            .filter(|&turn| turn < self.turns.len())
            .or_else(|| {
                self.turns
                    .iter()
                    .rposition(|turn| !request.is_empty() && turn.request == request)
            })
            .or_else(|| self.turns.len().checked_sub(1))
    }

    /// Lists an undo step that was just recorded in its turn.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position.
    /// * `call` - The call that made the edits, by its turn and its position in the turn's
    ///   calls; `None` for edits of several calls, as **Apply** records.
    /// * `edits` - The edits.
    /// * `live` - The step's flag, which the undo step keeps up to date.
    /// * `grouped` - The step holds the whole turn's edits, not this call's alone.
    /// * `changes` - How many calls made the edits.
    fn record_edits(
        &mut self,
        turn: usize,
        call: Option<(usize, usize)>,
        edits: SharedEdits,
        live: Rc<Cell<bool>>,
        grouped: bool,
        changes: usize,
    ) {
        let index = turn;

        if let Some(turn) = self.turns.get_mut(index) {
            turn.steps.push(TurnStep {
                edits,
                live,
                grouped,
                replayable: call.is_some(),
                changes,
                order: self.recorded,
            });
            self.recorded += 1;

            let last = turn.steps.len() - 1;

            self.link(index, call, last);
        }
    }

    /// Notes that a call's edits joined the undo step of its turn that is newest in the undo
    /// history.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position.
    /// * `call` - The call, as in [`record_edits`](Activity::record_edits).
    /// * `changes` - How many calls made the edits.
    fn merge_edits(&mut self, turn: usize, call: Option<(usize, usize)>, changes: usize) {
        let Some(steps) = self.turns.get_mut(turn).map(|turn| &mut turn.steps) else {
            return;
        };

        // A step that was undone is no longer in the history, so it is not the one.
        if let Some(index) = steps.iter().rposition(TurnStep::can_undo) {
            steps[index].replayable &= call.is_some();
            steps[index].changes += changes;
            self.link(turn, call, index);
        }
    }

    /// Points a call at one of its turn's undo steps.  A call made again gets its new step.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position.
    /// * `call` - The call; `None` for none.
    /// * `step` - The step's position in the turn's steps.
    fn link(&mut self, turn: usize, call: Option<(usize, usize)>, step: usize) {
        if let Some(entry) = self
            .turns
            .get_mut(turn)
            .zip(call)
            .and_then(|(turn, (_, call))| turn.calls.get_mut(call))
        {
            entry.step = Some(step);
        }
    }

    /// Returns the undo steps that can be undone now, oldest first: the steps of a chat's reply
    /// and of a client's turn may alternate.
    ///
    /// # Returns
    ///
    /// Each step's turn, its position in the turn's steps, and its flag.
    fn undoable_steps(&self) -> Vec<(usize, usize, Rc<Cell<bool>>)> {
        let mut steps: Vec<(usize, usize, &TurnStep)> = self
            .turns
            .iter()
            .enumerate()
            .flat_map(|(turn, entry)| {
                entry
                    .steps
                    .iter()
                    .enumerate()
                    .filter(|(_, step)| step.can_undo())
                    .map(move |(index, step)| (turn, index, step))
            })
            .collect();

        steps.sort_by_key(|(.., step)| step.order);
        steps
            .into_iter()
            .map(|(turn, index, step)| (turn, index, step.live.clone()))
            .collect()
    }

    /// Returns the calls whose edits an undo step holds, when it can be made again from them.
    ///
    /// # Arguments
    ///
    /// * `turn` - The turn's position.
    /// * `step` - The step's position in the turn's steps.
    ///
    /// # Returns
    ///
    /// The calls, by their turn and position; `None` when the step holds an applied review or
    /// a deletion, which are not made again without the person.
    fn calls_of(&self, turn: usize, step: usize) -> Option<Vec<(usize, usize)>> {
        let entry = self.turns.get(turn)?;

        if !entry.steps.get(step)?.replayable {
            return None;
        }

        let calls = entry
            .calls
            .iter()
            .enumerate()
            .filter(|(_, call)| call.step == Some(step));

        if calls
            .clone()
            .any(|(_, call)| safety::is_destructive(&call.tool))
        {
            return None;
        }

        Some(calls.map(|(index, _)| (turn, index)).collect())
    }

    /// Notes which call runs now, while a call that waited for the person runs, or one is made
    /// again: its edits are listed under it.
    ///
    /// # Arguments
    ///
    /// * `call` - The call, as [`last_call`](Activity::last_call) gave it; `None` once it ended.
    pub(crate) fn set_running(&mut self, call: Option<(usize, usize)>) {
        self.replaying = call;
    }

    /// Forgets every turn but the one under way, whose calls **Stop** and the limit still need.
    /// The turns' positions stay as they are.
    ///
    /// # Arguments
    ///
    /// * `reply` - The turn of the chat's reply being written, which is under way too; `None`
    ///   for none.
    pub(crate) fn forget_earlier(&mut self, reply: Option<usize>) {
        if let Some((_, earlier)) = self.turns.split_last_mut() {
            for (index, turn) in earlier.iter_mut().enumerate() {
                if Some(index) != reply {
                    *turn = Turn::new("");
                }
            }
        }
    }

    /// Returns the log to save with the workspace: the newest [`MAX_SAVED_TURNS`] turns.  Only
    /// what the panel shows is kept, not the calls' whole arguments.
    ///
    /// # Returns
    ///
    /// The turns, oldest first.
    pub fn saved(&self) -> Vec<SavedTurn> {
        let turns: Vec<SavedTurn> = self
            .turns
            .iter()
            .filter(|turn| !turn.calls.is_empty())
            .map(|turn| SavedTurn {
                request: turn.request.clone(),
                calls: turn
                    .calls
                    .iter()
                    .map(|call| (call.tool.clone(), call.detail.clone()))
                    .collect(),
            })
            .collect();
        let first = turns.len().saturating_sub(MAX_SAVED_TURNS);

        turns[first..].to_vec()
    }

    /// Replaces the log with one saved with the workspace.  The next call starts a new turn.
    ///
    /// # Arguments
    ///
    /// * `turns` - The turns, as [`saved`](Activity::saved) returned them.
    pub fn restore(&mut self, turns: &[SavedTurn]) {
        self.turns = turns
            .iter()
            .map(|saved| Turn {
                calls: saved
                    .calls
                    .iter()
                    .map(|(tool, detail)| CallEntry {
                        tool: tool.clone(),
                        detail: detail.clone(),
                        arguments: Value::Null,
                        step: None,
                    })
                    .collect(),
                ..Turn::new(&saved.request)
            })
            .collect();
        self.fresh = true;
        self.listed = None;
    }
}

/// Records edits an assistant just made, already applied, as one undo step named for its
/// request, and lists the step in its turn.  When the policy groups each turn as one undo step,
/// the edits join the turn's last step, if it is still the newest in the undo history.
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
/// * `changes` - How many calls made them.
pub(crate) fn record(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    description: String,
    request: &str,
    call: Option<(usize, usize)>,
    applied: Applied,
    changes: usize,
) {
    let turn = state.assistant.activity.turn_of(request, call);

    record_in(state, ui, turn, description, call, applied, changes);
}

/// Records edits as [`record`] does, in a turn that is already known.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `turn` - The turn's position, as [`Activity::turn_of`] gives it; `None` for no turn.
/// * `description` - The step's name.
/// * `call` - The call whose edits these are, alone; `None` for edits of several calls.
/// * `applied` - The edits, already made, in order.
/// * `changes` - How many calls made them.
pub(crate) fn record_in(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    turn: Option<usize>,
    description: String,
    call: Option<(usize, usize)>,
    applied: Applied,
    changes: usize,
) {
    let grouped = policy::of(state).group_turns;
    let activity = &mut state.assistant.activity;
    let edits = SharedEdits::new(applied);
    let live = Rc::new(Cell::new(true));

    // A turn without a request yet keeps the name of its first change.
    let name = turn
        .filter(|&turn| grouped && !activity.turns[turn].request.trim().is_empty())
        .map_or(description, |turn| activity.turns[turn].undo_name());

    ui.record_command(AssistantEdit {
        description: name,
        steps: edits.clone(),
        live: live.clone(),
        group: turn.filter(|_| grouped),
        named: turn.is_some_and(|turn| !activity.turns[turn].request.trim().is_empty()),
    });

    // A step that took these edits in has emptied them.
    if let Some(turn) = turn {
        if edits.is_empty() {
            activity.merge_edits(turn, call, changes);
        } else {
            activity.record_edits(turn, call, edits, live, grouped, changes);
        }
    }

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
/// connected, or else [`BUILT_IN`] while the [chat](super::chat) is on, if the policy shows the
/// indicator, then how many changes wait for review, when any do.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The fields' text; empty while there is no assistant and nothing waits.
pub fn status_fields(state: &ChassisState) -> Vec<String> {
    let mut fields = Vec::new();

    if policy::of(state).show_indicator {
        match state.assistant.activity.client() {
            Some("") => fields.push(CONNECTED.to_string()),
            Some(client) => fields.push(format!("{CONNECTED}: {client}")),
            None if state.assistant.chat.is_on() => fields.push(BUILT_IN.to_string()),
            None => {}
        }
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
    let before = state.assistant.activity.undoable_steps();
    let mut undone = 0;

    // Each target is in the history (`can_undo`), so this ends at the oldest of them.
    while targets.iter().any(|live| live.get()) && ui.undo(state) {
        undone += 1;
    }

    let is_target = |live: &Rc<Cell<bool>>| targets.iter().any(|target| Rc::ptr_eq(target, live));
    let later: Vec<(usize, usize)> = before
        .iter()
        .filter(|(.., live)| !live.get() && !is_target(live))
        .map(|&(turn, step, _)| (turn, step))
        .collect();
    // Only the assistant's own calls came after the targets: they can be made again.
    let calls: Option<Vec<(usize, usize)>> = (undone == targets.len() + later.len())
        .then(|| {
            later
                .iter()
                .map(|&(turn, step)| state.assistant.activity.calls_of(turn, step))
                .collect::<Option<Vec<_>>>()
        })
        .flatten()
        .map(|calls| calls.concat());
    let only_calls = calls.is_some();
    let failures = replay(state, ui, &calls.unwrap_or_default());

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

        state.assistant.activity.set_running(Some((turn, call)));
        state.assistant.review.holding = false;
        state.assistant.review.call = Some((tool.clone(), arguments.clone()));

        let reply = super::run_tool(state, ui, &tool, &arguments);

        state.assistant.review.call = None;
        state.assistant.activity.set_running(None);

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

    /// More calls than any of these tests makes.
    const LIMIT: u32 = 200;

    #[test]
    fn calls_for_one_request_are_one_turn() {
        let mut activity = Activity::default();

        activity
            .begin(
                "get_form",
                &json!({ "name": "ContactDialog" }),
                false,
                LIMIT,
            )
            .unwrap();
        activity
            .begin(
                "add_widget",
                &json!({ "request": "add a Help button", "type": "Button", "name": "HelpButton" }),
                true,
                LIMIT,
            )
            .unwrap();
        activity
            .begin("render_form", &json!({}), false, LIMIT)
            .unwrap();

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
            .begin("add_widget", &json!({ "request": "add Help" }), true, LIMIT)
            .unwrap();
        activity
            .begin(
                "set_properties",
                &json!({ "request": "make OK default" }),
                true,
                LIMIT,
            )
            .unwrap();

        assert_eq!(activity.turns().len(), 2);
        assert_eq!(activity.turns()[1].request, "make OK default");
    }

    #[test]
    fn stop_refuses_changes_until_a_new_request() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true, LIMIT)
            .unwrap();
        assert!(activity.can_stop());
        activity.stop();
        assert!(!activity.can_stop());

        assert_eq!(
            activity.begin(
                "set_properties",
                &json!({ "request": "add Help" }),
                true,
                LIMIT
            ),
            Err(STOPPED.to_string())
        );
        assert_eq!(
            activity.begin("build", &json!({}), true, LIMIT),
            Err(STOPPED.to_string())
        );
        // Looking changes nothing, so it still works.
        assert!(activity.begin("get_form", &json!({}), false, LIMIT).is_ok());
        assert_eq!(activity.turns()[0].calls.len(), 2);

        assert_eq!(
            activity.begin(
                "add_widget",
                &json!({ "request": "add Cancel" }),
                true,
                LIMIT
            ),
            Ok(1)
        );
        assert!(activity.can_stop());
    }

    #[test]
    fn a_client_connecting_again_starts_a_new_turn() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true, LIMIT)
            .unwrap();
        activity.stop();
        activity.set_client(Some("Claude Code".into()));

        assert_eq!(activity.begin("build", &json!({}), true, LIMIT), Ok(1));
        assert_eq!(activity.client(), Some("Claude Code"));
    }

    #[test]
    fn edits_go_to_the_turn_of_their_request() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true, LIMIT)
            .unwrap();
        activity
            .begin(
                "add_widget",
                &json!({ "request": "add Cancel" }),
                true,
                LIMIT,
            )
            .unwrap();

        let live = Rc::new(Cell::new(true));
        let turn = activity.turn_of("add Help", None).unwrap();

        activity.record_edits(turn, None, SharedEdits::default(), live, false, 1);
        assert_eq!(activity.turns()[0].steps.len(), 1);
        assert!(activity.turns()[1].steps.is_empty());
        // Empty edits change nothing, so there is nothing to undo.
        assert!(!activity.turns()[0].can_undo());
    }

    #[test]
    fn the_chats_calls_join_the_turn_its_message_started() {
        let mut activity = Activity::default();
        let named = json!({ "request": "add Help" });

        activity.begin("add_widget", &named, true, LIMIT).unwrap();
        // The same words again are another request.
        assert_eq!(activity.start("add Help"), 1);
        activity
            .begin_in(1, "get_form", &json!({}), false, 1)
            .unwrap();
        activity.begin_in(1, "add_widget", &named, true, 1).unwrap();
        assert_eq!(activity.last_call(), Some((1, 1)));
        // The limit and Stop hold as they do for a client's calls.
        assert!(activity.begin_in(1, "add_widget", &named, true, 1).is_err());
        activity.finish(1);
        assert!(!activity.can_stop());
        assert_eq!(activity.begin("get_form", &json!({}), false, LIMIT), Ok(2));
    }

    #[test]
    fn a_reply_and_a_client_keep_their_own_turns() {
        let mut activity = Activity::default();
        let named = json!({ "request": "add Help" });

        assert_eq!(activity.start("add Help"), 0);
        // A client's calls don't join the reply's turn, whatever they name.
        assert_eq!(activity.begin("get_form", &json!({}), false, LIMIT), Ok(1));
        assert_eq!(activity.begin("add_widget", &named, true, LIMIT), Ok(1));
        // Nor do the reply's join the client's.
        activity
            .begin_in(0, "get_form", &json!({}), false, LIMIT)
            .unwrap();
        assert_eq!(activity.last_call(), Some((0, 0)));
        activity.forget_earlier(Some(0));
        assert_eq!(activity.turns()[0].calls.len(), 1);

        // Stopping the reply leaves the client's turn under way.
        activity.stop_reply(0);
        assert_eq!(
            activity.begin_in(0, "add_widget", &named, true, LIMIT),
            Err(STOPPED.to_string())
        );
        assert!(activity.can_stop());
        assert_eq!(activity.begin("add_widget", &named, true, LIMIT), Ok(1));
    }

    #[test]
    fn a_call_gets_the_step_of_its_own_edits() {
        let mut activity = Activity::default();

        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true, LIMIT)
            .unwrap();
        activity
            .begin("get_form", &json!({}), false, LIMIT)
            .unwrap();
        activity
            .begin("add_widget", &json!({ "request": "add Help" }), true, LIMIT)
            .unwrap();
        assert_eq!(activity.last_call(), Some((0, 2)));

        for call in [(0, 0), (0, 2)] {
            let live = Rc::new(Cell::new(true));

            activity.record_edits(0, Some(call), SharedEdits::default(), live, false, 1);
        }

        let turn = &activity.turns()[0];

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

    #[test]
    fn a_turn_makes_at_most_the_calls_allowed() {
        let mut activity = Activity::default();
        let named = json!({ "request": "add Help" });

        for _ in 0..3 {
            activity.begin("add_widget", &named, true, 3).unwrap();
        }

        let refused = activity.begin("add_widget", &named, true, 3).unwrap_err();

        assert!(refused.contains("3 calls"), "{refused}");
        assert_eq!(activity.turns()[0].calls.len(), 3);
        // The next request has its own calls.
        assert_eq!(
            activity.begin("add_widget", &json!({ "request": "add OK" }), true, 3),
            Ok(1)
        );
    }

    #[test]
    fn looking_never_uses_up_the_calls_of_a_turn() {
        let mut activity = Activity::default();

        for _ in 0..5 {
            assert_eq!(activity.begin("get_form", &Value::Null, false, 2), Ok(0));
        }

        // The calls that change something still have the whole limit, and looking goes on after.
        let named = json!({ "request": "add Help" });

        for _ in 0..2 {
            assert_eq!(activity.begin("add_widget", &named, true, 2), Ok(0));
        }

        assert!(activity.begin("add_widget", &named, true, 2).is_err());
        assert_eq!(activity.begin("get_form", &Value::Null, false, 2), Ok(0));
    }

    #[test]
    fn a_saved_log_comes_back_without_undo() {
        let mut activity = Activity::default();

        for n in 0..MAX_SAVED_TURNS + 2 {
            activity
                .begin(
                    "add_widget",
                    &json!({ "request": format!("request {n}"), "name": "HelpButton" }),
                    true,
                    LIMIT,
                )
                .unwrap();
        }

        let saved = activity.saved();
        let mut opened = Activity::default();

        assert_eq!(saved.len(), MAX_SAVED_TURNS);
        assert_eq!(saved[0].request, "request 2");
        opened.restore(&saved);
        assert_eq!(opened.saved(), saved);
        assert_eq!(opened.turns()[0].calls[0].line(), "add_widget  HelpButton");
        assert!(!opened.turns()[0].can_undo() && !opened.can_stop());
        // The next call is a turn of its own.
        assert_eq!(
            opened.begin("get_form", &json!({}), false, LIMIT),
            Ok(MAX_SAVED_TURNS)
        );
    }

    #[test]
    fn forgetting_keeps_the_turn_under_way() {
        let mut activity = Activity::default();

        for request in ["add Help", "add OK"] {
            activity
                .begin("add_widget", &json!({ "request": request }), true, LIMIT)
                .unwrap();
        }

        activity.forget_earlier(None);
        assert_eq!(activity.saved().len(), 1);
        assert_eq!(activity.last_call(), Some((1, 0)));
        assert!(activity.can_stop());
    }
}
