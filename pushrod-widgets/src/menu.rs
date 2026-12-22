// Pushrod Widgets
// Menu bar and drop-down menus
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

//! # Menu bar and menus
//!
//! A [`MenuBar`] with drop-down [`Menu`]s, drawn by Pushrod so they look and behave the same on
//! every platform.  The operating system's menu bar and native menus are never used.
//!
//! All three widgets are ordinary `Widget`s, and the bar and the menus are
//! [`Composite`](pushrod::composite::Composite)s, so every title and item is a part with its own
//! ID, text, font, and color:
//!
//! ```text
//!   MenuBar
//!    ├── "title:0"  MenuItem   "File"   (inverted while its menu is open)
//!    ├── "menu:0"   Menu       hidden until opened; drawn in the overlay layer
//!    │    ├── "item:0"     MenuItem   "New"      Ctrl+N
//!    │    ├── "item:1"     MenuItem   separator
//!    │    ├── "submenu:0"  Menu       the submenu of "Recent"
//!    │    └── "item:2"     MenuItem   "Recent"   >
//!    ├── "title:1"  MenuItem   "Edit"
//!    └── "menu:1"   Menu
//! ```
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Open: press a title, or its mnemonic
//!     Open --> Open: hover another title, Left or Right
//!     Open --> Submenu: hover a submenu item, or Right
//!     Submenu --> Open: Left or Escape
//!     Open --> Closed: choose an item (Triggered)
//!     Submenu --> Closed: choose an item (Triggered)
//!     Open --> Closed: Escape, or a press outside
//! ```
//!
//! # Mouse
//!
//! Pressing a title opens its menu; pressing it again closes it.  While a menu is open, moving
//! over another title switches to that menu, and moving over an item highlights it (an item with
//! a submenu opens it).  Releasing the mouse button over an item chooses it, so both styles
//! work: press, drag, and release, or click the title and then click the item.  A press outside
//! the menus closes them.
//!
//! # Keyboard
//!
//! | Key | What it does |
//! |---|---|
//! | A title's mnemonic (`_File`: Alt+F, or F) | Opens that menu with its first item highlighted |
//! | Up, Down, Home, End | Move the highlight, skipping separators and disabled items |
//! | Right | Opens the highlighted item's submenu, or else the next menu |
//! | Left | Closes a submenu, or else opens the previous menu |
//! | Return, Space | Chooses the highlighted item |
//! | An item's mnemonic | Chooses that item |
//! | Escape | Closes the submenu or menu that is open |
//!
//! # Events
//!
//! Choosing an item closes every menu and emits, for the item's ID:
//!
//! - `Clicked` (an ordinary item) or `Toggled` (a check or radio item), so `Engine::on_click`
//!   and `Engine::on_toggle` run, and an item bound to an action with `Engine::bind_widget`
//!   triggers the action (`Engine::on_action`);
//! - then `Triggered { id, action }` with the item's action name.
//!
//! Opening and closing a menu emit `EngineEvent::MenuOpened` and `EngineEvent::MenuClosed`.
//!
//! # Menus from resources
//!
//! A menu designed in Chassis is a menu resource in the program's resource file.
//! [`menu_bar_from_resource`] and [`menu_from_resource`] build the widgets from it, loaded at
//! run time by ID, and [`bind_menu_actions`] binds each item to the action its action name
//! names.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_widgets::menu::{Menu, MenuBar, MenuItem};
//!
//! let mut engine: Engine<Vec<String>> = Engine::new(size(400, 300), 60);
//! let bar = engine.add_widget(
//!     MenuBar::new().size(400, 24).menu(
//!         Menu::new("_File")
//!             .item(MenuItem::new("_New").shortcut_text("Ctrl+N"))
//!             .separator()
//!             .item(MenuItem::new("_Quit").shortcut_text("Ctrl+Q")),
//!     ),
//! );
//!
//! let file = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus()[0];
//! let quit = engine.widgets().get_as::<Menu>(file).unwrap().items()[2];
//!
//! engine.on_click(quit, |log, _ui| log.push("quit".to_string()));
//! ```

mod bar;
mod context;
mod drop_down;
mod item;
mod resource;

pub use bar::{BAR_HEIGHT, MenuBar, MenuBarParts};
pub use context::{ContextMenus, open_context_menu};
pub use drop_down::{Menu, MenuParts};
pub use item::{ITEM_HEIGHT, MENU_ICON_SIZE, MenuItem, MenuItemKind, SEPARATOR_HEIGHT};
pub use resource::{
    bind_menu_actions, menu_bar_from_resource, menu_from_items, menu_from_resource,
    menu_item_from_resource,
};

use pushrod::action::Shortcut;
use pushrod::cache::WidgetCache;
use pushrod::event::{Event, EventCtx};
use pushrod::font::Font;
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint;
use pushrod::text::{EditCommand, KeyBindings};
use pushrod::widget::{Widget, WidgetId};

/// The name of the list of a menu's item parts: `"item:0"`, `"item:1"`, and so on.
pub const ITEM_LIST: &str = "item";

