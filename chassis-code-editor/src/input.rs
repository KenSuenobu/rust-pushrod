//! Input for the [`CodeEditor`](crate::CodeEditor): which key does what, where a click lands,
//! the input method's composition, and the events that report each change with its range.
//!
//! # Keys
//!
//! The editing keys come from Pushrod's [`KeyBindings`], so the editor follows the same platform
//! conventions as every text field (and the application can change them in one place). The keys
//! a code editor adds are handled here. On macOS, Cmd takes the place of Ctrl and Option moves by
//! word.
//!
//! | Key | Action |
//! |---|---|
//! | Left / Right | One character; with a selection, to its start or end |
//! | Up / Down | One line, keeping the column |
//! | Ctrl+Left / Ctrl+Right | One word |
//! | Home | First non-blank character; pressed again, column 0 |
//! | End | End of the line |
//! | Page Up / Page Down | One page of lines |
//! | Ctrl+Home / Ctrl+End | Start / end of the document (also Cmd+Up / Cmd+Down on macOS) |
//! | Shift + any of the above | Extends the selection |
//! | Tab / Shift+Tab | Indents / outdents the selected lines (Tab alone inserts an indent) |
//! | Return | New line, indented like the current one (one level deeper after an opening bracket) |
//! | Backspace / Delete | Deletes the selection, or a character |
//! | Ctrl+Backspace / Ctrl+Delete | Deletes a word |
//! | Ctrl+A | Selects all |
//! | Ctrl+C / Ctrl+X / Ctrl+V | Copy / cut / paste, through the backend's clipboard |
//! | Ctrl+Z / Ctrl+Y (or Ctrl+Shift+Z) | Undo / redo, on the editor's own [history](crate::history): a typed word is one step |
//!
//! Ctrl+Tab is left to the focus order, so the keyboard can always leave the editor.
//!
//! # Mouse
//!
//! A click places the caret, Shift+click extends the selection, a drag selects (scrolling when
//! it leaves the text), a double-click selects a word, and a triple-click a line. The wheel
//! scrolls. [`offset_in_line`] turns the column under the pointer into a place in the text.
//!
//! # Events
//!
//! Every edit is one [`Transaction`](crate::Transaction). After each edit made by the user the
//! editor emits `TextChanged { id }` and posts an [`EditorTextChanged`] with the edited range;
//! after the caret or the selection moves (without an edit) it emits `SelectionChanged { id }`
//! and posts an [`EditorSelectionChanged`] with the selected range. Both are posted to the
//! application only (`EventTarget::ApplicationOnly`); read them with `Engine::on_custom`.
//!
//! # Find
//!
//! Ctrl+F (Cmd+F on macOS) opens the find bar; see [`find_key`] for the keys that work it. The
//! editor emits `ValueChanged { id }` and posts a [`FindChanged`] whenever the search text, an
//! option, or the matches change.
//!
//! An edit the user tries inside a guarded (read-only) range is refused, and the editor posts a
//! [`GuardedEditBlocked`] instead (see the [`api`](crate::api) module).

use std::ops::Range;

use pushrod::input::{Key, Modifiers};
use pushrod::text::{EditCommand, KeyBindings};
use pushrod::widget::WidgetId;
use unicode_segmentation::UnicodeSegmentation;

use crate::api::GuardId;
use crate::command::{AppliedEdit, Command, Movement};
use crate::selection::Selection;

/// What a key press asks the editor to do.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditorAction {
    /// Runs an editing command.
    Run(Command),
    /// Runs a command and scrolls the view a page up (`-1`) or down (`1`) with the caret.
    Page(Command, isize),
    /// Copies the selection to the clipboard.
    Copy,
    /// Copies the selection to the clipboard and deletes it.
    Cut,
    /// Asks the backend for the clipboard text; it arrives as `PasteText`.
    Paste,
    /// Undoes the latest step of the editor's own history.
    Undo,
    /// Redoes the step last undone.
    Redo,
}

