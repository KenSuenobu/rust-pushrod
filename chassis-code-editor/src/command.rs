//! Editing commands: insert, delete, move, and select, applied to a document and its selection.
//!
//! [`EditorState`] holds a [`Document`] and its [`Selection`] and runs [`Command`]s on them.
//! Every command that changes the text does so through one [`Transaction`], and reports it as
//! an [`AppliedEdit`] (with the transaction that undoes it), so undo, the view, and engine
//! events all learn about every edit in the same way.

use unicode_segmentation::UnicodeSegmentation;

use crate::buffer::{Document, EditError};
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
    /// The edit made, or `None` when the command only moved the selection or had nothing to
    /// do (such as Backspace at the start of the document).
    pub fn execute(&mut self, command: Command) -> Option<AppliedEdit> {
        match command {
            Command::Insert(text) => {
                let range = self.selection.range();
                if range.is_empty() && text.is_empty() {
                    return None;
                }
                self.edit(Transaction::new().replace(range, text))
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
                let caret = self.target(movement, false);
                self.selection = Selection::caret_at(caret)
                    .with_preferred_column(self.next_preferred_column(movement));
                None
            }
            Command::Select(movement) => {
                let caret = self.target(movement, true);
                self.selection = Selection::new(self.selection.anchor(), caret)
                    .with_preferred_column(self.next_preferred_column(movement));
                None
            }
            Command::SelectAll => {
                self.selection = Selection::new(0, self.document.len());
                None
            }
        }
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
        let selection_before = self.selection;
        let inverse = self.document.apply(&transaction)?;
        self.selection = selection_before.map(&transaction);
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
        let mut edit = self.apply(transaction).ok()?;
        self.selection = Selection::caret_at(self.selection.caret().max(self.selection.anchor()));
        edit.selection_after = self.selection;
        Some(edit)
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
