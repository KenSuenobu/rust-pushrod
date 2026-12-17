//! Editing commands: insert, delete, move, and select, applied to a document and its selection.
//!
//! [`EditorState`] holds a [`Document`] and its [`Selection`] and runs [`Command`]s on them.
//! Every command that changes the text does so through one [`Transaction`], and reports it as
//! an [`AppliedEdit`] (with the transaction that undoes it), so undo, the view, and engine
//! events all learn about every edit in the same way.

use unicode_segmentation::UnicodeSegmentation;

use crate::api::Annotations;
use crate::buffer::{Document, EditError};
use crate::history::{EditKind, History};
use crate::indent::{self, IndentUnit};
use crate::selection::Selection;
use crate::transaction::Transaction;

/// The number of lines Page Up and Page Down move until the view sets the real page size.
pub const DEFAULT_PAGE_LINES: usize = 20;

/// Where a [`Command::Move`] or [`Command::Select`] takes the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Movement {
    /// One grapheme back; from the start of a line, to the end of the line before.
    CharLeft,
    /// One grapheme on; from the end of a line, to the start of the line after.
    CharRight,
    /// To the start of the word (or run of punctuation) before the caret.
    WordLeft,
    /// To the end of the word (or run of punctuation) after the caret.
    WordRight,
    /// One line up, at the preferred column; from the first line, to the start of the document.
    LineUp,
    /// One line down, at the preferred column; from the last line, to the end of the document.
    LineDown,
    /// To the start of the caret's line.
    LineStart,
    /// To the end of the caret's line, before its line ending.
    LineEnd,
    /// To the first character of the caret's line that is not a space or a tab; from there,
    /// to the start of the line. Pressed again, Home toggles between the two.
    Home,
    /// A page of lines up (see [`EditorState::page_lines`]), at the preferred column.
    PageUp,
    /// A page of lines down (see [`EditorState::page_lines`]), at the preferred column.
    PageDown,
    /// To the start of the document.
    DocumentStart,
    /// To the end of the document.
    DocumentEnd,
}

impl Movement {
    /// Says whether the movement goes up or down and so keeps the preferred column.
    ///
    /// # Returns
    ///
    /// `true` for line and page movements up and down.
    pub const fn is_vertical(self) -> bool {
        matches!(
            self,
            Self::LineUp | Self::LineDown | Self::PageUp | Self::PageDown
        )
    }
}

/// An editing command.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Command {
    /// Replaces the selection with the text (typing and paste); the caret ends after it.
    Insert(String),
    /// Deletes the selection, or the grapheme (or line ending) before the caret.
    DeleteBackward,
    /// Deletes the selection, or the grapheme (or line ending) after the caret.
    DeleteForward,
    /// Moves the caret and selects nothing. With a selection, `CharLeft` and `CharRight` go to
    /// its start and end.
    Move(Movement),
    /// Moves the caret and keeps the anchor, selecting the text between them.
    Select(Movement),
    /// Selects the whole document.
    SelectAll,
    /// Deletes the selection, or the text from the caret to where the movement takes it (such
    /// as a word back with Ctrl+Backspace).
    DeleteTo(Movement),
    /// Indents: when the selection spans more than one line, puts the text at the start of
    /// every line it touches and keeps it selected; otherwise replaces the selection with the
    /// text (Tab).
    Indent(String),
    /// Outdents every line the selection touches by up to this many columns of leading spaces,
    /// or one leading tab (Shift+Tab).
    Outdent(usize),
    /// Selects the word (or run of spaces or punctuation) at a byte offset (a double-click).
    SelectWordAt(usize),
    /// Selects the line at a byte offset, with its line ending (a triple-click).
    SelectLineAt(usize),
    /// Return: replaces the selection with a line ending and the indentation of the line, one
    /// level deeper after an opening bracket (see the [`indent`] module).
    NewLine,
    /// Types text as the keyboard does: the same as [`Command::Insert`], except that a closing
    /// bracket typed on a line of only indentation outdents the line by one level.
    Type(String),
}

/// An edit made to an [`EditorState`]: what changed, how to undo it, and the selections around
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedEdit {
    /// The transaction that was applied.
    pub transaction: Transaction,
    /// The transaction that undoes it.
    pub inverse: Transaction,
    /// The selection before the edit.
    pub selection_before: Selection,
    /// The selection after the edit.
    pub selection_after: Selection,
}

