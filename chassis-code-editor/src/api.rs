//! The code editor API for tools such as the Chassis designer: insert, find, and protect
//! generated code, and mark it for the user.
//!
//! A form designer and its code have to stay in step. When the user double-clicks a control,
//! the designer asks whether its handler exists ([`EditorState::find_function`]), inserts a stub
//! if not ([`EditorState::insert_function`]), protects the generated lines
//! ([`EditorState::add_guarded_range`]), and puts the caret in the body. The API is generic: it
//! knows nothing of Chassis, so any tool can use it.
//!
//! - **Edits** ([`EditorState::insert_text`], [`EditorState::replace_range`],
//!   [`EditorState::insert_function`]) are [`Transaction`]s recorded in the undo
//!   [history](crate::history), so each undoes as one step. Run several in
//!   [`EditorState::grouped`] to undo them, and the designer change that caused them, together.
//! - **Finding code** ([`EditorState::find_function`]) walks the tree-sitter parse tree, so a
//!   name in a comment or a string is never mistaken for the function.
//! - **Guarded ranges** are read-only regions, for generated signatures and comments. A command
//!   (typing, deleting, pasting, indenting) that would change text inside one is refused
//!   ([`EditorState::try_execute`] returns [`EditError::Guarded`]); the
//!   [`CodeEditor`](crate::CodeEditor) then emits `GuardedEditBlocked`. The API's own edits and
//!   [`EditorState::apply`] are not refused, so the tool that owns the generated code can still
//!   rename it. Guarded ranges move with the text as it is edited, and one whose text is deleted
//!   is removed.
//! - **Decorations** are highlighted ranges and gutter markers, for showing which handlers
//!   belong to the selected control. They move with the text too.
//!
//! ```mermaid
//! flowchart LR
//!   D[designer: double-click Save] --> F{find_function}
//!   F -- found --> R[reveal_range / set_caret]
//!   F -- missing --> I[insert_function] --> G[add_guarded_range] --> R
//!   U[user edit in a guard] -- refused --> B[GuardedEditBlocked]
//! ```
//!
//! ```
//! use chassis_code_editor::{Anchor, Command, EditError, EditorState};
//!
//! let mut editor = EditorState::from_text("fn main() {}\n");
//!
//! // Not there yet: insert a stub after `main` and guard its signature.
//! assert!(editor.find_function("on_save_clicked").is_none());
//! let stub = "fn on_save_clicked() {\n    \n}";
//! let range = editor
//!     .insert_function(Anchor::AfterFunction("main".into()), stub)
//!     .unwrap();
//! assert_eq!(editor.find_function("on_save_clicked"), Some(range.clone()));
//!
//! let signature = range.start..range.start + "fn on_save_clicked() {\n".len();
//! editor.add_guarded_range(signature.clone());
//!
//! // Typing inside the signature is refused; typing in the body is not.
//! editor.set_caret(signature.start + 3);
//! let refused = editor.try_execute(Command::Insert("x".into()));
//! assert!(matches!(refused, Err(EditError::Guarded { .. })));
//! editor.set_caret(signature.end + 4);
//! assert!(editor.try_execute(Command::Insert("save();".into())).is_ok());
//!
//! // The stub undoes as one step, after the typing.
//! editor.undo();
//! editor.undo();
//! assert_eq!(editor.document().text(), "fn main() {}\n");
//! ```

use std::ops::Range;

use crate::buffer::{Document, EditError, shift};
use crate::command::{AppliedEdit, EditorState};
use crate::highlight::{Highlighter, RUST};
use crate::selection::Selection;
use crate::transaction::{Change, Transaction};

/// Identifies a guarded range of an editor. IDs are never reused by the same editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GuardId(pub u64);

/// Identifies a decoration of an editor. IDs are never reused by the same editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DecorationId(pub u64);