/// Returns what a key press does in the code editor.
///
/// The key bindings are looked up first ([`KeyBindings::command`]); the keys only a code editor
/// has (Up, Down, Page Up, Page Down, the ends of the document, Tab, and Return) come after.
///
/// # Arguments
///
/// * `key` - The key pressed.
/// * `modifiers` - The modifier keys held.
/// * `bindings` - The key bindings: the editor's own, or the application's.
/// * `indent` - The text one level of indentation is, inserted by Tab.
/// * `tab_width` - The columns Shift+Tab removes from each line.
///
/// # Returns
///
/// The action, or `None` when the key is not the editor's (such as Escape or Ctrl+Tab), or is
/// held with AltGr (its character arrives as text).
pub fn key_action(
    key: Key,
    modifiers: Modifiers,
    bindings: &KeyBindings,
    indent: &str,
    tab_width: usize,
) -> Option<EditorAction> {
    if bindings.is_altgr(modifiers) {
        return None;
    }

    if let Some(command) = bindings.command(key, modifiers) {
        return edit_action(command);
    }

    let shift = modifiers.contains(Modifiers::SHIFT);
    let command_key = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
    let other = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI | Modifiers::ALT);
    let go = |movement: Movement| {
        if shift {
            Command::Select(movement)
        } else {
            Command::Move(movement)
        }
    };

    let action = match key {
        Key::Home if command_key => EditorAction::Run(go(Movement::DocumentStart)),
        Key::End if command_key => EditorAction::Run(go(Movement::DocumentEnd)),
        Key::Up if modifiers.contains(Modifiers::GUI) => {
            EditorAction::Run(go(Movement::DocumentStart))
        }
        Key::Down if modifiers.contains(Modifiers::GUI) => {
            EditorAction::Run(go(Movement::DocumentEnd))
        }
        Key::Home if !other => EditorAction::Run(go(Movement::Home)),
        Key::End if !other => EditorAction::Run(go(Movement::LineEnd)),
        Key::Up if !other => EditorAction::Run(go(Movement::LineUp)),
        Key::Down if !other => EditorAction::Run(go(Movement::LineDown)),
        Key::PageUp if !other => EditorAction::Page(go(Movement::PageUp), -1),
        Key::PageDown if !other => EditorAction::Page(go(Movement::PageDown), 1),
        Key::Tab if !other && shift => EditorAction::Run(Command::Outdent(tab_width)),
        Key::Tab if !other => EditorAction::Run(Command::Indent(indent.to_string())),
        Key::Return | Key::KpEnter if !other => EditorAction::Run(Command::NewLine),
        _ => return None,
    };

    Some(action)
}

/// What a key press asks of the find bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FindKey {
    /// Opens the find bar, or moves the focus into it (Ctrl+F).
    Open,
    /// Steps to the next match (Return, F3).
    Next,
    /// Steps to the previous match (Shift+Return, Shift+F3).
    Previous,
    /// Closes the find bar and returns the focus to the editor (Escape).
    Close,
    /// Turns "match case" on or off (Alt+C).
    ToggleMatchCase,
    /// Turns "whole word" on or off (Alt+W).
    ToggleWholeWord,
}

/// Returns what a key press does to the find bar.
///
/// # Arguments
///
/// * `key` - The key pressed.
/// * `modifiers` - The modifier keys held.
/// * `open` - Whether the find bar is open: Return, F3, Escape, and the option keys only
///   work then. Ctrl+F always works.
///
/// # Returns
///
/// The action, or `None` when the key is not the find bar's.
pub fn find_key(key: Key, modifiers: Modifiers, open: bool) -> Option<FindKey> {
    let shift = modifiers.contains(Modifiers::SHIFT);
    let command = modifiers.intersects(Modifiers::CTRL | Modifiers::GUI);
    let alt = modifiers.contains(Modifiers::ALT);
    let plain = !command && !alt;

    match key {
        Key::Char(c) if command && !alt && c.eq_ignore_ascii_case(&'f') => Some(FindKey::Open),
        Key::Char(c) if open && alt && !command && c.eq_ignore_ascii_case(&'c') => {
            Some(FindKey::ToggleMatchCase)
        }
        Key::Char(c) if open && alt && !command && c.eq_ignore_ascii_case(&'w') => {
            Some(FindKey::ToggleWholeWord)
        }
        Key::Return | Key::KpEnter if open && plain && shift => Some(FindKey::Previous),
        Key::Return | Key::KpEnter if open && plain => Some(FindKey::Next),
        Key::F(3) if open && !command && !alt && shift => Some(FindKey::Previous),
        Key::F(3) if open && !command && !alt => Some(FindKey::Next),
        Key::Escape if open && plain => Some(FindKey::Close),
        _ => None,
    }
}