/// A document, its selection, and the page size: everything commands act on.
///
/// ```
/// use chassis_code_editor::{Command, EditorState, Movement};
///
/// let mut editor = EditorState::from_text("fn main() {}");
/// editor.execute(Command::Move(Movement::DocumentEnd));
/// editor.execute(Command::Move(Movement::CharLeft));
/// editor.execute(Command::Insert(" run(); ".into()));
/// assert_eq!(editor.document().text(), "fn main() { run(); }");
///
/// editor.execute(Command::Select(Movement::WordLeft));
/// editor.execute(Command::Select(Movement::WordLeft));
/// assert_eq!(editor.selected_text(), "run(); ");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorState {
    /// The text.
    document: Document,
    /// The selection, always inside the document and on character boundaries.
    selection: Selection,
    /// How many lines Page Up and Page Down move.
    page_lines: usize,
    /// The undo and redo stacks.
    history: History,
    /// The guarded ranges and decorations, moved with every edit.
    annotations: Annotations,
    /// What one level of indentation is in this document.
    indent_unit: IndentUnit,
    /// Why the command being run was refused, while [`EditorState::try_execute`] runs it.
    refused: Option<EditError>,
}

impl Default for EditorState {
    /// Creates an editor with an empty document.
    ///
    /// # Returns
    ///
    /// The editor, with the caret at the start.
    fn default() -> Self {
        Self::new(Document::new())
    }
}

impl EditorState {
    /// Creates an editor on `document`, with the caret at its start.
    ///
    /// # Arguments
    ///
    /// * `document` - The text to edit.
    ///
    /// # Returns
    ///
    /// The editor, moving [`DEFAULT_PAGE_LINES`] lines a page.
    pub fn new(document: Document) -> Self {
        Self {
            document,
            selection: Selection::default(),
            page_lines: DEFAULT_PAGE_LINES,
            history: History::new(),
            annotations: Annotations::default(),
            indent_unit: IndentUnit::default(),
            refused: None,
        }
    }

    /// Creates an editor on a document holding `text`, with the caret at its start.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to edit.
    ///
    /// # Returns
    ///
    /// The editor.
    pub fn from_text(text: &str) -> Self {
        Self::new(Document::from_text(text))
    }

    /// Returns the document.
    ///
    /// # Returns
    ///
    /// The document; change it with [`EditorState::execute`] or [`EditorState::apply`].
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Returns the selection.
    ///
    /// # Returns
    ///
    /// The selection.
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Sets the selection, as a mouse click or a find does.
    ///
    /// # Arguments
    ///
    /// * `selection` - The new selection; it is [clamped](Selection::clamp) into the document.
    pub fn set_selection(&mut self, selection: Selection) {
        self.selection = selection.clamp(&self.document);
        self.history.seal();
    }

    /// Returns the selected text.
    ///
    /// # Returns
    ///
    /// A copy of the text between the anchor and the caret (empty when nothing is selected).
    pub fn selected_text(&self) -> String {
        self.document
            .slice(self.selection.range())
            .unwrap_or_default()
    }

    /// Returns how many lines Page Up and Page Down move.
    ///
    /// # Returns
    ///
    /// The page size in lines, at least one.
    pub fn page_lines(&self) -> usize {
        self.page_lines
    }

    /// Sets how many lines Page Up and Page Down move, as the view does when it is resized.
    ///
    /// # Arguments
    ///
    /// * `lines` - The page size in lines; zero counts as one.
    pub fn set_page_lines(&mut self, lines: usize) {
        self.page_lines = lines.max(1);
    }

    /// Runs `command`.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to run.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` when the command only moved the selection, had nothing to do
    /// (such as Backspace at the start of the document), or would have changed text inside a
    /// guarded range (use [`EditorState::try_execute`] to learn which).
    pub fn execute(&mut self, command: Command) -> Option<AppliedEdit> {
        self.try_execute(command).ok().flatten()
    }

    /// Runs `command` unless it would change guarded text (see
    /// [`EditorState::add_guarded_range`]).
    ///
    /// # Arguments
    ///
    /// * `command` - The command to run.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` when the command only moved the selection or had nothing to do.
    ///
    /// # Errors
    ///
    /// [`EditError::Guarded`] when the command would change text inside a guarded range; the
    /// text and the selection are then unchanged.
    pub fn try_execute(&mut self, command: Command) -> Result<Option<AppliedEdit>, EditError> {
        self.try_execute_in(command, &mut |_| true)
    }

