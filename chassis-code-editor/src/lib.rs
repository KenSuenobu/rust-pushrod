//! The code editor of Chassis, the visual form designer for Pushrod.
//!
//! This crate is the editing core: the text, the selection, and the commands that change
//! them. It has no drawing code and no dependency on Pushrod's engine or a backend, so it is
//! tested on its own; the `CodeEditor` widget built on it draws the text with Parley.
//!
//! - [`Document`] holds the text in a rope with a line index, so a 100,000-line file opens
//!   and edits without delay.
//! - [`Selection`] is the anchor and the caret, as byte offsets or lines and columns, with the
//!   column kept for moving up and down.
//! - [`Transaction`] is a set of range replacements applied together: the single way the text
//!   changes, for typing, paste, undo, and the code Chassis generates.
//! - [`EditorState`] runs [`Command`]s (insert, delete, move, and select by character, word,
//!   line, page, and document) and reports each change as an [`AppliedEdit`].
//!
//! ```
//! use chassis_code_editor::{Command, EditorState, Movement};
//!
//! let mut editor = EditorState::from_text("héllo\nwörld");
//! editor.execute(Command::Move(Movement::LineDown));
//! editor.execute(Command::Select(Movement::LineEnd));
//! let edit = editor.execute(Command::Insert("there".into())).unwrap();
//! assert_eq!(editor.document().text(), "héllo\nthere");
//!
//! // Every edit comes with the transaction that undoes it.
//! let mut document = editor.document().clone();
//! document.apply(&edit.inverse).unwrap();
//! assert_eq!(document.text(), "héllo\nwörld");
//! ```

pub mod buffer;
pub mod command;
pub mod selection;
pub mod transaction;

pub use buffer::{Document, EditError, Position};
pub use command::{AppliedEdit, Command, DEFAULT_PAGE_LINES, EditorState, Movement};
pub use selection::Selection;
pub use transaction::{Change, Transaction};