/// Returns the editor action for a text editing command of the key bindings.
///
/// # Arguments
///
/// * `command` - The command the key is bound to.
///
/// # Returns
///
/// The action; Home and its macOS equivalent (Cmd+Left) go to the first non-blank character.
/// `None` for a command the editor does not know.
fn edit_action(command: EditCommand) -> Option<EditorAction> {
    let run = |command: Command| Some(EditorAction::Run(command));

    match command {
        EditCommand::MoveLeft => run(Command::Move(Movement::CharLeft)),
        EditCommand::MoveRight => run(Command::Move(Movement::CharRight)),
        EditCommand::MoveWordLeft => run(Command::Move(Movement::WordLeft)),
        EditCommand::MoveWordRight => run(Command::Move(Movement::WordRight)),
        EditCommand::MoveLineStart => run(Command::Move(Movement::Home)),
        EditCommand::MoveLineEnd => run(Command::Move(Movement::LineEnd)),
        EditCommand::SelectLeft => run(Command::Select(Movement::CharLeft)),
        EditCommand::SelectRight => run(Command::Select(Movement::CharRight)),
        EditCommand::SelectWordLeft => run(Command::Select(Movement::WordLeft)),
        EditCommand::SelectWordRight => run(Command::Select(Movement::WordRight)),
        EditCommand::SelectLineStart => run(Command::Select(Movement::Home)),
        EditCommand::SelectLineEnd => run(Command::Select(Movement::LineEnd)),
        EditCommand::DeleteBack => run(Command::DeleteBackward),
        EditCommand::DeleteForward => run(Command::DeleteForward),
        EditCommand::DeleteWordBack => run(Command::DeleteTo(Movement::WordLeft)),
        EditCommand::DeleteWordForward => run(Command::DeleteTo(Movement::WordRight)),
        EditCommand::DeleteToLineStart => run(Command::DeleteTo(Movement::LineStart)),
        EditCommand::DeleteToLineEnd => run(Command::DeleteTo(Movement::LineEnd)),
        EditCommand::SelectAll => run(Command::SelectAll),
        EditCommand::Copy => Some(EditorAction::Copy),
        EditCommand::Cut => Some(EditorAction::Cut),
        EditCommand::Paste => Some(EditorAction::Paste),
        EditCommand::Undo => Some(EditorAction::Undo),
        EditCommand::Redo => Some(EditorAction::Redo),
        _ => None,
    }
}

/// Returns the place in a line nearest a display column, as a click finds it.
///
/// Columns count characters with tabs expanded to the next stop, as the line is drawn. A click
/// past the middle of a tab (or of any wide grapheme) lands after it.
///
/// # Arguments
///
/// * `line` - The line's text, without its line ending.
/// * `column` - The display column under the pointer.
/// * `tab_width` - The columns between tab stops.
///
/// # Returns
///
/// A byte offset into `line`, on a grapheme boundary; the end of the line for a column past it.
pub fn offset_in_line(line: &str, column: usize, tab_width: usize) -> usize {
    let tab_width = tab_width.max(1);
    let mut at = 0;

    for (offset, grapheme) in line.grapheme_indices(true) {
        if column <= at {
            return offset;
        }

        let width = grapheme.chars().fold(0, |width, c| {
            if c == '\t' {
                width + tab_width - (at + width) % tab_width
            } else {
                width + 1
            }
        });

        if column < at + width {
            return if (column - at) * 2 < width {
                offset
            } else {
                offset + grapheme.len()
            };
        }

        at += width;
    }

    line.len()
}