    /// Runs `command` like [`EditorState::try_execute`], knowing which text is code.
    ///
    /// [`Command::NewLine`] and [`Command::Type`] look at the brackets next to the caret; a
    /// bracket inside a string or a comment is no bracket, which only a parse tree knows.
    ///
    /// # Arguments
    ///
    /// * `command` - The command to run.
    /// * `is_code` - Says whether a byte offset is code (not inside a string or a comment).
    ///
    /// # Returns
    ///
    /// As for [`EditorState::try_execute`].
    ///
    /// # Errors
    ///
    /// [`EditError::Guarded`] when the command would change text inside a guarded range.
    pub fn try_execute_in(
        &mut self,
        command: Command,
        is_code: &mut dyn FnMut(usize) -> bool,
    ) -> Result<Option<AppliedEdit>, EditError> {
        self.refused = None;

        let edit = self.run(command, is_code);

        match self.refused.take() {
            Some(error) => Err(error),
            None => Ok(edit),
        }
    }

    /// Returns the guarded ranges and decorations.
    ///
    /// # Returns
    ///
    /// The annotations.
    pub(crate) fn annotations(&self) -> &Annotations {
        &self.annotations
    }

    /// Returns the guarded ranges and decorations, to change them.
    ///
    /// # Returns
    ///
    /// The annotations.
    pub(crate) fn annotations_mut(&mut self) -> &mut Annotations {
        &mut self.annotations
    }

    /// Says whether a guarded range refuses a command's transaction, and notes why.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction a command is about to apply.
    ///
    /// # Returns
    ///
    /// `true` when it is refused; [`EditorState::try_execute`] then reports the guard.
    fn refuses(&mut self, transaction: &Transaction) -> bool {
        self.refused = self.annotations.blocking(transaction, &self.document);
        self.refused.is_some()
    }

    /// Runs `command`; the body of [`EditorState::try_execute`].
    ///
    /// # Arguments
    ///
    /// * `command` - The command to run.
    /// * `is_code` - Says whether a byte offset is code (not inside a string or a comment).
    ///
    /// # Returns
    ///
    /// The edit made, or `None`.
    fn run(
        &mut self,
        command: Command,
        is_code: &mut dyn FnMut(usize) -> bool,
    ) -> Option<AppliedEdit> {
        match command {
            Command::Insert(text) => {
                let range = self.selection.range();
                if range.is_empty() && text.is_empty() {
                    return None;
                }
                let typing = range.is_empty()
                    && text != "\n"
                    && text != "\r\n"
                    && text.graphemes(true).count() == 1;
                let kind = if typing {
                    EditKind::Typing
                } else {
                    EditKind::Other
                };
                self.edit_as(Transaction::new().replace(range, text), kind)
            }
            Command::DeleteBackward => {
                let range = if self.selection.is_empty() {
                    let caret = self.selection.caret();
                    self.document.prev_grapheme(caret)..caret
                } else {
                    self.selection.range()
                };
                self.delete(range)
            }
            Command::DeleteForward => {
                let range = if self.selection.is_empty() {
                    let caret = self.selection.caret();
                    caret..self.document.next_grapheme(caret)
                } else {
                    self.selection.range()
                };
                self.delete(range)
            }
            Command::Move(movement) => {
                self.history.seal();
                let caret = self.target(movement, false);
                self.selection = Selection::caret_at(caret)
                    .with_preferred_column(self.next_preferred_column(movement));
                None
            }
            Command::Select(movement) => {
                self.history.seal();
                let caret = self.target(movement, true);
                self.selection = Selection::new(self.selection.anchor(), caret)
                    .with_preferred_column(self.next_preferred_column(movement));
                None
            }
            Command::SelectAll => {
                self.history.seal();
                self.selection = Selection::new(0, self.document.len());
                None
            }
            Command::DeleteTo(movement) => {
                let range = if self.selection.is_empty() {
                    let caret = self.selection.caret();
                    let target = self.target(movement, true);
                    caret.min(target)..caret.max(target)
                } else {
                    self.selection.range()
                };
                self.delete(range)
            }
            Command::Indent(unit) => self.indent(unit),
            Command::Outdent(columns) => self.outdent(columns),
            Command::SelectWordAt(offset) => {
                let range = self.word_at(offset);
                self.history.seal();
                self.selection = Selection::new(range.start, range.end);
                None
            }
            Command::NewLine => {
                let (transaction, caret) = indent::new_line(
                    &self.document,
                    self.selection.range(),
                    self.indent_unit,
                    is_code,
                );

                self.edit_with_caret(transaction, caret)
            }
            Command::Type(text) => {
                let mut chars = text.chars();
                let closing = chars.next().filter(|_| chars.next().is_none());
                let outdent = closing
                    .filter(|_| self.selection.is_empty())
                    .and_then(|bracket| {
                        let caret = self.selection.caret();

                        // The indentation before the caret must itself be code.
                        if caret == 0 || !is_code(caret - 1) {
                            return None;
                        }
                        indent::close_bracket(&self.document, caret, bracket, self.indent_unit)
                    });

                match outdent {
                    Some((transaction, caret)) => self.edit_with_caret(transaction, caret),
                    None => self.run(Command::Insert(text), is_code),
                }
            }
            Command::SelectLineAt(offset) => {
                self.history.seal();
                let line = self.document.line_of(offset.min(self.document.len()));
                let end = if line + 1 < self.document.line_count() {
                    self.document.line_start(line + 1)
                } else {
                    self.document.len()
                };
                self.selection = Selection::new(self.document.line_start(line), end);
                None
            }
        }
    }

