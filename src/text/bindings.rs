// Text Editing Key Bindings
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

//! # Text editing key bindings
//!
//! An [`EditCommand`] is something a text editor does (move the caret by a word, delete to the
//! start of the line, paste).  [`KeyBindings`] maps a key and its modifiers to one.  A text
//! widget looks the press up instead of matching keys itself, so every platform gets its own
//! conventions and an application can change them:
//!
//! | Action | Windows and Linux ([`KeyBindings::pc`]) | macOS ([`KeyBindings::mac`]) |
//! |---|---|---|
//! | Move by word | Ctrl+Left / Ctrl+Right | Option+Left / Option+Right |
//! | Start / end of line | Home / End | Cmd+Left / Cmd+Right, Home / End |
//! | Delete word | Ctrl+Backspace / Ctrl+Delete | Option+Backspace / Option+Delete |
//! | Delete to start of line | (none) | Cmd+Backspace |
//! | Select all | Ctrl+A | Cmd+A |
//! | Copy / cut / paste | Ctrl+C / X / V | Cmd+C / X / V |
//! | The older keys | Ctrl+Insert, Shift+Delete, Shift+Insert | (none) |
//! | Undo / redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z | Cmd+Z / Cmd+Shift+Z |
//! | Emacs keys | (none) | Ctrl+A / Ctrl+E / Ctrl+K |
//!
//! Every movement also has a select variant on the same keys with Shift held.
//!
//! ```
//! use pushrod::input::{Key, Modifiers};
//! use pushrod::text::{EditCommand, KeyBindings, Motion};
//!
//! let mut keys = KeyBindings::pc();
//!
//! assert_eq!(
//!     keys.command(Key::Left, Modifiers::CTRL),
//!     Some(EditCommand::Move(Motion::WordLeft))
//! );
//!
//! // Rebind Select All to F2.
//! keys.rebind(EditCommand::SelectAll, Key::F(2), Modifiers::empty());
//! assert_eq!(keys.command(Key::F(2), Modifiers::empty()), Some(EditCommand::SelectAll));
//! assert_eq!(keys.command(Key::Char('a'), Modifiers::CTRL), None);
//! ```

use crate::action::Shortcut;
use crate::input::{Key, Modifiers};

/// Where a movement or a selection goes, as the caret sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Motion {
    /// One character to the left.
    Left,
    /// One character to the right.
    Right,
    /// To the start of the previous word.
    WordLeft,
    /// To the end of the next word.
    WordRight,
    /// To the start of the line.
    LineStart,
    /// To the end of the line.
    LineEnd,
}

/// Something a text editor does in answer to a key.  See the [module](self) for the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EditCommand {
    /// Moves the caret and drops the selection.
    Move(Motion),
    /// Moves the caret and extends the selection to it.
    Select(Motion),
    /// Deletes the selection, or else the character before the caret.
    DeleteBack,
    /// Deletes the selection, or else the character after the caret.
    DeleteForward,
    /// Deletes the selection, or else the word before the caret.
    DeleteWordBack,
    /// Deletes the selection, or else the word after the caret.
    DeleteWordForward,
    /// Deletes the selection, or else everything from the caret back to the start of the line.
    DeleteToLineStart,
    /// Deletes the selection, or else everything from the caret on to the end of the line.
    DeleteToLineEnd,
    /// Selects all the text.
    SelectAll,
    /// Copies the selection to the clipboard.
    Copy,
    /// Copies the selection to the clipboard and deletes it.
    Cut,
    /// Pastes the clipboard text.
    Paste,
    /// Undoes the last edit, through the engine's Undo action.
    Undo,
    /// Redoes the last undone edit, through the engine's Redo action.
    Redo,
}

/// A map from a key and its modifiers to an [`EditCommand`].
///
/// A press must match the modifiers exactly ([`Modifiers::CAPS_LOCK`] never counts, and letters
/// compare in lowercase).  Bindings keep the order they were added in; when several keys do the
/// same thing, [`KeyBindings::shortcut_for`] reports the first, which is the one a menu shows.
///
/// The default is [`KeyBindings::platform`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindings {
    entries: Vec<(Shortcut, EditCommand)>,
    altgr_guard: bool,
}

impl Default for KeyBindings {
    /// Creates the bindings for the platform the program was built for.
    ///
    /// # Returns
    ///
    /// [`KeyBindings::platform`].
    fn default() -> Self {
        Self::platform()
    }
}

impl KeyBindings {
    /// Creates an empty map: no key is a command.  The AltGr guard is off.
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

