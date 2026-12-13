// Key Bindings
// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # Key bindings
//!
//! The text editing commands every text widget shares ([`EditCommand`]), and the map from key
//! presses to them ([`KeyBindings`]).  A text widget looks a key press up instead of matching
//! keys itself, so every editor follows the same platform conventions and the application can
//! change them in one place.
//!
//! | Action | Windows and Linux ([`KeyBindings::pc`]) | macOS ([`KeyBindings::mac`]) |
//! |---|---|---|
//! | Move by word | Ctrl+Left / Ctrl+Right | Option+Left / Option+Right |
//! | Start / end of line | Home / End | Cmd+Left / Cmd+Right, Home / End |
//! | Delete word | Ctrl+Backspace / Ctrl+Delete | Option+Delete / Fn+Option+Delete |
//! | Delete to start of line | (none) | Cmd+Delete |
//! | Select all | Ctrl+A | Cmd+A |
//! | Copy / cut / paste | Ctrl+C / X / V | Cmd+C / X / V |
//! | ... and the older keys | Ctrl+Insert, Shift+Delete, Shift+Insert | (none) |
//! | Undo / redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Cmd+Z / Cmd+Shift+Z |
//! | Emacs keys | (none) | Ctrl+A / Ctrl+E / Ctrl+K |
//!
//! Every movement also has a selecting form with Shift held, and Left, Right, Backspace and
//! Delete on their own move or delete one character (a whole grapheme cluster; see
//! [`boundaries`](super::boundaries)).  On macOS the key labelled Delete is
//! [`Key::Backspace`], and Fn+Delete is [`Key::Delete`].
//!
//! [`KeyBindings::platform`] (the default) picks the preset for the platform the program is
//! built for.  Set the bindings for the whole application with
//! `Engine::set_key_bindings`, or for one field with `TextField::key_bindings`.
//!
//! **AltGr:** on Windows, the AltGr key arrives as Ctrl+Alt, and on Polish, German and other
//! layouts AltGr with a letter types a character.  So with [`KeyBindings::pc`] a key pressed
//! with both Ctrl and Alt is never a command; the character arrives as text instead.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::input::{Key, Modifiers};
//! use pushrod::text::{EditCommand, KeyBindings};
//!
//! let bindings = KeyBindings::pc().with(Key::F(2), Modifiers::empty(), EditCommand::SelectAll);
//!
//! assert_eq!(
//!     bindings.command(Key::Left, Modifiers::CTRL),
//!     Some(EditCommand::MoveWordLeft)
//! );
//! assert_eq!(bindings.command(Key::F(2), Modifiers::empty()), Some(EditCommand::SelectAll));
//! assert_eq!(bindings.command(Key::Char('v'), Modifiers::CTRL | Modifiers::ALT), None);
//! ```

use crate::action::Shortcut;
use crate::input::{Key, Modifiers};

/// A text editing command, the same in every text widget.
///
/// The `Move` commands move the caret and drop the selection; the `Select` commands move the
/// caret and keep the other end of the selection where it is.  The `Delete` commands remove the
/// selection when there is one, and otherwise the text between the caret and where the command
/// names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EditCommand {
    /// Moves one character left; with a selection, to its start.
    MoveLeft,
    /// Moves one character right; with a selection, to its end.
    MoveRight,
    /// Moves to the start of the word before the caret.
    MoveWordLeft,
    /// Moves to the end of the word after the caret.
    MoveWordRight,
    /// Moves to the start of the line.
    MoveLineStart,
    /// Moves to the end of the line.
    MoveLineEnd,
    /// Extends the selection one character left.
    SelectLeft,
    /// Extends the selection one character right.
    SelectRight,
    /// Extends the selection to the start of the word before the caret.
    SelectWordLeft,
    /// Extends the selection to the end of the word after the caret.
    SelectWordRight,
    /// Extends the selection to the start of the line.
    SelectLineStart,
    /// Extends the selection to the end of the line.
    SelectLineEnd,
    /// Deletes the character before the caret.
    DeleteBack,
    /// Deletes the character after the caret.
    DeleteForward,
    /// Deletes back to the start of the word before the caret.
    DeleteWordBack,
    /// Deletes forward to the end of the word after the caret.
    DeleteWordForward,
    /// Deletes from the caret back to the start of the line.
    DeleteToLineStart,
    /// Deletes from the caret to the end of the line.
    DeleteToLineEnd,
    /// Selects all of the text.
    SelectAll,
    /// Copies the selection to the clipboard.
    Copy,
    /// Copies the selection to the clipboard and deletes it.
    Cut,
    /// Inserts the clipboard's text at the caret, replacing the selection.
    Paste,
    /// Takes back the last edit, through the engine's one undo stack.
    Undo,
    /// Does the last undone edit again, through the engine's one undo stack.
    Redo,
}