    /// Returns the word (or run of spaces or punctuation) at an offset, as a double-click
    /// selects it.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset; past the end it counts as the end.
    ///
    /// # Returns
    ///
    /// The byte range of the run of graphemes of one kind that holds the grapheme at `offset`
    /// (the one before it at the end of a line). Empty on an empty line.
    pub fn word_at(&self, offset: usize) -> std::ops::Range<usize> {
        let document = &self.document;
        let offset = document.snap(offset.min(document.len()));
        let line = document.line_of(offset);
        let start = document.line_start(line);
        let text = document.line(line);
        let column = (offset - start).min(text.len());
        let graphemes: Vec<(usize, &str)> = text.grapheme_indices(true).collect();
        let Some(index) = graphemes
            .iter()
            .position(|(at, g)| column < at + g.len())
            .or_else(|| graphemes.len().checked_sub(1))
        else {
            return offset..offset;
        };
        let kind = class(graphemes[index].1);
        let first = graphemes[..index]
            .iter()
            .rposition(|(_, g)| class(g) != kind)
            .map_or(0, |i| i + 1);
        let last = graphemes[index..]
            .iter()
            .position(|(_, g)| class(g) != kind)
            .map_or(graphemes.len(), |i| index + i);
        let from = graphemes[first].0;
        let to = graphemes.get(last).map_or(text.len(), |(at, _)| *at);
        start + from..start + to
    }

    /// Returns the lines the selection touches, for indenting and outdenting: a selection that
    /// ends at the very start of a line does not touch that line.
    ///
    /// # Returns
    ///
    /// The first and last line, from zero.
    fn selected_lines(&self) -> (usize, usize) {
        let document = &self.document;
        let first = document.line_of(self.selection.start());
        let mut last = document.line_of(self.selection.end());
        if last > first && self.selection.end() == document.line_start(last) {
            last -= 1;
        }
        (first, last)
    }

    /// Runs [`Command::Indent`].
    ///
    /// # Arguments
    ///
    /// * `unit` - The text one level of indentation is.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` for an empty unit.
    fn indent(&mut self, unit: String) -> Option<AppliedEdit> {
        if unit.is_empty() {
            return None;
        }
        let document = &self.document;
        if document.line_of(self.selection.start()) == document.line_of(self.selection.end()) {
            return self.edit(Transaction::new().replace(self.selection.range(), unit));
        }
        let (first, last) = self.selected_lines();
        let transaction = (first..=last)
            .filter(|&line| document.line_start(line) < document.line_end(line))
            .fold(Transaction::new(), |t, line| {
                t.insert(document.line_start(line), unit.clone())
            });
        self.apply_keeping_selection(transaction)
    }