/// Normalizes text from the clipboard: Windows (`\r\n`) and old Mac (`\r`) line endings become
/// `\n`.
///
/// # Arguments
///
/// * `text` - The clipboard text.
///
/// # Returns
///
/// The text to insert.
pub fn normalize_paste(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The input method's composition (pre-edit) text, drawn at the caret until it is committed.
///
/// It is not part of the document: it sends no `TextChanged`, and the text it becomes arrives as
/// typed text when the input method commits it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Composition {
    /// The composition text so far.
    pub text: String,
    /// The input method's cursor inside `text`, in characters.
    pub cursor: usize,
}

impl Composition {
    /// Creates a composition from what the input method reported.
    ///
    /// # Arguments
    ///
    /// * `text` - The composition text; empty when the composition ended.
    /// * `cursor` - The input method's cursor or selection as `(start, length)` in characters,
    ///   if it reported one.
    ///
    /// # Returns
    ///
    /// The composition, with the cursor at its end when none was reported (or past the end), or
    /// `None` for empty text.
    pub fn new(text: &str, cursor: Option<(usize, usize)>) -> Option<Self> {
        if text.is_empty() {
            return None;
        }

        let chars = text.chars().count();

        Some(Self {
            text: text.to_string(),
            cursor: cursor.map_or(chars, |(start, _)| start.min(chars)),
        })
    }

    /// Returns the composition text before the cursor.
    ///
    /// # Returns
    ///
    /// A slice of [`Composition::text`].
    pub fn before_cursor(&self) -> &str {
        let end = self
            .text
            .char_indices()
            .nth(self.cursor)
            .map_or(self.text.len(), |(at, _)| at);

        &self.text[..end]
    }
}

/// Posted (to the application only) after every edit the user makes in a code editor, along
/// with `TextChanged { id }`.
///
/// ```no_run
/// use chassis_code_editor::input::EditorTextChanged;
/// use pushrod::engine::Engine;
///
/// let mut engine: Engine = Engine::new(pushrod::geometry::size(400, 300), 60);
///
/// engine.on_custom::<EditorTextChanged, _>(|_, _, _, change| {
///     println!("editor {} changed {:?}", change.id, change.range);
/// });
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EditorTextChanged {
    /// The editor.
    pub id: WidgetId,
    /// The byte range of the new text, in the document after the edit: from the start of the
    /// first change to the end of the last. Empty for a deletion.
    pub range: Range<usize>,
    /// The byte range the edit replaced, in the document before it.
    pub replaced: Range<usize>,
}

impl EditorTextChanged {
    /// Describes an edit made to an editor.
    ///
    /// # Arguments
    ///
    /// * `id` - The editor.
    /// * `edit` - The edit.
    ///
    /// # Returns
    ///
    /// The event payload, or `None` for an edit with no changes.
    pub fn new(id: WidgetId, edit: &AppliedEdit) -> Option<Self> {
        let changes = edit.transaction.changes();
        let start = changes.iter().map(|c| c.range.start).min()?;
        let end = changes.iter().map(|c| c.range.end).max()?;
        let growth: isize = changes
            .iter()
            .map(|c| c.text.len() as isize - c.range.len() as isize)
            .sum();

        Some(Self {
            id,
            range: start..end.saturating_add_signed(growth),
            replaced: start..end,
        })
    }
}

/// Posted (to the application only) when the user tries to change text inside a guarded
/// (read-only) range, such as the signature of a generated handler. The edit was refused:
/// nothing changed.
///
/// ```no_run
/// use chassis_code_editor::input::GuardedEditBlocked;
/// use pushrod::engine::Engine;
///
/// let mut engine: Engine = Engine::new(pushrod::geometry::size(400, 300), 60);
///
/// engine.on_custom::<GuardedEditBlocked, _>(|_, _, _, blocked| {
///     println!("editor {} refused an edit in {:?}", blocked.id, blocked.range);
/// });
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GuardedEditBlocked {
    /// The editor.
    pub id: WidgetId,
    /// The guard that refused the edit.
    pub guard: GuardId,
    /// The guarded byte range.
    pub range: Range<usize>,
}