/// The name of the list of a menu's submenu parts: `"submenu:0"`, and so on, in the order the
/// submenus were added.
pub const SUBMENU_LIST: &str = "submenu";

/// The name of the list of a menu bar's title parts: `"title:0"`, and so on.
pub const TITLE_LIST: &str = "title";

/// The name of the list of a menu bar's menu parts: `"menu:0"`, and so on.
pub const MENU_LIST: &str = "menu";

/// Turns Left and Right around in a right-to-left menu, so the arrow keys follow what the user
/// sees: Left moves to the next title and opens a submenu (which opens leftward), Right goes
/// back.
///
/// # Arguments
///
/// * `key` - The key pressed.
/// * `rtl` - Whether the menu is right to left.
///
/// # Returns
///
/// The key as a left-to-right menu understands it.
pub(crate) fn logical_key(key: Key, rtl: bool) -> Key {
    match key {
        Key::Left if rtl => Key::Right,
        Key::Right if rtl => Key::Left,
        other => other,
    }
}

/// Estimates the width of a label, for sizing a menu before it is drawn.
///
/// Menus are sized when their items change, outside of painting, so no font is available to
/// measure with; the estimate is an average character width for the font's size.
///
/// # Arguments
///
/// * `font` - The label's font.
/// * `label` - The label; a mnemonic marker (`_`) is not counted.
///
/// # Returns
///
/// The estimated width in pixels.
pub(crate) fn text_width(font: &Font, label: &str) -> u32 {
    let (plain, _) = paint::parse_mnemonic(label);
    let per_character = (u32::from(font.size()) * 4).div_ceil(7).max(6);

    plain.chars().count() as u32 * per_character
}

/// Formats a keyboard shortcut the way a menu shows it, such as `Ctrl+S` or `Ctrl+Shift+F5`.
///
/// # Arguments
///
/// * `shortcut` - The shortcut.
///
/// # Returns
///
/// The modifiers in the order Ctrl, Alt, Shift, Cmd, then the key, joined with `+`.
///
/// # Examples
///
/// ```rust
/// use pushrod::action::Shortcut;
/// use pushrod::input::{Key, Modifiers};
/// use pushrod_widgets::menu::shortcut_label;
///
/// let save = Shortcut::new(Key::Char('s'), Modifiers::CTRL);
///
/// assert_eq!(shortcut_label(&save), "Ctrl+S");
/// ```
pub fn shortcut_label(shortcut: &Shortcut) -> String {
    let mut parts: Vec<String> = Vec::new();

    for (flag, name) in [
        (Modifiers::CTRL, "Ctrl"),
        (Modifiers::ALT, "Alt"),
        (Modifiers::SHIFT, "Shift"),
        (Modifiers::GUI, "Cmd"),
    ] {
        if shortcut.modifiers.contains(flag) {
            parts.push(name.to_string());
        }
    }

    parts.push(match shortcut.key {
        Key::Char(' ') => "Space".to_string(),
        Key::Char(c) => c.to_uppercase().collect(),
        Key::F(n) => format!("F{n}"),
        Key::Return | Key::KpEnter => "Enter".to_string(),
        Key::Escape => "Esc".to_string(),
        Key::Backspace => "Backspace".to_string(),
        Key::PageUp => "PgUp".to_string(),
        Key::PageDown => "PgDn".to_string(),
        other => format!("{other:?}"),
    });

    parts.join("+")
}

/// Formats the key a menu shows for a text editing command, from the active key bindings, so a
/// Copy item reads `Cmd+C` with [`KeyBindings::mac`] and `Ctrl+C` with [`KeyBindings::pc`].
/// Pass `Engine::key_bindings` (or a field's own bindings) and set the result with
/// [`MenuItem::shortcut_text`].
///
/// # Arguments
///
/// * `bindings` - The active key bindings.
/// * `command` - The command.
///
/// # Returns
///
/// The label of the first key bound to the command, or an empty string if none is.
///
/// # Examples
///
/// ```rust
/// use pushrod::text::{EditCommand, KeyBindings};
/// use pushrod_widgets::menu::command_label;
///
/// assert_eq!(command_label(&KeyBindings::mac(), EditCommand::Copy), "Cmd+C");
/// assert_eq!(command_label(&KeyBindings::pc(), EditCommand::Copy), "Ctrl+C");
/// ```
pub fn command_label(bindings: &KeyBindings, command: EditCommand) -> String {
    bindings
        .shortcut_for(command)
        .map(|shortcut| shortcut_label(&shortcut))
        .unwrap_or_default()
}