/// How a [`Decoration`] is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DecorationKind {
    /// A light band behind the text of the range.
    Highlight,
    /// A marker in the gutter, beside the line the range starts on.
    GutterMarker,
    /// A straight red line under the text of the range, for an error such as a compiler's.
    /// An empty range is underlined one character wide.
    ErrorUnderline,
    /// A straight amber line under the text of the range, for a warning.
    /// An empty range is underlined one character wide.
    WarningUnderline,
    /// A red marker in the gutter, beside the line the range starts on, for an error.
    ErrorMarker,
    /// An amber marker in the gutter, beside the line the range starts on, for a warning.
    WarningMarker,
}

/// A highlighted range or a gutter marker, such as one marking a handler of the selected
/// control.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Decoration {
    /// The decoration's ID, to remove it with.
    pub id: DecorationId,
    /// The byte range it marks; it moves with the text.
    pub range: Range<usize>,
    /// How it is shown.
    pub kind: DecorationKind,
}

/// Where [`EditorState::insert_function`] puts a new function.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Anchor {
    /// At the start of the document.
    DocumentStart,
    /// At the end of the document.
    DocumentEnd,
    /// At the end of the line holding this byte offset.
    Offset(usize),
    /// After the function of this name (see [`EditorState::find_function`]).
    AfterFunction(String),
}

/// The guarded ranges and decorations of an editor, kept in step with its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Annotations {
    /// The guarded ranges, in the order added.
    guards: Vec<(GuardId, Range<usize>)>,
    /// The guards that also keep their lines to themselves (see
    /// [`EditorState::add_guarded_lines`]).
    whole_lines: Vec<GuardId>,
    /// The decorations, in the order added.
    decorations: Vec<Decoration>,
    /// The next ID to hand out, for guards and decorations alike.
    next_id: u64,
}

