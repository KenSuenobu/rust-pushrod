//! Edits as transactions: sets of range replacements applied together.
//!
//! A [`Transaction`] is the single way the text changes: typing, paste, undo, and the code
//! Chassis generates all build one and hand it to [`Document::apply`](crate::Document::apply),
//! which returns the transaction that undoes it.

use std::ops::Range;

use crate::buffer::shift;

/// One replacement: the text in `range` becomes `text`.
///
/// An empty `range` inserts `text`; an empty `text` deletes `range`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Change {
    /// The byte range replaced, in the text before the transaction.
    pub range: Range<usize>,
    /// The text put in its place.
    pub text: String,
}

/// A set of [`Change`]s applied to a document together.
///
/// Every range is an offset into the text **before** the transaction, so the changes never
/// have to account for each other. The changes are kept in order of their start; two changes
/// may not replace the same text (inserts at the same offset are kept in the order added).
///
/// ```
/// use chassis_code_editor::{Document, Transaction};
///
/// let mut document = Document::from_text("let x = 1;");
/// let edit = Transaction::new().replace(4..5, "total").insert(10, " // sum");
/// let undo = document.apply(&edit).unwrap();
/// assert_eq!(document.text(), "let total = 1; // sum");
///
/// document.apply(&undo).unwrap();
/// assert_eq!(document.text(), "let x = 1;");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Transaction {
    /// The changes, ordered by the start of their range.
    changes: Vec<Change>,
}

impl Transaction {
    /// Creates a transaction with no changes.
    ///
    /// # Returns
    ///
    /// An empty transaction.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a change that replaces the text in `range` with `text`.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range to replace, in the text before the transaction.
    /// * `text` - The new text.
    ///
    /// # Returns
    ///
    /// The transaction with the change added.
    pub fn replace(mut self, range: Range<usize>, text: impl Into<String>) -> Self {
        let text = text.into();
        // After every change starting at or before this one, so inserts at one offset keep
        // the order they were added in.
        let index = self
            .changes
            .partition_point(|change| change.range.start <= range.start);
        self.changes.insert(index, Change { range, text });
        self
    }

    /// Adds a change that inserts `text` at `offset`.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset, in the text before the transaction.
    /// * `text` - The text to insert.
    ///
    /// # Returns
    ///
    /// The transaction with the change added.
    pub fn insert(self, offset: usize, text: impl Into<String>) -> Self {
        self.replace(offset..offset, text)
    }

    /// Adds a change that deletes the text in `range`.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range to delete, in the text before the transaction.
    ///
    /// # Returns
    ///
    /// The transaction with the change added.
    pub fn delete(self, range: Range<usize>) -> Self {
        self.replace(range, String::new())
    }

    /// Returns the changes, ordered by the start of their range.
    ///
    /// # Returns
    ///
    /// The changes.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    /// Says whether the transaction has no changes.
    ///
    /// # Returns
    ///
    /// `true` when applying it would change nothing.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Returns where `offset` ends up once the transaction is applied.
    ///
    /// Text before a change keeps its offset and text after it moves by the change's growth.
    /// An offset strictly inside a replaced range moves to the end of the new text, and so
    /// does an offset exactly at an insertion, so a caret stays after what was typed.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset in the text before the transaction.
    ///
    /// # Returns
    ///
    /// The byte offset in the text after it.
    pub fn map_offset(&self, offset: usize) -> usize {
        let mut delta: isize = 0;
        for change in &self.changes {
            let Range { start, end } = change.range;
            if offset < start || (offset == start && start != end) {
                break;
            }
            if offset >= end {
                delta += change.text.len() as isize - change.range.len() as isize;
                continue;
            }
            return shift(start, delta) + change.text.len();
        }
        shift(offset, delta)
    }
}