impl EditCommand {
    /// Every command, in declaration order.
    pub const ALL: [EditCommand; 24] = [
        EditCommand::MoveLeft,
        EditCommand::MoveRight,
        EditCommand::MoveWordLeft,
        EditCommand::MoveWordRight,
        EditCommand::MoveLineStart,
        EditCommand::MoveLineEnd,
        EditCommand::SelectLeft,
        EditCommand::SelectRight,
        EditCommand::SelectWordLeft,
        EditCommand::SelectWordRight,
        EditCommand::SelectLineStart,
        EditCommand::SelectLineEnd,
        EditCommand::DeleteBack,
        EditCommand::DeleteForward,
        EditCommand::DeleteWordBack,
        EditCommand::DeleteWordForward,
        EditCommand::DeleteToLineStart,
        EditCommand::DeleteToLineEnd,
        EditCommand::SelectAll,
        EditCommand::Copy,
        EditCommand::Cut,
        EditCommand::Paste,
        EditCommand::Undo,
        EditCommand::Redo,
    ];
}

/// A map from key presses to [`EditCommand`]s.  See the [module documentation](self).
///
/// Keys are matched as [`Shortcut`]s: the modifiers must match exactly, a character key is
/// compared in lowercase, and Caps Lock is ignored.  Several keys may run the same command; the
/// first one bound is the one a menu shows ([`KeyBindings::shortcut_for`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindings {
    /// The bindings, in the order they were made.
    entries: Vec<(Shortcut, EditCommand)>,
    /// Whether a key held with both Ctrl and Alt (AltGr on Windows) is never a command.
    altgr_guard: bool,
}

impl Default for KeyBindings {
    /// Returns the bindings for the platform; see [`KeyBindings::platform`].
    ///
    /// # Returns
    ///
    /// The platform's bindings.
    fn default() -> Self {
        Self::platform()
    }
}