impl Annotations {
    /// Returns a new ID.
    ///
    /// # Returns
    ///
    /// An ID no earlier guard or decoration of these annotations had.
    fn next(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Returns the guard that refuses a transaction, if any.
    ///
    /// A change refused is one that replaces text overlapping a guard, or inserts strictly
    /// inside one. Inserting at either edge of a guard is allowed, unless the guard keeps its
    /// lines to itself and the change would put other text on them.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction about to be applied.
    /// * `document` - The text it would be applied to.
    ///
    /// # Returns
    ///
    /// [`EditError::Guarded`] for the first guard a change touches, or `None`.
    pub(crate) fn blocking(
        &self,
        transaction: &Transaction,
        document: &Document,
    ) -> Option<EditError> {
        transaction.changes().iter().find_map(|change| {
            let Range { start, end } = change.range;

            self.guards
                .iter()
                .find(|(id, guard)| {
                    let inside = if start == end {
                        guard.start < start && start < guard.end
                    } else {
                        start < guard.end && end > guard.start
                    };

                    inside || (self.whole_lines.contains(id) && joins_line(document, guard, change))
                })
                .map(|(id, range)| EditError::Guarded {
                    guard: *id,
                    range: range.clone(),
                })
        })
    }

    /// Moves every guard and decoration with an edit, and drops guards and decorations whose
    /// text it deleted.
    ///
    /// # Arguments
    ///
    /// * `transaction` - The transaction just applied.
    pub(crate) fn map(&mut self, transaction: &Transaction) {
        if transaction.is_empty() {
            return;
        }

        self.guards.retain_mut(|(_, range)| {
            *range = map_range(range, transaction);
            range.start < range.end
        });

        let guards = &self.guards;

        self.whole_lines
            .retain(|id| guards.iter().any(|(guard, _)| guard == id));
        self.decorations.retain_mut(|decoration| {
            let was_empty = decoration.range.is_empty();

            decoration.range = map_range(&decoration.range, transaction);
            was_empty || !decoration.range.is_empty()
        });
    }
}

/// Says whether a change next to a guard would put other text on the guard's first or last line.
/// An edge of the guard that is not at the edge of its line (the `{` of `fn f() {}`) shares its
/// line already, so text may be added there.
///
/// # Arguments
///
/// * `document` - The text before the change.
/// * `guard` - The guarded range.
/// * `change` - The change.
///
/// # Returns
///
/// `true` if the guard started (or ended) its line and would no longer.
fn joins_line(document: &Document, guard: &Range<usize>, change: &Change) -> bool {
    let before = |offset: usize| {
        offset
            .checked_sub(1)
            .and_then(|at| document.chunk_at(at).first().copied())
    };
    let after = |offset: usize| document.chunk_at(offset).first().copied();
    let starts_line = |previous: Option<u8>| matches!(previous, None | Some(b'\n'));
    let ends_line = |next: Option<u8>| matches!(next, None | Some(b'\n' | b'\r'));

    let at_start = change.range.end == guard.start
        && starts_line(before(guard.start))
        && !starts_line(
            change
                .text
                .bytes()
                .last()
                .or_else(|| before(change.range.start)),
        );
    // A guard that ends with its newline ends its line whatever follows.
    let at_end = change.range.start == guard.end
        && before(guard.end) != Some(b'\n')
        && ends_line(after(guard.end))
        && !ends_line(
            change
                .text
                .bytes()
                .next()
                .or_else(|| after(change.range.end)),
        );

    at_start || at_end
}

/// Returns where a range ends up once a transaction is applied.
///
/// Text inserted at either edge stays outside the range: the start moves past an insertion
/// there, and the end stays before one. A change that straddles an edge leaves its new text
/// outside the range too.
///
/// # Arguments
///
/// * `range` - A byte range in the text before the transaction.
/// * `transaction` - The transaction.
///
/// # Returns
///
/// The range in the text after it; empty when the transaction deleted all of it.
///
/// ```
/// use chassis_code_editor::Transaction;
/// use chassis_code_editor::api::map_range;
///
/// let edit = Transaction::new().insert(2, "ab").insert(6, "cd");
///
/// // Inserts at the edges stay outside.
/// assert_eq!(map_range(&(2..6), &edit), 4..8);
/// ```
pub fn map_range(range: &Range<usize>, transaction: &Transaction) -> Range<usize> {
    let start = transaction.map_offset(range.start);

    if range.is_empty() {
        return start..start;
    }

    let mut delta: isize = 0;
    let mut end = None;

    for change in transaction.changes() {
        if change.range.start >= range.end {
            break;
        }

        if change.range.end <= range.end {
            delta += change.text.len() as isize - change.range.len() as isize;
            continue;
        }

        // The change straddles the end: the range ends where the change's new text starts.
        end = Some(shift(change.range.start, delta));
        break;
    }

    let end = end.unwrap_or_else(|| shift(range.end, delta));

    start..end.max(start)
}

/// Clamps a range into a document and onto character boundaries, in order.
///
/// # Arguments
///
/// * `document` - The document.
/// * `range` - Any range.
///
/// # Returns
///
/// The range, with each end at most the document's length and snapped back to a character
/// boundary, and the start at most the end.
fn clamp_range(document: &Document, range: Range<usize>) -> Range<usize> {
    let len = document.len();
    let end = document.snap(range.end.min(len));
    let start = document.snap(range.start.min(end));

    start..end
}

/// Counts the newlines (at most two) just before or just after an offset.
///
/// # Arguments
///
/// * `document` - The document.
/// * `offset` - The byte offset.
/// * `after` - `true` to count after it, `false` before it.
///
/// # Returns
///
/// `0`, `1`, or `2`.
fn newlines_around(document: &Document, offset: usize, after: bool) -> usize {
    let is_newline = |at: usize| document.chunk_at(at).first() == Some(&b'\n');

    if after {
        (0..2).take_while(|&i| is_newline(offset + i)).count()
    } else {
        (1..=2)
            .take_while(|&i| offset >= i && is_newline(offset - i))
            .count()
    }
}

/// Finds a function by name in a document, parsed as Rust (the language Chassis generates).
///
/// # Arguments
///
/// * `document` - The document.
/// * `name` - The function's name.
///
/// # Returns
///
/// The function's byte range, or `None` when there is none.
fn find_rust_function(document: &Document, name: &str) -> Option<Range<usize>> {
    let mut highlighter = Highlighter::new(document);

    highlighter.set_language(Some(RUST)).ok()?;
    highlighter.find_function(name)
}

impl EditorState {
    /// Inserts text at an offset, as one undo step. The selection moves with the text. Guarded
    /// ranges do not refuse it.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset to insert at.
    /// * `text` - The text.
    ///
    /// # Returns
    ///
    /// The edit made.
    ///
    /// # Errors
    ///
    /// The [`EditError`] of [`Document::apply`] for an offset past the end or inside a
    /// character; the text is then unchanged.
    pub fn insert_text(&mut self, offset: usize, text: &str) -> Result<AppliedEdit, EditError> {
        self.apply(Transaction::new().insert(offset, text))
    }

