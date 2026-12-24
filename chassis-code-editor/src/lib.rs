//! The code editor of Chassis, the visual form designer for Pushrod.
//!
//! The crate has two layers. The **editing core** is the text, the selection, and the commands
//! that change them. It has no drawing code and no dependency on Pushrod's engine or a backend,
//! so it is tested on its own:
//!
//! - [`Document`] holds the text in a rope with a line index, so a 100,000-line file opens
//!   and edits without delay.
//! - [`Selection`] is the anchor and the caret, as byte offsets or lines and columns, with the
//!   column kept for moving up and down.
//! - [`Transaction`] is a set of range replacements applied together: the single way the text
//!   changes, for typing, paste, undo, and the code Chassis generates.
//! - [`EditorState`] runs [`Command`]s (insert, delete, move, and select by character, word,
//!   line, page, and document) and reports each change as an [`AppliedEdit`].
//! - [`History`] keeps every edit so [`EditorState::undo`] and [`EditorState::redo`] can revert
//!   it: consecutive typing is one step, and Chassis's generated edits can be grouped with the
//!   designer change that caused them ([`EditorState::grouped`]).
//! - The [`api`] for tools such as the Chassis designer: [`EditorState::insert_function`],
//!   [`EditorState::find_function`], read-only [guarded ranges](EditorState::add_guarded_range)
//!   that refuse edits and move with the text, and [decorations](EditorState::add_decoration).
//! - [`FindState`] finds text in the rope: the matches, the current one, and stepping through
//!   them with wrap-around (see the [`find`] module).
//! - [`Highlighter`] highlights the text with tree-sitter, re-parsing only what each edit
//!   touched. Rust is built in; [`register_language`] adds others (see the [`highlight`]
//!   module).
//!
//! The **view** (the `view` feature, on by default) is the [`CodeEditor`] widget built on the
//! core: a [`Gutter`] of line numbers, the visible lines, the current line, and a blinking caret.
//! It lays out and draws only the visible lines, each in a texture of its own, so typing
//! repaints one line and scrolling a 5,000-line file stays smooth. It takes the keyboard, the
//! mouse, the clipboard, and input methods as a code editor should (see the [`input`] module),
//! and reports every edit and selection with its range. With a language set
//! ([`CodeEditor::set_language`]) the visible lines are drawn in the colors of a
//! [`HighlightTheme`]; an [`EditorTheme`] colors the whole editor, and the [`themes`] module has
//! the built-in ones (Light, Dark, High contrast, and themes from VS Code and IntelliJ). Ctrl+F
//! opens a find bar in the upper right ([`CodeEditor::open_find`]).
//! The [`assist`] module adds a completion list, hover text, and signature help, which the
//! application fills (Chassis asks rust-analyzer), and errors and warnings are drawn underlined
//! with [decorations](DecorationKind::ErrorUnderline).
//! Build with `default-features = false`
//! for the core alone.
//!
//! `examples/editor.rs` opens, edits, and saves a file; `tests/golden.rs` compares each mockup
//! state with a golden image (`PUSHROD_GOLDEN=1`); `benches/editor.rs` times opening and
//! scrolling a 100,000-line file.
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

pub mod api;
#[cfg(feature = "view")]
pub mod assist;
pub mod buffer;
pub mod command;
pub mod find;
#[cfg(feature = "view")]
pub mod gutter;
pub mod highlight;
pub mod history;
pub mod indent;
#[cfg(feature = "view")]
pub mod input;
pub mod selection;
#[cfg(feature = "view")]
pub mod style;
#[cfg(feature = "view")]
pub mod theme;
#[cfg(feature = "view")]
pub mod themes;
pub mod transaction;
#[cfg(feature = "view")]
pub mod view;

pub use api::{Anchor, Decoration, DecorationId, DecorationKind, GuardId};
#[cfg(feature = "view")]
pub use assist::{
    AssistPopup, CompletionItem, CompletionRequested, HOVER_DELAY, HoverRequested, InfoKind,
    SignatureRequested,
};
pub use buffer::{Document, EditError, Position};
pub use command::{AppliedEdit, Command, DEFAULT_PAGE_LINES, EditorState, Movement};
pub use find::{FindOptions, FindState, MAX_MATCHES};
#[cfg(feature = "view")]
pub use gutter::Gutter;
#[cfg(feature = "view")]
pub use highlight::HighlightTheme;
pub use highlight::{
    FUNCTION_KINDS, HighlightError, HighlightKind, HighlightSpan, Highlighter, ParseStats, RUST,
    register_language, registered_languages,
};
pub use history::{EditKind, History};
pub use indent::{DEFAULT_INDENT_WIDTH, IndentUnit, MAX_BRACKET_SCAN};
#[cfg(feature = "view")]
pub use input::{EditorSelectionChanged, EditorTextChanged, FindChanged, GuardedEditBlocked};
pub use selection::Selection;
#[cfg(feature = "view")]
pub use style::{MONOSPACE_FAMILY, code_font, register_monospace};
#[cfg(feature = "view")]
pub use theme::EditorTheme;
pub use transaction::{Change, Transaction};
#[cfg(feature = "view")]
pub use view::{CodeEditor, CodeEditorParts, EditorLine};
