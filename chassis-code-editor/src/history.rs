//! Undo history: the edits of an editor, grouped into steps.
//!
//! Every edit an [`EditorState`](crate::EditorState) makes is a [`Transaction`] with an inverse,
//! and the history keeps them. One **step** is what a single undo reverts:
//!
//! - Consecutive typing (one character after another, with the caret where the last one left
//!   it) is **one step**, so typing a word and undoing removes the whole word.
//! - A **pause** (see [`History::pause`]), a caret or selection change, a deletion, a paste, a
//!   new line, or an edit applied by the program starts a **new step**.
//! - Edits made inside [`History::begin_group`] and [`History::end_group`] are **one step**
//!   whatever they are, so the code Chassis generates for a designer change undoes together
//!   with that change.
//!
//! Undo puts the selection back as it was before the step; redo as it was after it. A new edit
//! empties the redo stack.
//!
//! The history is part of the editing core, which has no dependency on Pushrod's engine, so it
//! keeps its own stacks of transactions rather than the application's command stack; the
//! [`CodeEditor`](crate::CodeEditor) widget runs Ctrl+Z and Ctrl+Y on it.

use std::time::{Duration, Instant};

use crate::command::AppliedEdit;
use crate::selection::Selection;
use crate::transaction::Transaction;

/// How long a pause in typing is before the next character starts a new step.
pub const DEFAULT_PAUSE: Duration = Duration::from_millis(1_000);

/// How many steps are kept; the oldest is dropped past it.
pub const DEFAULT_LIMIT: usize = 1_000;

/// What kind of edit an [`AppliedEdit`] is, which decides whether it joins the step before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditKind {
    /// One character typed at a caret with nothing selected: joins a typing step before it.
    Typing,
    /// Anything else: a deletion, a paste, a new line, an indent, or an edit made by the
    /// program. Always a step of its own (unless inside a group).
    Other,
}

/// One edit in a step: the transaction and the one that undoes it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    /// The transaction that was applied.
    transaction: Transaction,
    /// The transaction that undoes it.
    inverse: Transaction,
}

/// One undo step: edits that are undone and redone together.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    /// The edits, in the order they were made.
    entries: Vec<Entry>,
    /// The selection before the first edit.
    selection_before: Selection,
    /// The selection after the last edit.
    selection_after: Selection,
    /// Whether the step is typing that the next character may join.
    typing: bool,
    /// When the last edit of the step was made.
    last_edit: Instant,
}

/// The undo and redo stacks of an editor.
///
/// ```
/// use chassis_code_editor::{Command, EditorState};
///
/// let mut editor = EditorState::from_text("");
/// for letter in ["h", "e", "l", "l", "o"] {
///     editor.execute(Command::Insert(letter.into()));
/// }
/// assert_eq!(editor.history().undo_len(), 1);
///
/// editor.undo();
/// assert_eq!(editor.document().text(), "");
/// editor.redo();
/// assert_eq!(editor.document().text(), "hello");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    /// The steps that can be undone, the latest last.
    undo: Vec<Step>,
    /// The steps that can be redone, the next one last.
    redo: Vec<Step>,
    /// How many steps are kept.
    limit: usize,
    /// How long a pause in typing starts a new step.
    pause: Duration,
    /// Whether the next edit must start a step (after a caret move, an undo, or a seal).
    sealed: bool,
    /// How many groups are open.
    group_depth: usize,
    /// The step the open group is building, so its edits join it.
    group_open: bool,
}

impl Default for History {
    /// Creates an empty history, keeping [`DEFAULT_LIMIT`] steps and pausing after
    /// [`DEFAULT_PAUSE`].
    ///
    /// # Returns
    ///
    /// The history.
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit: DEFAULT_LIMIT,
            pause: DEFAULT_PAUSE,
            sealed: true,
            group_depth: 0,
            group_open: false,
        }
    }
}

impl History {
    /// Creates an empty history.
    ///
    /// # Returns
    ///
    /// The history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Says whether there is a step to undo.
    ///
    /// # Returns
    ///
    /// `true` when [`EditorState::undo`](crate::EditorState::undo) would change the text.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Says whether there is a step to redo.
    ///
    /// # Returns
    ///
    /// `true` when [`EditorState::redo`](crate::EditorState::redo) would change the text.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Returns how many steps can be undone.
    ///
    /// # Returns
    ///
    /// The number of steps.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Returns how many steps can be redone.
    ///
    /// # Returns
    ///
    /// The number of steps.
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Returns how long a pause in typing starts a new step.
    ///
    /// # Returns
    ///
    /// The pause; [`DEFAULT_PAUSE`] unless changed.
    pub fn pause(&self) -> Duration {
        self.pause
    }