    /// Replaces the text in a range, as one undo step, such as renaming a handler when its
    /// control's ID changes. The selection moves with the text. Guarded ranges do not refuse it.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range to replace.
    /// * `text` - The new text.
    ///
    /// # Returns
    ///
    /// The edit made.
    ///
    /// # Errors
    ///
    /// The [`EditError`] of [`Document::apply`] for a range that is not valid; the text is
    /// then unchanged.
    pub fn replace_range(
        &mut self,
        range: Range<usize>,
        text: &str,
    ) -> Result<AppliedEdit, EditError> {
        self.apply(Transaction::new().replace(range, text))
    }

    /// Returns the byte offset an anchor stands for.
    ///
    /// # Arguments
    ///
    /// * `anchor` - The anchor.
    ///
    /// # Returns
    ///
    /// The offset: the start or end of the document, the end of the line holding an offset, or
    /// the end of the last line of a function.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFunction`] when the anchor names a function the document does not
    /// have.
    pub fn anchor_offset(&self, anchor: &Anchor) -> Result<usize, EditError> {
        let document = self.document();

        match anchor {
            Anchor::DocumentStart => Ok(0),
            Anchor::DocumentEnd => Ok(document.len()),
            Anchor::Offset(offset) => Ok(document.line_end(document.line_of(*offset))),
            Anchor::AfterFunction(name) => self
                .find_function(name)
                .map(|range| document.line_end(document.line_of(range.end)))
                .ok_or_else(|| EditError::NoSuchFunction { name: name.clone() }),
        }
    }

    /// Inserts a function at an anchor, as one undo step, on lines of its own with a blank line
    /// between it and the code around it.
    ///
    /// # Arguments
    ///
    /// * `after` - Where to put it.
    /// * `text` - The function's text; newlines at its end are dropped (the blank line after it
    ///   is added as needed).
    ///
    /// # Returns
    ///
    /// The byte range of the function's text, in the document after the edit: what
    /// [`EditorState::find_function`] returns for it, and where to guard its signature.
    ///
    /// # Errors
    ///
    /// [`EditError::NoSuchFunction`] when the anchor names a function the document does not
    /// have; the text is then unchanged.
    pub fn insert_function(
        &mut self,
        after: Anchor,
        text: &str,
    ) -> Result<Range<usize>, EditError> {
        let offset = self.anchor_offset(&after)?;

        self.insert_function_at(offset, text)
            .map(|(range, _)| range)
    }

    /// Inserts a function at an offset, as [`EditorState::insert_function`] does.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset, at the start or end of a line.
    /// * `text` - The function's text.
    ///
    /// # Returns
    ///
    /// The function's byte range after the edit, and the edit made.
    ///
    /// # Errors
    ///
    /// The [`EditError`] of [`Document::apply`] for an offset that is not valid.
    pub(crate) fn insert_function_at(
        &mut self,
        offset: usize,
        text: &str,
    ) -> Result<(Range<usize>, AppliedEdit), EditError> {
        let document = self.document();
        let body = text.trim_end_matches('\n');
        let before = if offset == 0 {
            0
        } else {
            2 - newlines_around(document, offset, false)
        };
        let following = newlines_around(document, offset, true);
        // At the end of the text (or before its last newline) one newline ends the function;
        // elsewhere a blank line separates it from the code after it.
        let after = if offset + following >= document.len() {
            1 - following.min(1)
        } else {
            2 - following
        };
        let inserted = format!("{}{body}{}", "\n".repeat(before), "\n".repeat(after));
        let edit = self.insert_text(offset, &inserted)?;
        let start = offset + before;

        Ok((start..start + body.len(), edit))
    }

