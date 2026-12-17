//! The text of a document: a rope with a line index.
//!
//! A [`Document`] keeps its text in a [`ropey`] rope, so an edit or a line lookup costs about
//! the logarithm of the document's size, not its length: a 100,000-line file opens and edits
//! without delay. Every position is a **byte offset** into the UTF-8 text, or a [`Position`]
//! (a line and a byte column in it). Only `\n` ends a line; a `\r` before it belongs to the line
//! ending, so files with Windows line endings read the same.
//!
//! The text changes only through [`Document::apply`], which applies a [`Transaction`] and
//! returns the transaction that undoes it.

use std::fmt;
use std::ops::Range;

use ropey::Rope;
use unicode_segmentation::UnicodeSegmentation;

use crate::api::GuardId;
use crate::transaction::Transaction;

/// A place in a document as a line and a column.
///
/// Both count from zero. The column is a **byte** offset from the start of the line, so it
/// always lands on the same character as the byte offset it was made from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    /// The line, from zero.
    pub line: usize,
    /// The byte offset from the start of the line.
    pub column: usize,
}

impl Position {
    /// Creates a position.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero.
    /// * `column` - The byte offset from the start of the line.
    ///
    /// # Returns
    ///
    /// The position.
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// Why a [`Transaction`] could not be applied to a [`Document`].
///
/// A transaction that fails changes nothing: every change is checked before the first one is
/// applied.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditError {
    /// A range ends past the end of the document.
    OutOfBounds {
        /// The offending offset.
        offset: usize,
        /// The length of the document in bytes.
        len: usize,
    },
    /// A range starts or ends inside a multi-byte character.
    NotCharBoundary {
        /// The offending offset.
        offset: usize,
    },
    /// A range starts after it ends.
    Reversed {
        /// The offending range.
        range: Range<usize>,
    },
    /// Two changes replace some of the same text.
    Overlap {
        /// The earlier change's range.
        first: Range<usize>,
        /// The later change's range, which starts before `first` ends.
        second: Range<usize>,
    },
    /// An edit would change text inside a guarded (read-only) range; see
    /// [`EditorState::add_guarded_range`](crate::EditorState::add_guarded_range).
    Guarded {
        /// The guard that refused the edit.
        guard: GuardId,
        /// The guarded byte range, in the document as it is.
        range: Range<usize>,
    },
    /// An [`Anchor`](crate::Anchor) names a function the document does not have.
    NoSuchFunction {
        /// The function's name.
        name: String,
    },
}

impl fmt::Display for EditError {
    /// Describes the error in one sentence.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter to write to.
    ///
    /// # Returns
    ///
    /// The result of writing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { offset, len } => {
                write!(
                    f,
                    "offset {offset} is past the end of the document ({len} bytes)"
                )
            }
            Self::NotCharBoundary { offset } => {
                write!(f, "offset {offset} is inside a multi-byte character")
            }
            Self::Reversed { range } => {
                write!(
                    f,
                    "range {}..{} starts after it ends",
                    range.start, range.end
                )
            }
            Self::Overlap { first, second } => write!(
                f,
                "changes {}..{} and {}..{} overlap",
                first.start, first.end, second.start, second.end
            ),
            Self::Guarded { guard, range } => write!(
                f,
                "range {}..{} is read-only (guard {})",
                range.start, range.end, guard.0
            ),
            Self::NoSuchFunction { name } => write!(f, "there is no function named {name}"),
        }
    }
}

impl std::error::Error for EditError {}

/// The text being edited, held in a rope with a line index.
///
/// See the [module documentation](self) for how positions are counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Document {
    /// The text. Built without `ropey`'s Unicode line breaks, so only `\n` starts a new line.
    rope: Rope,
}