    /// Creates the Windows and Linux bindings (see the [module](self) table).  The AltGr guard is
    /// on, so a press with both Ctrl and Alt is never a command.
    ///
    /// # Returns
    ///
    /// The bindings.
    pub fn pc() -> Self {
        let mut keys = Self::empty();
        let ctrl = Modifiers::CTRL;
        let none = Modifiers::empty();

        keys.altgr_guard = true;
        keys.add_motion(Key::Left, none, Motion::Left);
        keys.add_motion(Key::Right, none, Motion::Right);
        keys.add_motion(Key::Left, ctrl, Motion::WordLeft);
        keys.add_motion(Key::Right, ctrl, Motion::WordRight);
        keys.add_motion(Key::Home, none, Motion::LineStart);
        keys.add_motion(Key::End, none, Motion::LineEnd);
        keys.bind(Key::Backspace, none, EditCommand::DeleteBack);
        keys.bind(Key::Delete, none, EditCommand::DeleteForward);
        keys.bind(Key::Backspace, ctrl, EditCommand::DeleteWordBack);
        keys.bind(Key::Delete, ctrl, EditCommand::DeleteWordForward);
        keys.bind(Key::Char('a'), ctrl, EditCommand::SelectAll);
        keys.bind(Key::Char('c'), ctrl, EditCommand::Copy);
        keys.bind(Key::Char('x'), ctrl, EditCommand::Cut);
        keys.bind(Key::Char('v'), ctrl, EditCommand::Paste);
        keys.bind(Key::Insert, ctrl, EditCommand::Copy);
        keys.bind(Key::Delete, Modifiers::SHIFT, EditCommand::Cut);
        keys.bind(Key::Insert, Modifiers::SHIFT, EditCommand::Paste);
        keys.bind(Key::Char('z'), ctrl, EditCommand::Undo);
        keys.bind(Key::Char('y'), ctrl, EditCommand::Redo);
        keys.bind(Key::Char('z'), ctrl | Modifiers::SHIFT, EditCommand::Redo);
        keys
    }

    /// Creates the macOS bindings (see the [module](self) table), including the Emacs keys
    /// Ctrl+A, Ctrl+E, and Ctrl+K.  The AltGr guard is off: Option never acts as AltGr there.
    ///
    /// # Returns
    ///
    /// The bindings.
    pub fn mac() -> Self {
        let mut keys = Self::empty();
        let (cmd, alt, ctrl) = (Modifiers::GUI, Modifiers::ALT, Modifiers::CTRL);
        let none = Modifiers::empty();

        keys.add_motion(Key::Left, none, Motion::Left);
        keys.add_motion(Key::Right, none, Motion::Right);
        keys.add_motion(Key::Left, alt, Motion::WordLeft);
        keys.add_motion(Key::Right, alt, Motion::WordRight);
        keys.add_motion(Key::Left, cmd, Motion::LineStart);
        keys.add_motion(Key::Right, cmd, Motion::LineEnd);
        keys.add_motion(Key::Home, none, Motion::LineStart);
        keys.add_motion(Key::End, none, Motion::LineEnd);
        keys.bind(Key::Backspace, none, EditCommand::DeleteBack);
        keys.bind(Key::Delete, none, EditCommand::DeleteForward);
        keys.bind(Key::Backspace, alt, EditCommand::DeleteWordBack);
        keys.bind(Key::Delete, alt, EditCommand::DeleteWordForward);
        keys.bind(Key::Backspace, cmd, EditCommand::DeleteToLineStart);
        keys.bind(Key::Char('a'), cmd, EditCommand::SelectAll);
        keys.bind(Key::Char('c'), cmd, EditCommand::Copy);
        keys.bind(Key::Char('x'), cmd, EditCommand::Cut);
        keys.bind(Key::Char('v'), cmd, EditCommand::Paste);
        keys.bind(Key::Char('z'), cmd, EditCommand::Undo);
        keys.bind(Key::Char('z'), cmd | Modifiers::SHIFT, EditCommand::Redo);
        keys.bind(Key::Char('a'), ctrl, EditCommand::Move(Motion::LineStart));
        keys.bind(Key::Char('e'), ctrl, EditCommand::Move(Motion::LineEnd));
        keys.bind(Key::Char('k'), ctrl, EditCommand::DeleteToLineEnd);
        keys
    }

    /// Creates the bindings for the platform the program was built for.
    ///
    /// # Returns
    ///
    /// [`KeyBindings::mac`] on macOS, otherwise [`KeyBindings::pc`].
    pub fn platform() -> Self {
        if cfg!(target_os = "macos") {
            Self::mac()
        } else {
            Self::pc()
        }
    }

    /// Binds a movement and its select variant (the same key with Shift held).
    fn add_motion(&mut self, key: Key, modifiers: Modifiers, motion: Motion) {
        self.bind(key, modifiers, EditCommand::Move(motion));
        self.bind(
            key,
            modifiers | Modifiers::SHIFT,
            EditCommand::Select(motion),
        );
    }

    /// Binds a key to a command, replacing what the key did before.  Other keys that run the
    /// same command keep working.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers that must be held, exactly.
    /// * `command` - What the key does.
    pub fn bind(&mut self, key: Key, modifiers: Modifiers, command: EditCommand) {
        let shortcut = Shortcut::new(key, modifiers);

        match self.entries.iter_mut().find(|(s, _)| *s == shortcut) {
            Some(entry) => entry.1 = command,
            None => self.entries.push((shortcut, command)),
        }
    }