    /// Runs [`Command::Outdent`].
    ///
    /// # Arguments
    ///
    /// * `columns` - The most leading spaces to remove from each line.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` when no line touched is indented.
    fn outdent(&mut self, columns: usize) -> Option<AppliedEdit> {
        let document = &self.document;
        let (first, last) = self.selected_lines();
        let transaction = (first..=last).fold(Transaction::new(), |t, line| {
            let text = document.line(line);
            let remove = if text.starts_with('\t') {
                1
            } else {
                text.bytes()
                    .take(columns.max(1))
                    .take_while(|&b| b == b' ')
                    .count()
            };
            let start = document.line_start(line);
            if remove == 0 {
                t
            } else {
                t.delete(start..start + remove)
            }
        });
        self.apply_keeping_selection(transaction)
    }

    /// Applies a transaction built from the current selection, keeping the selection on the
    /// text it covered (mapped through the transaction).
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction; an empty one does nothing.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` for an empty transaction.
    fn apply_keeping_selection(&mut self, transaction: Transaction) -> Option<AppliedEdit> {
        if transaction.is_empty() || self.refuses(&transaction) {
            return None;
        }
        self.apply(transaction).ok()
    }

    /// Applies a transaction made elsewhere, such as code Chassis generates, and moves the
    /// selection with the text.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The changes, as offsets into the current text.
    ///
    /// # Returns
    ///
    /// The edit made, or why the transaction is not valid (the document is then unchanged).
    pub fn apply(&mut self, transaction: Transaction) -> Result<AppliedEdit, EditError> {
        let edit = self.apply_unrecorded(transaction)?;

        self.history.record(&edit, EditKind::Other);
        Ok(edit)
    }

    /// Applies a transaction and moves the selection with the text, without recording it.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The changes, as offsets into the current text.
    ///
    /// # Returns
    ///
    /// The edit made, or why the transaction is not valid.
    fn apply_unrecorded(&mut self, transaction: Transaction) -> Result<AppliedEdit, EditError> {
        let selection_before = self.selection;
        let inverse = self.document.apply(&transaction)?;
        self.selection = selection_before.map(&transaction);
        self.annotations.map(&transaction);
        Ok(AppliedEdit {
            transaction,
            inverse,
            selection_before,
            selection_after: self.selection,
        })
    }

    /// Deletes `range`, unless it is empty.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range to delete.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` for an empty range.
    fn delete(&mut self, range: std::ops::Range<usize>) -> Option<AppliedEdit> {
        if range.is_empty() {
            return None;
        }
        self.edit(Transaction::new().delete(range))
    }

    /// Applies a transaction built by a command from the current selection.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction; its ranges come from the selection, which is always
    ///   valid, so it always applies.
    ///
    /// # Returns
    ///
    /// The edit made, with the caret collapsed at the end of the change.
    fn edit(&mut self, transaction: Transaction) -> Option<AppliedEdit> {
        self.edit_as(transaction, EditKind::Other)
    }

    /// Applies a transaction built by a command and records it in the history.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction, as for [`EditorState::edit`].
    /// * `kind` - Whether it is typing, which joins the typing step before it.
    ///
    /// # Returns
    ///
    /// The edit made, with the caret collapsed at the end of the change.
    fn edit_as(&mut self, transaction: Transaction, kind: EditKind) -> Option<AppliedEdit> {
        if self.refuses(&transaction) {
            return None;
        }
        let mut edit = self.apply_unrecorded(transaction).ok()?;
        self.selection = Selection::caret_at(self.selection.caret().max(self.selection.anchor()));
        edit.selection_after = self.selection;
        self.history.record(&edit, kind);
        Some(edit)
    }

    /// Applies a transaction built by a command, and puts the caret where the command says.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction, built from the current selection.
    /// * `caret` - The caret's offset in the text after the transaction.
    ///
    /// # Returns
    ///
    /// The edit made, or `None` when a guarded range refuses it.
    fn edit_with_caret(&mut self, transaction: Transaction, caret: usize) -> Option<AppliedEdit> {
        if self.refuses(&transaction) {
            return None;
        }
        let mut edit = self.apply_unrecorded(transaction).ok()?;
        self.selection = Selection::caret_at(caret.min(self.document.len()));
        edit.selection_after = self.selection;
        self.history.record(&edit, EditKind::Other);
        Some(edit)
    }

    /// Returns what one level of indentation is in this document.
    ///
    /// # Returns
    ///
    /// The indent unit: [`IndentUnit::default`] (four spaces) until it is set.
    pub fn indent_unit(&self) -> IndentUnit {
        self.indent_unit
    }