    /// Finds a function by name, using the tree-sitter parse tree of the text as Rust, so a
    /// name in a comment or a string does not count.
    ///
    /// # Arguments
    ///
    /// * `name` - The function's name, such as `on_save_clicked`.
    ///
    /// # Returns
    ///
    /// The function's byte range (from `fn`, or its first modifier, to the closing brace), or
    /// `None` when there is no such function.
    pub fn find_function(&self, name: &str) -> Option<Range<usize>> {
        find_rust_function(self.document(), name)
    }

    /// Selects a range, as a find or a designer jump does.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; the caret goes to its end. It is clamped into the document.
    pub fn select_range(&mut self, range: Range<usize>) {
        self.set_selection(Selection::new(range.start, range.end));
    }

    /// Puts the caret at an offset, selecting nothing.
    ///
    /// # Arguments
    ///
    /// * `offset` - The byte offset; it is clamped into the document.
    pub fn set_caret(&mut self, offset: usize) {
        self.set_selection(Selection::caret_at(offset));
    }

    /// Makes a range read-only: commands that would change text inside it are refused (see
    /// [`EditorState::try_execute`]). It moves with the text as it is edited, and is removed
    /// when its text is deleted.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document. Include a line's newline
    ///   to keep the line from being joined with the next.
    ///
    /// # Returns
    ///
    /// The guard's ID, to remove it with.
    pub fn add_guarded_range(&mut self, range: Range<usize>) -> GuardId {
        let range = clamp_range(self.document(), range);
        let annotations = self.annotations_mut();
        let id = GuardId(annotations.next());

        annotations.guards.push((id, range));
        id
    }

    /// Makes whole lines read-only: like [`EditorState::add_guarded_range`], and commands that
    /// would put other text on the range's first or last line are refused too, such as typing
    /// just before a guarded signature or joining the line above to it. A new line can still be
    /// added above or below. Where the range starts or ends in the middle of a line (`fn f() {`
    /// in `fn f() {}`), that edge stays open.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document. Include the last line's
    ///   newline.
    ///
    /// # Returns
    ///
    /// The guard's ID, to remove it with.
    ///
    /// ```
    /// use chassis_code_editor::{Command, EditorState};
    ///
    /// let mut editor = EditorState::from_text("fn f() {\n    \n}\n");
    ///
    /// editor.add_guarded_lines(0..9);
    /// editor.set_caret(0);
    /// assert!(editor.try_execute(Command::Insert("x".into())).is_err());
    /// assert!(editor.try_execute(Command::Insert("\n".into())).is_ok());
    /// ```
    pub fn add_guarded_lines(&mut self, range: Range<usize>) -> GuardId {
        let id = self.add_guarded_range(range);

        self.annotations_mut().whole_lines.push(id);
        id
    }

    /// Removes a guarded range.
    ///
    /// # Arguments
    ///
    /// * `id` - The guard.
    ///
    /// # Returns
    ///
    /// `true` if it was there.
    pub fn remove_guarded_range(&mut self, id: GuardId) -> bool {
        let annotations = self.annotations_mut();

        annotations.whole_lines.retain(|guard| *guard != id);

        let guards = &mut annotations.guards;
        let before = guards.len();

        guards.retain(|(guard, _)| *guard != id);
        guards.len() != before
    }

    /// Returns the guarded ranges.
    ///
    /// # Returns
    ///
    /// Each guard and its byte range in the current text, in the order added.
    pub fn guarded_ranges(&self) -> &[(GuardId, Range<usize>)] {
        &self.annotations().guards
    }