    /// Sets how long a pause in typing starts a new step.
    ///
    /// # Arguments
    ///
    /// * `pause` - The pause; zero makes every character a step of its own.
    pub fn set_pause(&mut self, pause: Duration) {
        self.pause = pause;
    }

    /// Returns how many steps are kept.
    ///
    /// # Returns
    ///
    /// The limit; [`DEFAULT_LIMIT`] unless changed.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Sets how many steps are kept, dropping the oldest past it.
    ///
    /// # Arguments
    ///
    /// * `limit` - The number of steps; zero counts as one.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
        self.trim();
    }

    /// Forgets every step, as when a new file is opened.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.sealed = true;
        self.group_open = false;
    }

    /// Ends the current typing step, so the next edit starts a new one. Moving the caret does
    /// this by itself.
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    /// Starts a group: every edit until the matching [`History::end_group`] is one step, so
    /// one undo reverts all of them. Groups nest; only the outermost counts.
    pub fn begin_group(&mut self) {
        if self.group_depth == 0 {
            self.sealed = true;
            self.group_open = false;
        }
        self.group_depth += 1;
    }

    /// Ends the group started by the last [`History::begin_group`].
    pub fn end_group(&mut self) {
        self.group_depth = self.group_depth.saturating_sub(1);

        if self.group_depth == 0 {
            self.group_open = false;
            self.sealed = true;
        }
    }

    /// Records an edit that was just applied, at the current time.
    ///
    /// # Arguments
    ///
    /// * `edit` - The edit.
    /// * `kind` - Whether it is typing, which joins the typing step before it.
    pub fn record(&mut self, edit: &AppliedEdit, kind: EditKind) {
        self.record_at(edit, kind, Instant::now());
    }

    /// Records an edit that was just applied, made at `now`.
    ///
    /// # Arguments
    ///
    /// * `edit` - The edit.
    /// * `kind` - Whether it is typing, which joins the typing step before it.
    /// * `now` - When the edit was made; a gap longer than [`History::pause`] since the last
    ///   typing starts a new step.
    pub fn record_at(&mut self, edit: &AppliedEdit, kind: EditKind, now: Instant) {
        if edit.transaction.is_empty() {
            return;
        }
        let entry = Entry {
            transaction: edit.transaction.clone(),
            inverse: edit.inverse.clone(),
        };
        self.redo.clear();

        let typing = kind == EditKind::Typing;
        let joins = if self.group_depth > 0 {
            self.group_open
        } else {
            typing
                && !self.sealed
                && self.undo.last().is_some_and(|step| {
                    step.typing
                        && step.selection_after == edit.selection_before
                        && now.saturating_duration_since(step.last_edit) <= self.pause
                })
        };

        if joins && let Some(step) = self.undo.last_mut() {
            step.entries.push(entry);
            step.selection_after = edit.selection_after;
            step.last_edit = now;
            step.typing &= typing;
        } else {
            self.undo.push(Step {
                entries: vec![entry],
                selection_before: edit.selection_before,
                selection_after: edit.selection_after,
                typing: typing && self.group_depth == 0,
                last_edit: now,
            });
            self.group_open = self.group_depth > 0;
            self.trim();
        }
        self.sealed = false;
    }

    /// Drops the oldest steps past the limit.
    fn trim(&mut self) {
        if self.undo.len() > self.limit {
            let extra = self.undo.len() - self.limit;

            self.undo.drain(..extra);
        }
    }

    /// Takes the step to undo and moves it to the redo stack.
    ///
    /// # Returns
    ///
    /// The inverse transactions to apply, latest first, and the selection to restore; `None`
    /// when there is nothing to undo.
    pub(crate) fn pop_undo(&mut self) -> Option<(Vec<Transaction>, Selection)> {
        let step = self.undo.pop()?;
        let work = step
            .entries
            .iter()
            .rev()
            .map(|e| e.inverse.clone())
            .collect();
        let selection = step.selection_before;

        self.redo.push(step);
        self.sealed = true;
        self.group_open = false;
        Some((work, selection))
    }

    /// Takes the step to redo and moves it back to the undo stack.
    ///
    /// # Returns
    ///
    /// The transactions to apply, earliest first, and the selection to restore; `None` when
    /// there is nothing to redo.
    pub(crate) fn pop_redo(&mut self) -> Option<(Vec<Transaction>, Selection)> {
        let step = self.redo.pop()?;
        let work = step.entries.iter().map(|e| e.transaction.clone()).collect();
        let selection = step.selection_after;

        self.undo.push(Step {
            typing: false,
            ..step
        });
        self.sealed = true;
        self.group_open = false;
        Some((work, selection))
    }
}