impl Document {
    /// Creates an empty document.
    ///
    /// # Returns
    ///
    /// A document with no text and one (empty) line.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a document holding `text`.
    ///
    /// # Arguments
    ///
    /// * `text` - The text, in any size.
    ///
    /// # Returns
    ///
    /// The document.
    pub fn from_text(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
        }
    }

    /// Returns the whole text as a string.
    ///
    /// # Returns
    ///
    /// A copy of the text. For large documents prefer [`Document::line`] or
    /// [`Document::slice`].
    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// Returns the length of the text in bytes.
    ///
    /// # Returns
    ///
    /// The length, which is also the offset of the end of the document.
    pub fn len(&self) -> usize {
        self.rope.len_bytes()
    }

    /// Says whether the document has no text.
    ///
    /// # Returns
    ///
    /// `true` when the document is empty.
    pub fn is_empty(&self) -> bool {
        self.rope.len_bytes() == 0
    }

    /// Returns the number of lines.
    ///
    /// # Returns
    ///
    /// One more than the number of `\n` characters: an empty document has one line, and text
    /// ending in `\n` has an empty last line.
    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    /// Returns the line that holds `offset`.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset; past the end it counts as the end.
    ///
    /// # Returns
    ///
    /// The line, from zero. The line ending belongs to the line it ends.
    pub fn line_of(&self, offset: usize) -> usize {
        self.rope.byte_to_line(offset.min(self.len()))
    }

    /// Returns the offset where `line` starts.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero; past the last line it counts as the last line.
    ///
    /// # Returns
    ///
    /// The byte offset of the line's first character.
    pub fn line_start(&self, line: usize) -> usize {
        self.rope.line_to_byte(self.clamp_line(line))
    }

    /// Returns the offset where the text of `line` ends, before its line ending.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero; past the last line it counts as the last line.
    ///
    /// # Returns
    ///
    /// The byte offset just after the line's last character (before `\n` or `\r\n`).
    pub fn line_end(&self, line: usize) -> usize {
        let line = self.clamp_line(line);
        let start = self.rope.line_to_byte(line);
        let mut end = if line + 1 < self.line_count() {
            self.rope.line_to_byte(line + 1)
        } else {
            self.len()
        };
        if end > start && self.rope.byte(end - 1) == b'\n' {
            end -= 1;
            if end > start && self.rope.byte(end - 1) == b'\r' {
                end -= 1;
            }
        }
        end
    }

    /// Returns the text of `line`, without its line ending.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero; past the last line it counts as the last line.
    ///
    /// # Returns
    ///
    /// A copy of the line's text.
    pub fn line(&self, line: usize) -> String {
        let start = self.line_start(line);
        let end = self.line_end(line);
        self.rope.byte_slice(start..end).to_string()
    }

    /// Returns the bytes from `offset` to the end of the rope chunk that holds it, without
    /// copying: a parser reads the whole text this way, a chunk at a time.
    ///
    /// # Arguments
    ///
    /// * `offset` - Any byte offset; it need not be on a character boundary.
    ///
    /// # Returns
    ///
    /// The bytes from `offset` on, at least one unless `offset` is at or past the end, where
    /// they are empty.
    ///
    /// ```
    /// use chassis_code_editor::Document;
    ///
    /// let document = Document::from_text("fn main() {}");
    /// assert_eq!(document.chunk_at(3), b"main() {}");
    /// assert!(document.chunk_at(99).is_empty());
    /// ```
    pub fn chunk_at(&self, offset: usize) -> &[u8] {
        if offset >= self.len() {
            return &[];
        }
        let (chunk, start, _, _) = self.rope.chunk_at_byte(offset);
        &chunk.as_bytes()[offset - start..]
    }

    /// Returns the text in `range`.
    ///
    /// # Arguments
    ///
    /// * `range` - A byte range on character boundaries.
    ///
    /// # Returns
    ///
    /// A copy of the text, or why the range is not valid.
    pub fn slice(&self, range: Range<usize>) -> Result<String, EditError> {
        self.check_range(&range)?;
        Ok(self.rope.byte_slice(range).to_string())
    }

    /// Says whether `offset` is the start of a character (or the end of the document).
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset.
    ///
    /// # Returns
    ///
    /// `true` when an edit may start or end at `offset`.
    pub fn is_char_boundary(&self, offset: usize) -> bool {
        offset <= self.len() && self.snap(offset) == offset
    }

    /// Moves `offset` into the document and back to the start of the character it is in.
    ///
    /// # Arguments
    ///
    /// * `offset` - Any byte offset.
    ///
    /// # Returns
    ///
    /// The nearest character boundary at or before `offset`, and no later than the end.
    pub fn snap(&self, offset: usize) -> usize {
        let offset = offset.min(self.len());
        self.rope.char_to_byte(self.rope.byte_to_char(offset))
    }

    /// Returns the line and column of `offset`.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset; it is first [snapped](Document::snap) into the document.
    ///
    /// # Returns
    ///
    /// The position.
    pub fn position(&self, offset: usize) -> Position {
        let offset = self.snap(offset);
        let line = self.line_of(offset);
        Position::new(line, offset - self.line_start(line))
    }

    /// Returns the byte offset of `position`.
    ///
    /// # Arguments
    ///
    /// * `position` - A line and column. A line past the end counts as the last line, a column
    ///   past the end of the line as its end, and a column inside a character as that
    ///   character's start.
    ///
    /// # Returns
    ///
    /// The byte offset, always on a character boundary.
    pub fn offset(&self, position: Position) -> usize {
        let start = self.line_start(position.line);
        let end = self.line_end(position.line);
        self.snap((start + position.column).min(end))
    }

    /// Returns the start of the grapheme (user-perceived character) before `offset`.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset on a character boundary.
    ///
    /// # Returns
    ///
    /// The offset one grapheme back. At the start of a line it is the end of the previous
    /// line's text, so a `\r\n` line ending is stepped over as one; at the start of the
    /// document it is zero.
    pub fn prev_grapheme(&self, offset: usize) -> usize {
        let offset = self.snap(offset);
        let line = self.line_of(offset);
        let start = self.line_start(line);
        if offset == start {
            return if line == 0 {
                0
            } else {
                self.line_end(line - 1)
            };
        }
        let end = self.line_end(line);
        if offset > end {
            return end;
        }
        let column = offset - start;
        let text = self.line(line);
        let previous = text[..column]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index);
        start + previous
    }

    /// Returns the end of the grapheme (user-perceived character) after `offset`.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset on a character boundary.
    ///
    /// # Returns
    ///
    /// The offset one grapheme on. At the end of a line's text it is the start of the next
    /// line, so a `\r\n` line ending is stepped over as one; at the end of the document it is
    /// the end.
    pub fn next_grapheme(&self, offset: usize) -> usize {
        let offset = self.snap(offset);
        let line = self.line_of(offset);
        let end = self.line_end(line);
        if offset >= end {
            return if line + 1 < self.line_count() {
                self.line_start(line + 1)
            } else {
                self.len()
            };
        }
        let start = self.line_start(line);
        let column = offset - start;
        let text = self.line(line);
        let next = text[column..]
            .graphemes(true)
            .next()
            .map_or(text.len(), |grapheme| column + grapheme.len());
        start + next
    }

    /// Returns how many graphemes come before `offset` on its line.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset.
    ///
    /// # Returns
    ///
    /// The column in graphemes, the unit kept as a selection's preferred column.
    pub fn grapheme_column(&self, offset: usize) -> usize {
        let position = self.position(offset);
        let text = self.line(position.line);
        let column = position.column.min(text.len());
        text[..column].graphemes(true).count()
    }

    /// Returns the offset `column` graphemes into `line`.
    ///
    /// # Arguments
    ///
    /// * `line` - The line, from zero; past the last line it counts as the last line.
    /// * `column` - The column in graphemes; past the end of the line it counts as the end.
    ///
    /// # Returns
    ///
    /// The byte offset.
    pub fn offset_at_grapheme_column(&self, line: usize, column: usize) -> usize {
        let text = self.line(line);
        let index = text
            .grapheme_indices(true)
            .nth(column)
            .map_or(text.len(), |(index, _)| index);
        self.line_start(line) + index
    }

    /// Applies every change of `transaction` at once.
    ///
    /// The ranges of the changes are offsets into the text **before** the transaction, so
    /// changes made together never have to account for each other. Every change is checked
    /// first; if one is not valid the document is left as it was.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The changes to make.
    ///
    /// # Returns
    ///
    /// The transaction that undoes this one (apply it to the changed document to get the
    /// original text back), or why `transaction` is not valid.
    pub fn apply(&mut self, transaction: &Transaction) -> Result<Transaction, EditError> {
        let changes = transaction.changes();
        let mut previous: Option<&Range<usize>> = None;
        for change in changes {
            self.check_range(&change.range)?;
            if let Some(first) = previous
                && change.range.start < first.end
            {
                return Err(EditError::Overlap {
                    first: first.clone(),
                    second: change.range.clone(),
                });
            }
            previous = Some(&change.range);
        }

        let mut inverse = Transaction::new();
        let mut delta: isize = 0;
        for change in changes {
            let removed = self.rope.byte_slice(change.range.clone()).to_string();
            let start = shift(change.range.start, delta);
            inverse = inverse.replace(start..start + change.text.len(), removed);
            delta += change.text.len() as isize - change.range.len() as isize;
        }

        // Back to front, so the offsets of the changes still to make stay valid.
        for change in changes.iter().rev() {
            let start = self.rope.byte_to_char(change.range.start);
            let end = self.rope.byte_to_char(change.range.end);
            self.rope.remove(start..end);
            self.rope.insert(start, &change.text);
        }
        Ok(inverse)
    }

    /// Checks that `range` is in order, inside the document, and on character boundaries.
    ///
    /// # Arguments
    ///
    /// * `range` - A byte range.
    ///
    /// # Returns
    ///
    /// Nothing, or what is wrong with the range.
    fn check_range(&self, range: &Range<usize>) -> Result<(), EditError> {
        if range.start > range.end {
            return Err(EditError::Reversed {
                range: range.clone(),
            });
        }
        if range.end > self.len() {
            return Err(EditError::OutOfBounds {
                offset: range.end,
                len: self.len(),
            });
        }
        for offset in [range.start, range.end] {
            if !self.is_char_boundary(offset) {
                return Err(EditError::NotCharBoundary { offset });
            }
        }
        Ok(())
    }

    /// Limits `line` to the last line.
    ///
    /// # Arguments
    ///
    /// * `line` - Any line number.
    ///
    /// # Returns
    ///
    /// `line`, or the last line when `line` is past it.
    fn clamp_line(&self, line: usize) -> usize {
        line.min(self.line_count() - 1)
    }
}

impl From<&str> for Document {
    /// Creates a document holding `text`.
    ///
    /// # Arguments
    ///
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The document.
    fn from(text: &str) -> Self {
        Self::from_text(text)
    }
}

impl fmt::Display for Document {
    /// Writes the whole text.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter to write to.
    ///
    /// # Returns
    ///
    /// The result of writing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in self.rope.chunks() {
            f.write_str(chunk)?;
        }
        Ok(())
    }
}

/// Adds a signed `delta` to `offset`.
///
/// # Arguments
///
/// * `offset` - A byte offset.
/// * `delta` - How far the text before `offset` grew (positive) or shrank (negative).
///
/// # Returns
///
/// The shifted offset.
pub(crate) fn shift(offset: usize, delta: isize) -> usize {
    offset.saturating_add_signed(delta)
}