/// Chooses a menu item: flips a check item, selects a radio item (clearing the other radio
/// items next to it), emits the item's events, and closes every open menu.
///
/// Emits `Toggled` for a check or radio item and `Clicked` for any other, then `Triggered`.
/// A separator, a disabled item, a title, or an item that opens a submenu is not chosen.
///
/// # Arguments
///
/// * `cache` - The cache holding the item.
/// * `ctx` - Queues the events.
/// * `item` - The item's ID.
///
/// # Returns
///
/// `true` if the item was chosen.
pub(crate) fn choose_item(cache: &mut WidgetCache, ctx: &mut EventCtx, item: WidgetId) -> bool {
    let Some(widget) = cache.get_as::<MenuItem>(item) else {
        return false;
    };

    if !widget.is_selectable() {
        return false;
    }

    let action = widget.get_action_name();
    let checked = widget.is_checked();

    match widget.kind() {
        MenuItemKind::Normal => ctx.emit(Event::Clicked {
            id: item,
            button: MouseButton::Left,
            count: 1,
        }),
        MenuItemKind::Check => {
            set_item_checked(cache, item, !checked);
            ctx.emit(Event::Toggled {
                id: item,
                checked: !checked,
            });
        }
        MenuItemKind::Radio => {
            for other in radio_run(cache, item) {
                set_item_checked(cache, other, other == item);
            }

            ctx.emit(Event::Toggled {
                id: item,
                checked: true,
            });
        }
        MenuItemKind::Separator | MenuItemKind::Submenu | MenuItemKind::Title => return false,
    }

    ctx.emit(Event::Triggered { id: item, action });
    cache.close_popups();

    true
}

/// Checks or unchecks a menu item.
///
/// # Arguments
///
/// * `cache` - The cache holding the item.
/// * `item` - The item's ID.
/// * `checked` - The new state.
fn set_item_checked(cache: &mut WidgetCache, item: WidgetId, checked: bool) {
    if let Some(widget) = cache.get_as_mut::<MenuItem>(item) {
        widget.set_checked(checked);
    }
}

/// Returns the radio items that form one group with a radio item: the unbroken run of radio
/// items around it in its menu, from top to bottom.  A separator or any other kind of item ends
/// the run.
///
/// # Arguments
///
/// * `cache` - The cache holding the item.
/// * `item` - A radio item's ID.
///
/// # Returns
///
/// The IDs of the run, including `item`; only `item` if it has no menu.
fn radio_run(cache: &WidgetCache, item: WidgetId) -> Vec<WidgetId> {
    let Some(parent) = cache.get(item).map(|w| w.get_parent()) else {
        return vec![item];
    };

    // Top to bottom: parts are listed in the order they were added, not the order shown.
    let mut items: Vec<(i32, WidgetId, MenuItemKind)> = cache
        .children_of(parent)
        .iter()
        .filter_map(|&id| {
            cache
                .get_as::<MenuItem>(id)
                .map(|w| (w.get_origin().y, id, w.kind()))
        })
        .collect();

    items.sort_by_key(|(y, id, _)| (*y, *id));

    let Some(position) = items.iter().position(|(_, id, _)| *id == item) else {
        return vec![item];
    };
    let is_radio = |index: usize| items[index].2 == MenuItemKind::Radio;
    let mut first = position;
    let mut last = position;

    while first > 0 && is_radio(first - 1) {
        first -= 1;
    }

    while last + 1 < items.len() && is_radio(last + 1) {
        last += 1;
    }

    items[first..=last].iter().map(|(_, id, _)| *id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_formatted_with_modifiers_first() {
        assert_eq!(
            shortcut_label(&Shortcut::new(Key::Char('s'), Modifiers::CTRL)),
            "Ctrl+S"
        );
        assert_eq!(
            shortcut_label(&Shortcut::new(
                Key::F(5),
                Modifiers::CTRL | Modifiers::SHIFT
            )),
            "Ctrl+Shift+F5"
        );
        assert_eq!(
            shortcut_label(&Shortcut::new(Key::Char('q'), Modifiers::GUI)),
            "Cmd+Q"
        );
        assert_eq!(
            shortcut_label(&Shortcut::new(Key::Delete, Modifiers::empty())),
            "Delete"
        );
        assert_eq!(
            shortcut_label(&Shortcut::new(Key::Insert, Modifiers::SHIFT)),
            "Shift+Insert"
        );
    }

    #[test]
    fn command_labels_follow_the_active_bindings() {
        assert_eq!(
            command_label(&KeyBindings::pc(), EditCommand::Paste),
            "Ctrl+V"
        );
        assert_eq!(
            command_label(&KeyBindings::mac(), EditCommand::Paste),
            "Cmd+V"
        );
        assert_eq!(
            command_label(&KeyBindings::mac(), EditCommand::Redo),
            "Shift+Cmd+Z"
        );
        assert_eq!(
            command_label(&KeyBindings::pc(), EditCommand::DeleteToLineStart),
            ""
        );
        assert_eq!(
            command_label(
                &KeyBindings::pc().with(Key::F(2), Modifiers::empty(), EditCommand::Cut),
                EditCommand::Cut
            ),
            "Ctrl+X"
        );
    }

    #[test]
    fn the_estimated_width_ignores_the_mnemonic_marker() {
        let font = Font::default();

        assert_eq!(text_width(&font, "_Save"), text_width(&font, "Save"));
        assert!(text_width(&font, "Save as") > text_width(&font, "Save"));
        assert_eq!(text_width(&font, ""), 0);
    }
}