    /// Sets what one level of indentation is in this document, for [`Command::NewLine`] and
    /// for outdenting a closing bracket. Text already in the document is not changed.
    ///
    /// # Arguments
    ///
    /// * `unit` - Spaces or a tab.
    pub fn set_indent_unit(&mut self, unit: IndentUnit) {
        self.indent_unit = unit;
    }

    /// Returns the undo history.
    ///
    /// # Returns
    ///
    /// The history: how many steps there are to undo and redo, and the settings.
    pub fn history(&self) -> &History {
        &self.history
    }

    /// Returns the undo history, to change its pause or limit, or to seal it.
    ///
    /// # Returns
    ///
    /// The history.
    pub fn history_mut(&mut self) -> &mut History {
        &mut self.history
    }

    /// Undoes the latest step: a word of typing, one deletion, one paste, or one group, and
    /// puts the selection back as it was before it.
    ///
    /// # Returns
    ///
    /// The edits made, each with its transaction, the latest edit first; empty when there is
    /// nothing to undo.
    pub fn undo(&mut self) -> Vec<AppliedEdit> {
        let Some((work, selection)) = self.history.pop_undo() else {
            return Vec::new();
        };

        self.replay(work, selection)
    }

    /// Redoes the step last undone and puts the selection back as it was after it.
    ///
    /// # Returns
    ///
    /// The edits made, earliest first; empty when there is nothing to redo.
    pub fn redo(&mut self) -> Vec<AppliedEdit> {
        let Some((work, selection)) = self.history.pop_redo() else {
            return Vec::new();
        };

        self.replay(work, selection)
    }

    /// Applies the transactions of an undo or redo and restores the selection.
    ///
    /// # Arguments
    ///
    /// * `work` - The transactions, in the order to apply them.
    /// * `selection` - The selection to restore, clamped into the document.
    ///
    /// # Returns
    ///
    /// The edits made.
    fn replay(&mut self, work: Vec<Transaction>, selection: Selection) -> Vec<AppliedEdit> {
        let edits: Vec<AppliedEdit> = work
            .into_iter()
            .filter_map(|transaction| self.apply_unrecorded(transaction).ok())
            .collect();

        self.selection = selection.clamp(&self.document);
        edits
    }

    /// Starts a group: every edit until [`EditorState::end_group`] undoes as one step. Use it
    /// for the edits Chassis generates along with the designer change that caused them.
    pub fn begin_group(&mut self) {
        self.history.begin_group();
    }

    /// Ends the group started by [`EditorState::begin_group`].
    pub fn end_group(&mut self) {
        self.history.end_group();
    }

    /// Runs `edits` as one undo step.
    ///
    /// # Arguments
    ///
    /// * `edits` - Makes the edits, with the editor it is given.
    ///
    /// # Returns
    ///
    /// What `edits` returns.
    pub fn grouped<R>(&mut self, edits: impl FnOnce(&mut Self) -> R) -> R {
        self.begin_group();
        let result = edits(self);
        self.end_group();
        result
    }

    /// Returns the preferred column the selection keeps after `movement`.
    ///
    /// # Arguments
    ///
    /// * `movement` - The movement just made.
    ///
    /// # Returns
    ///
    /// The column kept for vertical movements, or `None` for the others.
    fn next_preferred_column(&self, movement: Movement) -> Option<usize> {
        if movement.is_vertical() {
            self.selection
                .preferred_column()
                .or(Some(self.document.grapheme_column(self.selection.caret())))
        } else {
            None
        }
    }

    /// Returns where `movement` takes the caret.
    ///
    /// # Arguments
    ///
    /// * `movement` - The movement.
    /// * `extend` - Whether the selection is being extended (Shift held); when not, a
    ///   selection collapses to its start or end on `CharLeft` and `CharRight`.
    ///
    /// # Returns
    ///
    /// The new caret's byte offset.
    fn target(&self, movement: Movement, extend: bool) -> usize {
        let document = &self.document;
        let caret = self.selection.caret();
        let collapse = !extend && !self.selection.is_empty();
        match movement {
            Movement::CharLeft if collapse => self.selection.start(),
            Movement::CharRight if collapse => self.selection.end(),
            Movement::CharLeft => document.prev_grapheme(caret),
            Movement::CharRight => document.next_grapheme(caret),
            Movement::WordLeft => word_left(document, caret),
            Movement::WordRight => word_right(document, caret),
            Movement::LineUp => self.vertical(-1),
            Movement::LineDown => self.vertical(1),
            Movement::PageUp => self.vertical(-(self.page_lines as isize)),
            Movement::PageDown => self.vertical(self.page_lines as isize),
            Movement::LineStart => document.line_start(document.line_of(caret)),
            Movement::LineEnd => document.line_end(document.line_of(caret)),
            Movement::Home => {
                let line = document.line_of(caret);
                let start = document.line_start(line);
                let indent = document
                    .line(line)
                    .bytes()
                    .take_while(|&b| b == b' ' || b == b'\t')
                    .count();
                if caret == start + indent {
                    start
                } else {
                    start + indent
                }
            }
            Movement::DocumentStart => 0,
            Movement::DocumentEnd => document.len(),
        }
    }

