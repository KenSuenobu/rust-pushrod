//! The selection: an anchor, a caret, and the column kept for moving up and down.

use std::ops::Range;

use crate::buffer::{Document, Position};
use crate::transaction::Transaction;

/// The selected text, from the `anchor` (where the selection started) to the `caret` (where
/// it ends, and where typing goes).
///
/// Both ends are byte offsets on character boundaries; [`Selection::anchor_position`] and
/// [`Selection::caret_position`] give them as lines and columns. When the anchor and the caret
/// are the same, nothing is selected and the selection is just the caret.
///
/// Moving up or down keeps the **preferred column** (in graphemes), so the caret returns to
/// its column after passing through shorter lines. Any other movement or edit forgets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Selection {
    /// Where the selection started, as a byte offset.
    anchor: usize,
    /// Where the selection ends and typing goes, as a byte offset.
    caret: usize,
    /// The grapheme column vertical movement aims for, once the caret has moved up or down.
    preferred_column: Option<usize>,
}

impl Selection {
    /// Creates a selection from `anchor` to `caret`.
    ///
    /// # Arguments
    ///
    /// * `anchor` - Where the selection starts, as a byte offset.
    /// * `caret` - Where it ends, as a byte offset.
    ///
    /// # Returns
    ///
    /// The selection, with no preferred column.
    pub const fn new(anchor: usize, caret: usize) -> Self {
        Self {
            anchor,
            caret,
            preferred_column: None,
        }
    }

    /// Creates an empty selection: just a caret at `offset`.
    ///
    /// # Arguments
    ///
    /// * `offset` - The caret's byte offset.
    ///
    /// # Returns
    ///
    /// The selection.
    pub const fn caret_at(offset: usize) -> Self {
        Self::new(offset, offset)
    }

    /// Returns the anchor, where the selection started.
    ///
    /// # Returns
    ///
    /// A byte offset.
    pub const fn anchor(&self) -> usize {
        self.anchor
    }

    /// Returns the caret, where the selection ends and typing goes.
    ///
    /// # Returns
    ///
    /// A byte offset.
    pub const fn caret(&self) -> usize {
        self.caret
    }

    /// Returns the column vertical movement aims for.
    ///
    /// # Returns
    ///
    /// The column in graphemes, or `None` when the last movement was not up or down.
    pub const fn preferred_column(&self) -> Option<usize> {
        self.preferred_column
    }

    /// Returns this selection with its preferred column set.
    ///
    /// # Arguments
    ///
    /// * `column` - The column in graphemes, or `None` to forget it.
    ///
    /// # Returns
    ///
    /// The selection.
    pub const fn with_preferred_column(mut self, column: Option<usize>) -> Self {
        self.preferred_column = column;
        self
    }

    /// Says whether nothing is selected.
    ///
    /// # Returns
    ///
    /// `true` when the anchor and the caret are the same.
    pub const fn is_empty(&self) -> bool {
        self.anchor == self.caret
    }

    /// Returns the start of the selected text, whichever end it is.
    ///
    /// # Returns
    ///
    /// The smaller of the anchor and the caret.
    pub fn start(&self) -> usize {
        self.anchor.min(self.caret)
    }

    /// Returns the end of the selected text, whichever end it is.
    ///
    /// # Returns
    ///
    /// The larger of the anchor and the caret.
    pub fn end(&self) -> usize {
        self.anchor.max(self.caret)
    }

    /// Returns the selected byte range.
    ///
    /// # Returns
    ///
    /// `start()..end()`, empty when nothing is selected.
    pub fn range(&self) -> Range<usize> {
        self.start()..self.end()
    }

    /// Returns the anchor as a line and column.
    ///
    /// # Arguments
    ///
    /// * `document` - The document the selection is in.
    ///
    /// # Returns
    ///
    /// The anchor's position.
    pub fn anchor_position(&self, document: &Document) -> Position {
        document.position(self.anchor)
    }

    /// Returns the caret as a line and column.
    ///
    /// # Arguments
    ///
    /// * `document` - The document the selection is in.
    ///
    /// # Returns
    ///
    /// The caret's position.
    pub fn caret_position(&self, document: &Document) -> Position {
        document.position(self.caret)
    }

    /// Returns this selection moved into `document` and onto character boundaries.
    ///
    /// # Arguments
    ///
    /// * `document` - The document the selection is in.
    ///
    /// # Returns
    ///
    /// The selection with each end [snapped](Document::snap); the preferred column is kept.
    pub fn clamp(&self, document: &Document) -> Self {
        Self {
            anchor: document.snap(self.anchor),
            caret: document.snap(self.caret),
            preferred_column: self.preferred_column,
        }
    }

    /// Returns where this selection ends up once `transaction` is applied.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction being applied to the selection's document.
    ///
    /// # Returns
    ///
    /// The selection with each end [mapped](Transaction::map_offset), and no preferred column.
    pub fn map(&self, transaction: &Transaction) -> Self {
        Self::new(
            transaction.map_offset(self.anchor),
            transaction.map_offset(self.caret),
        )
    }
}