impl KeyBindings {
    /// Creates bindings with no keys and no AltGr rule, to build a custom map from.
    ///
    /// # Returns
    ///
    /// The empty bindings.
    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
            altgr_guard: false,
        }
    }

    /// Creates the Windows and Linux bindings: Ctrl is the command key and moves by word, the
    /// older Ctrl+Insert, Shift+Delete and Shift+Insert keys copy, cut and paste, and a key held
    /// with both Ctrl and Alt (AltGr) is never a command.
    ///
    /// # Returns
    ///
    /// The bindings.
    pub fn pc() -> Self {
        let none = Modifiers::empty();
        let shift = Modifiers::SHIFT;
        let ctrl = Modifiers::CTRL;
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;

        let mut bindings = Self::empty().altgr_guard(true);

        bindings.bind_all(&[
            (Key::Left, none, EditCommand::MoveLeft),
            (Key::Right, none, EditCommand::MoveRight),
            (Key::Left, ctrl, EditCommand::MoveWordLeft),
            (Key::Right, ctrl, EditCommand::MoveWordRight),
            (Key::Home, none, EditCommand::MoveLineStart),
            (Key::End, none, EditCommand::MoveLineEnd),
            (Key::Left, shift, EditCommand::SelectLeft),
            (Key::Right, shift, EditCommand::SelectRight),
            (Key::Left, ctrl_shift, EditCommand::SelectWordLeft),
            (Key::Right, ctrl_shift, EditCommand::SelectWordRight),
            (Key::Home, shift, EditCommand::SelectLineStart),
            (Key::End, shift, EditCommand::SelectLineEnd),
            (Key::Backspace, none, EditCommand::DeleteBack),
            (Key::Backspace, shift, EditCommand::DeleteBack),
            (Key::Delete, none, EditCommand::DeleteForward),
            (Key::Backspace, ctrl, EditCommand::DeleteWordBack),
            (Key::Delete, ctrl, EditCommand::DeleteWordForward),
            (Key::Char('a'), ctrl, EditCommand::SelectAll),
            (Key::Char('c'), ctrl, EditCommand::Copy),
            (Key::Char('x'), ctrl, EditCommand::Cut),
            (Key::Char('v'), ctrl, EditCommand::Paste),
            (Key::Insert, ctrl, EditCommand::Copy),
            (Key::Delete, shift, EditCommand::Cut),
            (Key::Insert, shift, EditCommand::Paste),
            (Key::Char('z'), ctrl, EditCommand::Undo),
            (Key::Char('y'), ctrl, EditCommand::Redo),
            (Key::Char('z'), ctrl_shift, EditCommand::Redo),
        ]);

        bindings
    }

    /// Creates the macOS bindings: Cmd is the command key and goes to the line ends, Option
    /// moves and deletes by word, Cmd+Delete deletes to the start of the line, and the Emacs keys
    /// Ctrl+A, Ctrl+E and Ctrl+K go to the start, go to the end, and delete to the end.
    ///
    /// # Returns
    ///
    /// The bindings.
    pub fn mac() -> Self {
        let none = Modifiers::empty();
        let shift = Modifiers::SHIFT;
        let ctrl = Modifiers::CTRL;
        let option = Modifiers::ALT;
        let option_shift = Modifiers::ALT | Modifiers::SHIFT;
        let cmd = Modifiers::GUI;
        let cmd_shift = Modifiers::GUI | Modifiers::SHIFT;

        let mut bindings = Self::empty();

        bindings.bind_all(&[
            (Key::Left, none, EditCommand::MoveLeft),
            (Key::Right, none, EditCommand::MoveRight),
            (Key::Left, option, EditCommand::MoveWordLeft),
            (Key::Right, option, EditCommand::MoveWordRight),
            (Key::Left, cmd, EditCommand::MoveLineStart),
            (Key::Right, cmd, EditCommand::MoveLineEnd),
            (Key::Home, none, EditCommand::MoveLineStart),
            (Key::End, none, EditCommand::MoveLineEnd),
            (Key::Left, shift, EditCommand::SelectLeft),
            (Key::Right, shift, EditCommand::SelectRight),
            (Key::Left, option_shift, EditCommand::SelectWordLeft),
            (Key::Right, option_shift, EditCommand::SelectWordRight),
            (Key::Left, cmd_shift, EditCommand::SelectLineStart),
            (Key::Right, cmd_shift, EditCommand::SelectLineEnd),
            (Key::Home, shift, EditCommand::SelectLineStart),
            (Key::End, shift, EditCommand::SelectLineEnd),
            (Key::Backspace, none, EditCommand::DeleteBack),
            (Key::Backspace, shift, EditCommand::DeleteBack),
            (Key::Delete, none, EditCommand::DeleteForward),
            (Key::Backspace, option, EditCommand::DeleteWordBack),
            (Key::Delete, option, EditCommand::DeleteWordForward),
            (Key::Backspace, cmd, EditCommand::DeleteToLineStart),
            (Key::Char('a'), cmd, EditCommand::SelectAll),
            (Key::Char('c'), cmd, EditCommand::Copy),
            (Key::Char('x'), cmd, EditCommand::Cut),
            (Key::Char('v'), cmd, EditCommand::Paste),
            (Key::Char('z'), cmd, EditCommand::Undo),
            (Key::Char('z'), cmd_shift, EditCommand::Redo),
            (Key::Char('a'), ctrl, EditCommand::MoveLineStart),
            (Key::Char('e'), ctrl, EditCommand::MoveLineEnd),
            (Key::Char('k'), ctrl, EditCommand::DeleteToLineEnd),
        ]);

        bindings
    }

    /// Creates the bindings for the platform the program is built for: [`KeyBindings::mac`] on
    /// macOS and [`KeyBindings::pc`] everywhere else.  This is the default.
    ///
    /// # Returns
    ///
    /// The platform's bindings.
    pub fn platform() -> Self {
        if cfg!(target_os = "macos") {
            Self::mac()
        } else {
            Self::pc()
        }
    }

    /// Turns the AltGr rule on or off: while it is on, a key held with both Ctrl and Alt is
    /// never a command.  [`KeyBindings::pc`] has it on; the others have it off.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to turn the rule on.
    ///
    /// # Returns
    ///
    /// The bindings, for chaining.
    pub fn altgr_guard(mut self, on: bool) -> Self {
        self.altgr_guard = on;
        self
    }

    /// Returns whether the AltGr rule is on (see [`KeyBindings::altgr_guard`]).
    ///
    /// # Returns
    ///
    /// `true` if a key held with both Ctrl and Alt is never a command.
    pub fn has_altgr_guard(&self) -> bool {
        self.altgr_guard
    }

    /// Adds a binding, replacing any command the same key press had; builder form of
    /// [`KeyBindings::bind`].
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers that must be held, exactly.
    /// * `command` - The command the key press runs.
    ///
    /// # Returns
    ///
    /// The bindings, for chaining.
    pub fn with(mut self, key: Key, modifiers: Modifiers, command: EditCommand) -> Self {
        self.bind(key, modifiers, command);
        self
    }

    /// Removes a binding; builder form of [`KeyBindings::unbind`].
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers.
    ///
    /// # Returns
    ///
    /// The bindings, for chaining.
    pub fn without(mut self, key: Key, modifiers: Modifiers) -> Self {
        self.unbind(key, modifiers);
        self
    }

    /// Binds a key press to a command.  A key press that already had a command gets the new one
    /// in its place, so the order menus see is kept; a new key press goes last.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers that must be held, exactly.
    /// * `command` - The command the key press runs.
    pub fn bind(&mut self, key: Key, modifiers: Modifiers, command: EditCommand) {
        let shortcut = Shortcut::new(key, modifiers);

        match self.entries.iter_mut().find(|(s, _)| *s == shortcut) {
            Some(entry) => entry.1 = command,
            None => self.entries.push((shortcut, command)),
        }
    }

    /// Removes the binding of a key press.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers.
    ///
    /// # Returns
    ///
    /// The command the key press ran, or `None` if it had none.
    pub fn unbind(&mut self, key: Key, modifiers: Modifiers) -> Option<EditCommand> {
        let shortcut = Shortcut::new(key, modifiers);
        let index = self.entries.iter().position(|(s, _)| *s == shortcut)?;

        Some(self.entries.remove(index).1)
    }

    /// Removes every key press bound to a command, such as to move it to another key.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    pub fn unbind_command(&mut self, command: EditCommand) {
        self.entries.retain(|(_, c)| *c != command);
    }

    /// Returns whether a key press is held with both Ctrl and Alt while the AltGr rule is on.
    ///
    /// # Arguments
    ///
    /// * `modifiers` - The modifiers held.
    ///
    /// # Returns
    ///
    /// `true` if the key press must be treated as typing, not as a command.
    pub fn is_altgr(&self, modifiers: Modifiers) -> bool {
        self.altgr_guard && modifiers.contains(Modifiers::CTRL | Modifiers::ALT)
    }

    /// Looks up the command for a key press.
    ///
    /// # Arguments
    ///
    /// * `key` - The key pressed.
    /// * `modifiers` - The modifiers held.
    ///
    /// # Returns
    ///
    /// The command, or `None` if the key press is not bound or is AltGr (see
    /// [`KeyBindings::is_altgr`]).
    pub fn command(&self, key: Key, modifiers: Modifiers) -> Option<EditCommand> {
        if self.is_altgr(modifiers) {
            return None;
        }

        let shortcut = Shortcut::new(key, modifiers);

        self.entries
            .iter()
            .find(|(s, _)| *s == shortcut)
            .map(|(_, c)| *c)
    }

    /// Returns the key press a menu shows for a command: the first one bound to it.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// The shortcut, or `None` if no key runs the command.
    pub fn shortcut_for(&self, command: EditCommand) -> Option<Shortcut> {
        self.entries
            .iter()
            .find(|(_, c)| *c == command)
            .map(|(s, _)| *s)
    }

    /// Returns every key press bound to a command, in the order they were bound.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    ///
    /// # Returns
    ///
    /// The shortcuts; empty if no key runs the command.
    pub fn shortcuts_for(&self, command: EditCommand) -> Vec<Shortcut> {
        self.entries
            .iter()
            .filter(|(_, c)| *c == command)
            .map(|(s, _)| *s)
            .collect()
    }

    /// Returns every binding, in the order they were made.
    ///
    /// # Returns
    ///
    /// An iterator over each key press and its command.
    pub fn iter(&self) -> impl Iterator<Item = (Shortcut, EditCommand)> + '_ {
        self.entries.iter().copied()
    }

    /// Returns how many key presses are bound.
    ///
    /// # Returns
    ///
    /// The number of bindings.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether no key press is bound.
    ///
    /// # Returns
    ///
    /// `true` if there are no bindings.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Binds a list of key presses, in order.
    ///
    /// # Arguments
    ///
    /// * `list` - Each key, its modifiers, and its command.
    fn bind_all(&mut self, list: &[(Key, Modifiers, EditCommand)]) {
        for (key, modifiers, command) in list {
            self.bind(*key, *modifiers, *command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Modifiers = Modifiers::empty();
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const CTRL: Modifiers = Modifiers::CTRL;
    const ALT: Modifiers = Modifiers::ALT;
    const CMD: Modifiers = Modifiers::GUI;

    /// Asserts that each key press runs the expected command (or none).
    fn expect(bindings: &KeyBindings, rows: &[(Key, Modifiers, Option<EditCommand>)]) {
        for (key, modifiers, command) in rows {
            assert_eq!(
                bindings.command(*key, *modifiers),
                *command,
                "{key:?} with {modifiers:?}"
            );
        }
    }

    #[test]
    fn the_pc_preset_matches_the_default_table() {
        use EditCommand::*;

        expect(
            &KeyBindings::pc(),
            &[
                (Key::Left, CTRL, Some(MoveWordLeft)),
                (Key::Right, CTRL, Some(MoveWordRight)),
                (Key::Home, NONE, Some(MoveLineStart)),
                (Key::End, NONE, Some(MoveLineEnd)),
                (Key::Backspace, CTRL, Some(DeleteWordBack)),
                (Key::Delete, CTRL, Some(DeleteWordForward)),
                (Key::Char('a'), CTRL, Some(SelectAll)),
                (Key::Char('c'), CTRL, Some(Copy)),
                (Key::Char('x'), CTRL, Some(Cut)),
                (Key::Char('v'), CTRL, Some(Paste)),
                (Key::Insert, CTRL, Some(Copy)),
                (Key::Delete, SHIFT, Some(Cut)),
                (Key::Insert, SHIFT, Some(Paste)),
                (Key::Char('z'), CTRL, Some(Undo)),
                (Key::Char('y'), CTRL, Some(Redo)),
                (Key::Char('z'), CTRL | SHIFT, Some(Redo)),
                // Not PC conventions.
                (Key::Left, ALT, None),
                (Key::Right, ALT, None),
                (Key::Left, CMD, None),
                (Key::Backspace, CMD, None),
                (Key::Char('a'), CMD, None),
                (Key::Char('e'), CTRL, None),
                (Key::Char('k'), CTRL, None),
            ],
        );
    }

    #[test]
    fn the_mac_preset_matches_the_default_table() {
        use EditCommand::*;

        expect(
            &KeyBindings::mac(),
            &[
                (Key::Left, ALT, Some(MoveWordLeft)),
                (Key::Right, ALT, Some(MoveWordRight)),
                (Key::Left, CMD, Some(MoveLineStart)),
                (Key::Right, CMD, Some(MoveLineEnd)),
                (Key::Home, NONE, Some(MoveLineStart)),
                (Key::End, NONE, Some(MoveLineEnd)),
                (Key::Backspace, ALT, Some(DeleteWordBack)),
                (Key::Delete, ALT, Some(DeleteWordForward)),
                (Key::Backspace, CMD, Some(DeleteToLineStart)),
                (Key::Char('a'), CMD, Some(SelectAll)),
                (Key::Char('c'), CMD, Some(Copy)),
                (Key::Char('x'), CMD, Some(Cut)),
                (Key::Char('v'), CMD, Some(Paste)),
                (Key::Char('z'), CMD, Some(Undo)),
                (Key::Char('z'), CMD | SHIFT, Some(Redo)),
                (Key::Char('a'), CTRL, Some(MoveLineStart)),
                (Key::Char('e'), CTRL, Some(MoveLineEnd)),
                (Key::Char('k'), CTRL, Some(DeleteToLineEnd)),
                // Not macOS conventions.
                (Key::Left, CTRL, None),
                (Key::Insert, CTRL, None),
                (Key::Delete, SHIFT, None),
                (Key::Insert, SHIFT, None),
                (Key::Char('y'), CMD, None),
                (Key::Char('c'), CTRL, None),
            ],
        );
    }

    #[test]
    fn both_presets_move_delete_and_select_by_character_and_with_shift() {
        use EditCommand::*;

        for bindings in [KeyBindings::pc(), KeyBindings::mac()] {
            expect(
                &bindings,
                &[
                    (Key::Left, NONE, Some(MoveLeft)),
                    (Key::Right, NONE, Some(MoveRight)),
                    (Key::Left, SHIFT, Some(SelectLeft)),
                    (Key::Right, SHIFT, Some(SelectRight)),
                    (Key::Home, SHIFT, Some(SelectLineStart)),
                    (Key::End, SHIFT, Some(SelectLineEnd)),
                    (Key::Backspace, NONE, Some(DeleteBack)),
                    (Key::Delete, NONE, Some(DeleteForward)),
                    (Key::Char('a'), NONE, None),
                    (Key::Return, NONE, None),
                ],
            );
        }

        expect(
            &KeyBindings::pc(),
            &[
                (Key::Left, CTRL | SHIFT, Some(SelectWordLeft)),
                (Key::Right, CTRL | SHIFT, Some(SelectWordRight)),
            ],
        );
        expect(
            &KeyBindings::mac(),
            &[
                (Key::Left, ALT | SHIFT, Some(SelectWordLeft)),
                (Key::Right, ALT | SHIFT, Some(SelectWordRight)),
                (Key::Left, CMD | SHIFT, Some(SelectLineStart)),
                (Key::Right, CMD | SHIFT, Some(SelectLineEnd)),
            ],
        );
    }

    #[test]
    fn altgr_is_never_a_command_on_a_pc() {
        let pc = KeyBindings::pc().with(Key::Char('v'), CTRL | ALT, EditCommand::Paste);

        assert!(pc.has_altgr_guard());
        assert_eq!(pc.command(Key::Char('v'), CTRL | ALT), None);
        assert_eq!(pc.command(Key::Char('c'), CTRL | ALT | SHIFT), None);
        assert!(!KeyBindings::mac().has_altgr_guard());
        assert_eq!(
            KeyBindings::mac()
                .with(Key::Char('v'), CTRL | ALT, EditCommand::Paste)
                .command(Key::Char('v'), CTRL | ALT),
            Some(EditCommand::Paste)
        );
    }

    #[test]
    fn caps_lock_and_case_never_change_the_command() {
        let pc = KeyBindings::pc();

        assert_eq!(
            pc.command(Key::Char('A'), CTRL | Modifiers::CAPS_LOCK),
            Some(EditCommand::SelectAll)
        );
    }

    #[test]
    fn bindings_can_be_replaced_added_and_removed() {
        let mut bindings = KeyBindings::pc();
        let count = bindings.len();

        bindings.bind(Key::Char('a'), CTRL, EditCommand::MoveLineStart);
        assert_eq!(bindings.len(), count);
        assert_eq!(
            bindings.command(Key::Char('a'), CTRL),
            Some(EditCommand::MoveLineStart)
        );

        bindings.bind(Key::F(2), NONE, EditCommand::SelectAll);
        assert_eq!(bindings.len(), count + 1);
        assert_eq!(
            bindings.shortcut_for(EditCommand::SelectAll),
            Some(Shortcut::new(Key::F(2), NONE))
        );

        assert_eq!(
            bindings.unbind(Key::F(2), NONE),
            Some(EditCommand::SelectAll)
        );
        assert_eq!(bindings.unbind(Key::F(2), NONE), None);
        assert_eq!(bindings.shortcut_for(EditCommand::SelectAll), None);

        bindings.unbind_command(EditCommand::Copy);
        assert!(bindings.shortcuts_for(EditCommand::Copy).is_empty());
        assert!(KeyBindings::empty().is_empty());
    }

    #[test]
    fn menus_see_the_command_key_of_each_platform() {
        assert_eq!(
            KeyBindings::pc().shortcut_for(EditCommand::Copy),
            Some(Shortcut::new(Key::Char('c'), CTRL))
        );
        assert_eq!(
            KeyBindings::mac().shortcut_for(EditCommand::Copy),
            Some(Shortcut::new(Key::Char('c'), CMD))
        );
        assert_eq!(
            KeyBindings::pc().shortcut_for(EditCommand::Redo),
            Some(Shortcut::new(Key::Char('y'), CTRL))
        );
        assert_eq!(KeyBindings::pc().shortcuts_for(EditCommand::Redo).len(), 2);
    }

    #[test]
    fn the_default_is_the_platforms_preset() {
        let expected = if cfg!(target_os = "macos") {
            KeyBindings::mac()
        } else {
            KeyBindings::pc()
        };

        assert_eq!(KeyBindings::default(), expected);
        assert_eq!(KeyBindings::platform(), expected);
    }

    #[test]
    fn every_command_has_a_key_on_some_platform() {
        for command in EditCommand::ALL {
            assert!(
                KeyBindings::pc().shortcut_for(command).is_some()
                    || KeyBindings::mac().shortcut_for(command).is_some(),
                "{command:?}"
            );
        }
    }
}