    /// Returns the caret moved `lines` lines up (negative) or down (positive), at the
    /// preferred column.
    ///
    /// # Arguments
    ///
    /// * `lines` - How many lines to move; negative moves up.
    ///
    /// # Returns
    ///
    /// The new caret's byte offset: the start of the document when already on the first line
    /// and moving up, the end when already on the last line and moving down.
    fn vertical(&self, lines: isize) -> usize {
        let document = &self.document;
        let caret = self.selection.caret();
        let line = document.line_of(caret);
        let last = document.line_count() - 1;
        if lines < 0 && line == 0 {
            return 0;
        }
        if lines > 0 && line == last {
            return document.len();
        }
        let target = line.saturating_add_signed(lines).min(last);
        let column = self
            .selection
            .preferred_column()
            .unwrap_or_else(|| document.grapheme_column(caret));
        document.offset_at_grapheme_column(target, column)
    }
}

/// The kind of a grapheme, for finding word boundaries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    /// Spaces and tabs.
    Space,
    /// Letters, digits, and `_`.
    Word,
    /// Everything else.
    Punctuation,
}

/// Returns the kind of `grapheme`, from its first character.
///
/// # Arguments
///
/// * `grapheme` - One grapheme.
///
/// # Returns
///
/// Its class.
fn class(grapheme: &str) -> CharClass {
    match grapheme.chars().next() {
        Some(c) if c.is_whitespace() => CharClass::Space,
        Some(c) if c.is_alphanumeric() || c == '_' => CharClass::Word,
        _ => CharClass::Punctuation,
    }
}

/// Returns the offset after the next word (or run of punctuation) after `offset`, skipping
/// spaces before it.
///
/// # Arguments
///
/// * `document` - The document.
/// * `offset` - The byte offset to start from.
///
/// # Returns
///
/// The new offset; from the end of a line it is the start of the next line.
fn word_right(document: &Document, offset: usize) -> usize {
    let line = document.line_of(offset);
    let start = document.line_start(line);
    if offset >= document.line_end(line) {
        return document.next_grapheme(offset);
    }
    let text = document.line(line);
    let mut graphemes = text[offset - start..].graphemes(true).peekable();
    let mut moved = offset - start;
    while let Some(grapheme) = graphemes.next_if(|g| class(g) == CharClass::Space) {
        moved += grapheme.len();
    }
    if let Some(kind) = graphemes.peek().map(|g| class(g)) {
        while let Some(grapheme) = graphemes.next_if(|g| class(g) == kind) {
            moved += grapheme.len();
        }
    }
    start + moved
}

/// Returns the offset of the start of the word (or run of punctuation) before `offset`,
/// skipping spaces after it.
///
/// # Arguments
///
/// * `document` - The document.
/// * `offset` - The byte offset to start from.
///
/// # Returns
///
/// The new offset; from the start of a line it is the end of the line before.
fn word_left(document: &Document, offset: usize) -> usize {
    let line = document.line_of(offset);
    let start = document.line_start(line);
    if offset <= start {
        return document.prev_grapheme(offset);
    }
    let text = document.line(line);
    let column = (offset - start).min(text.len());
    let mut graphemes = text[..column].graphemes(true).rev().peekable();
    let mut moved = column;
    while let Some(grapheme) = graphemes.next_if(|g| class(g) == CharClass::Space) {
        moved -= grapheme.len();
    }
    if let Some(kind) = graphemes.peek().map(|g| class(g)) {
        while let Some(grapheme) = graphemes.next_if(|g| class(g) == kind) {
            moved -= grapheme.len();
        }
    }
    start + moved
}