    /// Removes the binding of a key, if it has one.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers that must be held, exactly.
    ///
    /// # Returns
    ///
    /// The command the key had, or `None`.
    pub fn unbind(&mut self, key: Key, modifiers: Modifiers) -> Option<EditCommand> {
        let shortcut = Shortcut::new(key, modifiers);
        let at = self.entries.iter().position(|(s, _)| *s == shortcut)?;

        Some(self.entries.remove(at).1)
    }

    /// Removes every key that runs a command.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    pub fn unbind_command(&mut self, command: EditCommand) {
        self.entries.retain(|(_, c)| *c != command);
    }

    /// Moves a command to one key: removes every key that ran it, then binds the new one.
    ///
    /// # Arguments
    ///
    /// * `command` - The command.
    /// * `key` - Its new key.
    /// * `modifiers` - The modifiers that must be held, exactly.
    pub fn rebind(&mut self, command: EditCommand, key: Key, modifiers: Modifiers) {
        self.unbind_command(command);
        self.bind(key, modifiers, command);
    }

    /// Turns the AltGr guard on or off.  While it is on, a press with both Ctrl and Alt held is
    /// never a command, because on Windows AltGr arrives as Ctrl+Alt and types a character on
    /// layouts such as Polish and German.  [`KeyBindings::pc`] turns it on.
    ///
    /// # Arguments
    ///
    /// * `on` - Whether to ignore Ctrl+Alt presses.
    pub fn set_altgr_guard(&mut self, on: bool) {
        self.altgr_guard = on;
    }

    /// Returns whether the AltGr guard is on (see [`KeyBindings::set_altgr_guard`]).
    ///
    /// # Returns
    ///
    /// `true` if Ctrl+Alt presses are never commands.
    pub fn altgr_guard(&self) -> bool {
        self.altgr_guard
    }

    /// Looks up a key press.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifiers held.
    ///
    /// # Returns
    ///
    /// The command, or `None` if the key is unbound, or the AltGr guard is on and both Ctrl and
    /// Alt are held.
    pub fn command(&self, key: Key, modifiers: Modifiers) -> Option<EditCommand> {
        if self.altgr_guard && modifiers.contains(Modifiers::CTRL | Modifiers::ALT) {
            return None;
        }

        let shortcut = Shortcut::new(key, modifiers);

        self.entries
            .iter()
            .find(|(s, _)| *s == shortcut)
            .map(|(_, c)| *c)
    }

    /// Finds the key a command is shown with: the first one bound to it.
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

    /// Lists every binding, in the order they were added.
    ///
    /// # Returns
    ///
    /// The shortcut and command pairs.
    pub fn iter(&self) -> impl Iterator<Item = (Shortcut, EditCommand)> + '_ {
        self.entries.iter().copied()
    }

    /// Returns how many keys are bound.
    ///
    /// # Returns
    ///
    /// The number of bindings.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether no key is bound.
    ///
    /// # Returns
    ///
    /// `true` if the map is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_variants_are_bound_with_shift() {
        let keys = KeyBindings::pc();

        assert_eq!(
            keys.command(Key::Left, Modifiers::CTRL | Modifiers::SHIFT),
            Some(EditCommand::Select(Motion::WordLeft))
        );
    }

    #[test]
    fn caps_lock_and_letter_case_do_not_matter() {
        let keys = KeyBindings::pc();

        assert_eq!(
            keys.command(Key::Char('V'), Modifiers::CTRL | Modifiers::CAPS_LOCK),
            Some(EditCommand::Paste)
        );
    }

    #[test]
    fn altgr_guard_blocks_ctrl_alt_only_when_on() {
        let mut keys = KeyBindings::pc();
        let altgr = Modifiers::CTRL | Modifiers::ALT;

        keys.bind(Key::Char('v'), altgr, EditCommand::Paste);
        assert_eq!(keys.command(Key::Char('v'), altgr), None);

        keys.set_altgr_guard(false);
        assert_eq!(
            keys.command(Key::Char('v'), altgr),
            Some(EditCommand::Paste)
        );
    }

    #[test]
    fn bind_replaces_and_unbind_removes() {
        let mut keys = KeyBindings::empty();

        keys.bind(Key::F(2), Modifiers::empty(), EditCommand::Copy);
        keys.bind(Key::F(2), Modifiers::empty(), EditCommand::Cut);
        assert_eq!(keys.len(), 1);
        assert_eq!(
            keys.unbind(Key::F(2), Modifiers::empty()),
            Some(EditCommand::Cut)
        );
        assert!(keys.is_empty());
    }

    #[test]
    fn the_first_key_of_a_command_is_its_shortcut() {
        let pc = KeyBindings::pc().shortcut_for(EditCommand::Copy).unwrap();
        let mac = KeyBindings::mac().shortcut_for(EditCommand::Copy).unwrap();

        assert_eq!(pc, Shortcut::new(Key::Char('c'), Modifiers::CTRL));
        assert_eq!(mac, Shortcut::new(Key::Char('c'), Modifiers::GUI));
    }
}