/// Posted (to the application only) when the search text or an option of the find bar changes,
/// or the matches change with the text, along with `ValueChanged { id }`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FindChanged {
    /// The editor.
    pub id: WidgetId,
    /// How many matches the search has now.
    pub matches: usize,
}

/// Posted (to the application only) whenever the user moves the caret or changes the selection
/// of a code editor without editing, along with `SelectionChanged { id }`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EditorSelectionChanged {
    /// The editor.
    pub id: WidgetId,
    /// The selected byte range; empty (at the caret) when nothing is selected.
    pub range: Range<usize>,
    /// The caret, the end of the selection that moved, as a byte offset.
    pub caret: usize,
}

impl EditorSelectionChanged {
    /// Describes an editor's selection.
    ///
    /// # Arguments
    ///
    /// * `id` - The editor.
    /// * `selection` - Its selection.
    ///
    /// # Returns
    ///
    /// The event payload.
    pub fn new(id: WidgetId, selection: Selection) -> Self {
        Self {
            id,
            range: selection.range(),
            caret: selection.caret(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_land_on_the_nearest_boundary() {
        assert_eq!(offset_in_line("let x", 0, 4), 0);
        assert_eq!(offset_in_line("let x", 3, 4), 3);
        assert_eq!(offset_in_line("let x", 99, 4), 5);
        // A tab from column 0 to 4: the first half before it, the second after.
        assert_eq!(offset_in_line("\tx", 1, 4), 0);
        assert_eq!(offset_in_line("\tx", 2, 4), 1);
        assert_eq!(offset_in_line("\tx", 4, 4), 1);
        assert_eq!(offset_in_line("\tx", 5, 4), 2);
        // Multi-byte characters.
        assert_eq!(offset_in_line("größe", 3, 4), 4);
    }

    #[test]
    fn find_keys() {
        let none = Modifiers::empty();
        let ctrl = Modifiers::CTRL;

        assert_eq!(find_key(Key::Char('f'), ctrl, false), Some(FindKey::Open));
        assert_eq!(find_key(Key::Char('f'), none, false), None);
        assert_eq!(find_key(Key::Return, none, false), None);
        assert_eq!(find_key(Key::Return, none, true), Some(FindKey::Next));
        assert_eq!(
            find_key(Key::Return, Modifiers::SHIFT, true),
            Some(FindKey::Previous)
        );
        assert_eq!(find_key(Key::F(3), none, true), Some(FindKey::Next));
        assert_eq!(
            find_key(Key::F(3), Modifiers::SHIFT, true),
            Some(FindKey::Previous)
        );
        assert_eq!(find_key(Key::Escape, none, true), Some(FindKey::Close));
        assert_eq!(find_key(Key::Escape, none, false), None);
        assert_eq!(
            find_key(Key::Char('c'), Modifiers::ALT, true),
            Some(FindKey::ToggleMatchCase)
        );
        assert_eq!(
            find_key(Key::Char('w'), Modifiers::ALT, true),
            Some(FindKey::ToggleWholeWord)
        );
    }

    #[test]
    fn pasted_line_endings_become_newlines() {
        assert_eq!(normalize_paste("a\r\nb\rc\n"), "a\nb\nc\n");
    }

    #[test]
    fn a_composition_keeps_its_cursor_inside_the_text() {
        assert_eq!(Composition::new("", None), None);

        let composition = Composition::new("かな", Some((1, 0))).unwrap();

        assert_eq!(composition.before_cursor(), "か");
        assert_eq!(Composition::new("かな", Some((9, 0))).unwrap().cursor, 2);
        assert_eq!(
            Composition::new("かな", None).unwrap().before_cursor(),
            "かな"
        );
    }
}