    /// Returns the guard over an offset.
    ///
    /// # Arguments
    ///
    /// * `offset` - A byte offset.
    ///
    /// # Returns
    ///
    /// The first guard whose range holds the offset (its end excluded), or `None`.
    pub fn guard_at(&self, offset: usize) -> Option<GuardId> {
        self.guarded_ranges()
            .iter()
            .find(|(_, range)| range.contains(&offset))
            .map(|(id, _)| *id)
    }

    /// Adds a decoration: a highlighted range or a gutter marker.
    ///
    /// # Arguments
    ///
    /// * `range` - The byte range; it is clamped into the document.
    /// * `kind` - How it is shown.
    ///
    /// # Returns
    ///
    /// The decoration's ID, to remove it with.
    pub fn add_decoration(&mut self, range: Range<usize>, kind: DecorationKind) -> DecorationId {
        let range = clamp_range(self.document(), range);
        let annotations = self.annotations_mut();
        let id = DecorationId(annotations.next());

        annotations.decorations.push(Decoration { id, range, kind });
        id
    }

    /// Removes a decoration.
    ///
    /// # Arguments
    ///
    /// * `id` - The decoration.
    ///
    /// # Returns
    ///
    /// `true` if it was there.
    pub fn remove_decoration(&mut self, id: DecorationId) -> bool {
        let decorations = &mut self.annotations_mut().decorations;
        let before = decorations.len();

        decorations.retain(|decoration| decoration.id != id);
        decorations.len() != before
    }

    /// Removes every decoration, as when the designer selects another control.
    pub fn clear_decorations(&mut self) {
        self.annotations_mut().decorations.clear();
    }

    /// Returns the decorations.
    ///
    /// # Returns
    ///
    /// The decorations, in the order added, with their ranges in the current text.
    pub fn decorations(&self) -> &[Decoration] {
        &self.annotations().decorations
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_keep_inserts_at_their_edges_outside() {
        let edit = Transaction::new().insert(2, "ab");

        assert_eq!(map_range(&(2..6), &edit), 4..8);
        assert_eq!(map_range(&(0..2), &edit), 0..2);
        // Inside: the range grows.
        assert_eq!(map_range(&(0..6), &edit), 0..8);
    }

    #[test]
    fn ranges_shrink_when_their_text_is_deleted() {
        let edit = Transaction::new().delete(1..5);

        assert_eq!(map_range(&(2..4), &edit), 1..1);
        assert_eq!(map_range(&(3..8), &edit), 1..4);
        assert_eq!(map_range(&(0..3), &edit), 0..1);
    }

    #[test]
    fn inserts_at_a_guard_edge_are_allowed() {
        let mut annotations = Annotations::default();

        annotations.guards.push((GuardId(1), 2..6));
        assert!(
            annotations
                .blocking(
                    &Transaction::new().insert(2, "x"),
                    &Document::from_text("0123456789")
                )
                .is_none()
        );
        assert!(
            annotations
                .blocking(
                    &Transaction::new().insert(6, "x"),
                    &Document::from_text("0123456789")
                )
                .is_none()
        );
        assert!(
            annotations
                .blocking(
                    &Transaction::new().insert(3, "x"),
                    &Document::from_text("0123456789")
                )
                .is_some()
        );
        assert!(
            annotations
                .blocking(
                    &Transaction::new().delete(5..7),
                    &Document::from_text("0123456789")
                )
                .is_some()
        );
        assert!(
            annotations
                .blocking(
                    &Transaction::new().delete(6..7),
                    &Document::from_text("0123456789")
                )
                .is_none()
        );
    }

    #[test]
    fn newlines_are_counted_on_each_side() {
        let document = Document::from_text("a\n\nb\nc");

        assert_eq!(newlines_around(&document, 3, false), 2);
        assert_eq!(newlines_around(&document, 1, true), 2);
        assert_eq!(newlines_around(&document, 5, false), 1);
        assert_eq!(newlines_around(&document, 0, false), 0);
    }
}
