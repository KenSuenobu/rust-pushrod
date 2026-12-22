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

//! # The menu editor
//!
//! A menu is a resource: a **menu bar** (each top-level submenu is one of its menus) or a
//! **context menu**, holding commands, separators, and submenus.  A command has a label (a `_`
//! before a letter marks its mnemonic), the name of the action it triggers, an optional
//! shortcut, and may be a check item.  Opening a menu from the project drawer shows it in the
//! editor pane, in place of the Designer and Code tabs:
//!
//! ```text
//!   Panel (the page; hidden until a menu is opened)
//!    ├── item        Button      Item       adds a command after the selected item
//!    ├── separator   Button      Separator  adds a separator after the selected item
//!    ├── submenu     Button      Submenu    adds a submenu after the selected item
//!    ├── delete      Button      Delete     deletes the selected item (and a submenu's items)
//!    ├── table       TableView   Item | Key | Action | Shortcut | Check, one row per item,
//!    │                           nested items indented under their submenu
//!    └── side        Panel
//!         ├── kind               Menu bar or Context menu; a click switches
//!         ├── Label, Action, Shortcut   fields; Return keeps the change
//!         ├── Check item, Checked, Enabled   check boxes
//!         ├── Up, Down, Indent, Outdent      move the selected item
//!         └── preview            the menu as it will appear: a live menu bar, or a context
//!                                menu that opens on a right-click
//! ```
//!
//! **Indent** moves an item into the submenu just above it, at its end; **Outdent** moves it
//! out of its submenu, just after it.  Every change is one step on the undo stack.
//!
//! ```mermaid
//! flowchart LR
//!     open[Open a menu] --> table[Table of items]
//!     table -->|Item, Separator, Submenu| add[Added after the selection]
//!     table -->|select| side[Label, Action, Shortcut, Check, Enabled]
//!     side -->|Return or a click| edit[One undoable change]
//!     table -->|Up, Down, Indent, Outdent| edit
//!     add --> edit
//!     edit --> preview[Preview: the menu as it will appear]
//! ```
//!
//! At run time a program loads the menu by its ID and builds it with
//! [`pushrod_widgets::menu::menu_bar_from_resource`] or
//! [`pushrod_widgets::menu::menu_from_resource`]; [`pushrod_widgets::menu::bind_menu_actions`]
//! binds each item to the action its action name names.

use pushrod::cache::WidgetCache;
use pushrod::engine::{Engine, Ui};
use pushrod::form::{FormFile, MAX_MENU_DEPTH, MenuItem, MenuKind, MenuResource};
use pushrod::paint::{self, TextJustify};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::menu::{
    BAR_HEIGHT, ContextMenus, Menu, MenuBar, MenuItem as MenuItemWidget, MenuItemKind,
    menu_bar_from_resource, menu_from_resource,
};
use pushrod_widgets::panel::Panel;
use pushrod_widgets::table_view::{TableColumn, TableModel, TableView, VecTable};
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

use crate::app::{self, ChassisState};
use crate::commands::CommandHost;
use crate::editors::page::{
    self, BACKDROP_COLOR, BAR_H, HEADER_H, INSET, LABEL_H, MAX_VISIBLE_ROWS, ROW_H, SIDE_W,
};
use crate::editors::table;
use crate::project::resources::{self, ResourceError, ResourceKind};
use crate::resource_commands;

/// Where an item is in a menu: its index among the top-level items, then its index in each
/// submenu down to it.  `[1, 0]` is the first item of the second top-level item's submenu.
pub type ItemPath = Vec<usize>;

/// The label a new command starts with.
pub const NEW_ITEM_LABEL: &str = "New item";

/// The action name a new command starts with.
pub const NEW_ITEM_ACTION: &str = "new_item";

/// The label a new submenu starts with.
pub const NEW_SUBMENU_LABEL: &str = "New menu";

/// What the Item column shows for a separator.
pub const SEPARATOR_LABEL: &str = "(separator)";

/// What the Action column shows for a submenu.
pub const SUBMENU_LABEL: &str = "(submenu)";

/// What the Check column shows for a check item that starts checked.
pub const CHECKED_LABEL: &str = "Checked";

/// What the Check column shows for a check item that starts unchecked.
pub const UNCHECKED_LABEL: &str = "Unchecked";

/// What a nested item's label is indented by, per level.
pub const INDENT: &str = "    ";

/// The width of the Item column, in pixels.
const ITEM_W: u32 = 150;

/// The width of the Key (mnemonic) column, in pixels.
const KEY_W: u32 = 36;

/// The width of the Action column, in pixels.
const ACTION_W: u32 = 110;

/// The width of the Shortcut column, in pixels.
const SHORTCUT_W: u32 = 76;

/// The width of the Check column, in pixels.
const CHECK_W: u32 = 70;

/// The width of the labels in the side pane, in pixels.
const LABEL_W: u32 = 64;

/// The distance between the side pane's rows, in pixels.
const ROW_STEP: i32 = BAR_H as i32 + INSET;

/// The height of the preview, in pixels: the menu bar and a line of help under it.
const PREVIEW_BOX_H: u32 = BAR_HEIGHT + INSET as u32 + LABEL_H + INSET as u32;

/// What kind of item a row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// A command: it triggers an action.
    Command,
    /// A divider line.
    Separator,
    /// An item that opens a submenu.
    Submenu,
}

/// One item of a menu, as a row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRow {
    /// Where the item is.
    pub path: ItemPath,
    /// What the item is.
    pub kind: ItemKind,
    /// The label, with its `_` mnemonic marker; empty for a separator.
    pub label: String,
    /// The action name; empty for a separator or a submenu.
    pub action: String,
    /// The shortcut, such as `Ctrl+S`; empty for none.
    pub shortcut: String,
    /// For a check item, whether it starts checked; `None` for every other item.
    pub check: Option<bool>,
    /// Whether the item can be chosen.
    pub enabled: bool,
}

impl MenuRow {
    /// Returns how deep the item is nested: 0 for a top-level item.
    ///
    /// # Returns
    ///
    /// The depth.
    pub fn depth(&self) -> usize {
        self.path.len().saturating_sub(1)
    }

    /// Returns the row's cells, in column order.
    ///
    /// # Returns
    ///
    /// The label indented by its depth (or [`SEPARATOR_LABEL`]), the mnemonic key, the action
    /// (or [`SUBMENU_LABEL`]), the shortcut, and the check state.
    pub fn cells(&self) -> Vec<String> {
        let label = match self.kind {
            ItemKind::Separator => SEPARATOR_LABEL.to_string(),
            _ => self.label.clone(),
        };
        let action = match self.kind {
            ItemKind::Submenu => SUBMENU_LABEL.to_string(),
            _ => self.action.clone(),
        };
        let check = match self.check {
            Some(true) => CHECKED_LABEL,
            Some(false) => UNCHECKED_LABEL,
            None => "",
        };

        vec![
            format!("{}{label}", INDENT.repeat(self.depth())),
            mnemonic(&self.label).map_or_else(String::new, |key| key.to_uppercase().to_string()),
            action,
            self.shortcut.clone(),
            check.to_string(),
        ]
    }
}

/// Returns a label's mnemonic: the letter after its `_` marker.
///
/// # Arguments
///
/// * `label` - The label, such as `_Save`.
///
/// # Returns
///
/// The lowercased letter, or `None` when the label has no marker.
pub fn mnemonic(label: &str) -> Option<char> {
    paint::mnemonic_of(label)
}

/// Returns a menu kind in words, as the side pane's kind button shows it.
///
/// # Arguments
///
/// * `kind` - The kind.
///
/// # Returns
///
/// `Menu bar` or `Context menu`.
pub fn kind_label(kind: MenuKind) -> &'static str {
    match kind {
        MenuKind::Context => "Context menu",
        _ => "Menu bar",
    }
}

/// Returns a menu of the resource file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `menu` - The menu's name.
///
/// # Returns
///
/// The menu, or `None` if there is none of that name.
pub fn menu<'a>(file: &'a FormFile, menu: &str) -> Option<&'a MenuResource> {
    file.resources.menus.by_name(menu).map(|e| &e.value)
}

/// Returns a menu of the resource file to change.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
///
/// # Returns
///
/// The menu.
///
/// # Errors
///
/// A [`ResourceError`] if there is no menu of that name.
fn menu_mut<'a>(file: &'a mut FormFile, name: &str) -> Result<&'a mut MenuResource, ResourceError> {
    let id = resources::id_of(file, ResourceKind::Menus, name)
        .ok_or_else(|| ResourceError(format!("There is no menu named {name}")))?;

    file.resources
        .menus
        .get_mut(id)
        .ok_or_else(|| ResourceError(format!("There is no menu named {name}")))
}

/// Adds the rows of a list of items, and of every submenu in it, depth first.
///
/// # Arguments
///
/// * `items` - The items.
/// * `parent` - The path of the submenu holding them; empty for the top level.
/// * `out` - The rows so far.
fn push_rows(items: &[MenuItem], parent: &[usize], out: &mut Vec<MenuRow>) {
    for (index, item) in items.iter().enumerate() {
        let mut path = parent.to_vec();

        path.push(index);

        let row = match item {
            MenuItem::Command {
                label,
                action,
                shortcut,
                enabled,
                checkable,
                checked,
                ..
            } => MenuRow {
                path: path.clone(),
                kind: ItemKind::Command,
                label: label.clone(),
                action: action.clone(),
                shortcut: shortcut.clone().unwrap_or_default(),
                check: checkable.then_some(*checked),
                enabled: *enabled,
            },
            MenuItem::Submenu { label, .. } => MenuRow {
                path: path.clone(),
                kind: ItemKind::Submenu,
                label: label.clone(),
                action: String::new(),
                shortcut: String::new(),
                check: None,
                enabled: true,
            },
            _ => MenuRow {
                path: path.clone(),
                kind: ItemKind::Separator,
                label: String::new(),
                action: String::new(),
                shortcut: String::new(),
                check: None,
                enabled: true,
            },
        };

        out.push(row);

        if let MenuItem::Submenu { items, .. } = item {
            push_rows(items, &path, out);
        }
    }
}

/// Returns a menu's items as the table shows them: every item, each submenu's items under it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
///
/// # Returns
///
/// One row per item, top to bottom; empty if there is no such menu.
pub fn rows(file: &FormFile, name: &str) -> Vec<MenuRow> {
    let mut out = Vec::new();

    if let Some(menu) = menu(file, name) {
        push_rows(&menu.items, &[], &mut out);
    }

    out
}

/// Returns the list of items a path's item is in.
///
/// # Arguments
///
/// * `items` - The menu's top-level items.
/// * `parent` - The path of the submenu; empty for the top level.
///
/// # Returns
///
/// The submenu's items, or `None` if the path does not lead to a submenu.
fn list_mut<'a>(items: &'a mut Vec<MenuItem>, parent: &[usize]) -> Option<&'a mut Vec<MenuItem>> {
    let Some((&first, rest)) = parent.split_first() else {
        return Some(items);
    };

    match items.get_mut(first)? {
        MenuItem::Submenu { items, .. } => list_mut(items, rest),
        _ => None,
    }
}

/// Returns the item at a path.
///
/// # Arguments
///
/// * `items` - The menu's top-level items.
/// * `path` - The item's path.
///
/// # Returns
///
/// The item, or `None` if there is none there.
fn item_mut<'a>(items: &'a mut Vec<MenuItem>, path: &[usize]) -> Option<&'a mut MenuItem> {
    let (&last, parent) = path.split_last()?;

    list_mut(items, parent)?.get_mut(last)
}

/// Returns the item at a path of a menu.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
///
/// # Returns
///
/// The item, or `None` if there is no such menu or item.
pub fn item<'a>(file: &'a FormFile, name: &str, path: &[usize]) -> Option<&'a MenuItem> {
    let (&last, parent) = path.split_last()?;
    let mut items = &menu(file, name)?.items;

    for &index in parent {
        match items.get(index)? {
            MenuItem::Submenu { items: inner, .. } => items = inner,
            _ => return None,
        }
    }

    items.get(last)
}

/// Returns how many levels of items a list nests (a flat list is 1, an empty one 0).
///
/// # Arguments
///
/// * `items` - The items.
///
/// # Returns
///
/// The depth.
fn depth_of(items: &[MenuItem]) -> usize {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Submenu { items, .. } => 1 + depth_of(items),
            _ => 1,
        })
        .max()
        .unwrap_or(0)
}

/// Refuses a menu that nests deeper than the resource file allows.
///
/// # Arguments
///
/// * `menu` - The menu after a change.
///
/// # Returns
///
/// `Ok(())` when it nests no deeper than [`MAX_MENU_DEPTH`] levels.
///
/// # Errors
///
/// A [`ResourceError`] saying how deep menus may nest.
fn check_depth(menu: &MenuResource) -> Result<(), ResourceError> {
    if depth_of(&menu.items) > MAX_MENU_DEPTH {
        return Err(ResourceError(format!(
            "Menus nest at most {MAX_MENU_DEPTH} levels"
        )));
    }

    Ok(())
}

/// Builds a new command: [`NEW_ITEM_LABEL`] triggering [`NEW_ITEM_ACTION`].
///
/// # Returns
///
/// The command.
pub fn new_command() -> MenuItem {
    MenuItem::command(NEW_ITEM_LABEL, NEW_ITEM_ACTION)
}

/// Builds a new, empty submenu labelled [`NEW_SUBMENU_LABEL`].
///
/// # Returns
///
/// The submenu.
pub fn new_submenu() -> MenuItem {
    MenuItem::submenu(NEW_SUBMENU_LABEL, Vec::new())
}

/// Adds an item to a menu: just after the item at `after`, in the same list, or at the end of
/// the top level when nothing is selected.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `after` - The selected item's path; `None` to add at the end.
/// * `new` - The item.
///
/// # Returns
///
/// The new item's path.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such menu or selected item.
pub fn insert(
    file: &mut FormFile,
    name: &str,
    after: Option<&[usize]>,
    new: MenuItem,
) -> Result<ItemPath, ResourceError> {
    let menu = menu_mut(file, name)?;
    let (parent, index) = match after.and_then(<[usize]>::split_last) {
        Some((&last, parent)) => (parent.to_vec(), last + 1),
        None => (Vec::new(), menu.items.len()),
    };
    let list = list_mut(&mut menu.items, &parent)
        .filter(|list| index <= list.len())
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;

    list.insert(index, new);

    let mut path = parent;

    path.push(index);
    Ok(path)
}

/// Deletes an item from a menu; a submenu goes with its items.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
///
/// # Returns
///
/// `Ok(())` once deleted.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such menu or item.
pub fn delete(file: &mut FormFile, name: &str, path: &[usize]) -> Result<(), ResourceError> {
    let menu = menu_mut(file, name)?;
    let (&last, parent) = path
        .split_last()
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let list = list_mut(&mut menu.items, parent)
        .filter(|list| last < list.len())
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;

    list.remove(last);
    Ok(())
}

/// Moves an item one place up or down among the items of its list.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `up` - `true` to move it up, `false` down.
///
/// # Returns
///
/// The item's new path.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, or it is already first (up) or last (down).
pub fn move_item(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    up: bool,
) -> Result<ItemPath, ResourceError> {
    let menu = menu_mut(file, name)?;
    let (&last, parent) = path
        .split_last()
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let list = list_mut(&mut menu.items, parent)
        .filter(|list| last < list.len())
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let to = if up {
        last.checked_sub(1)
            .ok_or_else(|| ResourceError("The item is already first".to_string()))?
    } else {
        Some(last + 1)
            .filter(|&to| to < list.len())
            .ok_or_else(|| ResourceError("The item is already last".to_string()))?
    };

    list.swap(last, to);

    let mut moved = parent.to_vec();

    moved.push(to);
    Ok(moved)
}

/// Moves an item into the submenu just above it, as that submenu's last item.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
///
/// # Returns
///
/// The item's new path.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, the item above it is not a submenu, or the
/// menu would nest too deeply.
pub fn indent(file: &mut FormFile, name: &str, path: &[usize]) -> Result<ItemPath, ResourceError> {
    let menu = menu_mut(file, name)?;
    let mut changed = menu.clone();
    let (&last, parent) = path
        .split_last()
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let list = list_mut(&mut changed.items, parent)
        .filter(|list| last < list.len())
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let above = last
        .checked_sub(1)
        .filter(|&above| matches!(list[above], MenuItem::Submenu { .. }))
        .ok_or_else(|| {
            ResourceError("Only an item just under a submenu can move into it".to_string())
        })?;
    let moved = list.remove(last);
    let MenuItem::Submenu { items, .. } = &mut list[above] else {
        return Err(ResourceError("There is no such item".to_string()));
    };

    items.push(moved);

    let mut new_path = parent.to_vec();

    new_path.push(above);
    new_path.push(items.len() - 1);
    check_depth(&changed)?;
    *menu = changed;
    Ok(new_path)
}

/// Moves an item out of its submenu, to just after the submenu.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
///
/// # Returns
///
/// The item's new path.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, or it is a top-level item.
pub fn outdent(file: &mut FormFile, name: &str, path: &[usize]) -> Result<ItemPath, ResourceError> {
    let menu = menu_mut(file, name)?;
    let (&last, parent) = path
        .split_last()
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let Some((&submenu, outer)) = parent.split_last() else {
        return Err(ResourceError("The item is already at the top".to_string()));
    };
    let list = list_mut(&mut menu.items, parent)
        .filter(|list| last < list.len())
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;
    let moved = list.remove(last);
    let outer_list = list_mut(&mut menu.items, outer)
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;

    outer_list.insert(submenu + 1, moved);

    let mut new_path = outer.to_vec();

    new_path.push(submenu + 1);
    Ok(new_path)
}

/// Changes an item of a menu.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `change` - Changes the item; returns why it cannot, for an item it does not apply to.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such menu or item, or `change` refuses.
fn change_item(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    change: impl FnOnce(&mut MenuItem) -> Result<(), ResourceError>,
) -> Result<(), ResourceError> {
    let menu = menu_mut(file, name)?;
    let item = item_mut(&mut menu.items, path)
        .ok_or_else(|| ResourceError("There is no such item".to_string()))?;

    change(item)
}

/// Builds the refusal for a property a separator does not have.
///
/// # Arguments
///
/// * `what` - The property, such as `label`.
///
/// # Returns
///
/// The error, as an `Err`.
fn not_for_this<T>(what: &str) -> Result<T, ResourceError> {
    Err(ResourceError(format!("This item has no {what}")))
}

/// Changes a command's or submenu's label.  A `_` before a letter marks its mnemonic.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `label` - The new label.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, it is a separator, or the label is empty.
pub fn set_label(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    label: &str,
) -> Result<(), ResourceError> {
    if label.trim().is_empty() {
        return Err(ResourceError("A menu item needs a label".to_string()));
    }

    change_item(file, name, path, |item| match item {
        MenuItem::Command { label: l, .. } | MenuItem::Submenu { label: l, .. } => {
            *l = label.to_string();
            Ok(())
        }
        _ => not_for_this("label"),
    })
}

/// Checks an action name: empty, or without spaces.
///
/// # Arguments
///
/// * `action` - The action name.
///
/// # Returns
///
/// `Ok(())` when it can be used.
///
/// # Errors
///
/// A [`ResourceError`] for a name with spaces.
pub fn validate_action(action: &str) -> Result<(), ResourceError> {
    if action.chars().any(char::is_whitespace) {
        return Err(ResourceError(format!(
            "`{action}` is not an action name: use no spaces, such as save_as"
        )));
    }

    Ok(())
}

/// Changes the name of the action a command triggers.  At run time the item is bound to the
/// registered action of that name.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `action` - The action name, such as `save`; spaces around it are dropped.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, it is not a command, or the name has spaces
/// ([`validate_action`]).
pub fn set_action(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    action: &str,
) -> Result<(), ResourceError> {
    let action = action.trim();

    validate_action(action)?;
    change_item(file, name, path, |item| match item {
        MenuItem::Command { action: a, .. } => {
            *a = action.to_string();
            Ok(())
        }
        _ => not_for_this("action"),
    })
}

/// Changes a command's shortcut text.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `shortcut` - The shortcut, such as `Ctrl+S`; empty (or only spaces) for none.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, or it is not a command.
pub fn set_shortcut(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    shortcut: &str,
) -> Result<(), ResourceError> {
    let shortcut = shortcut.trim();

    change_item(file, name, path, |item| match item {
        MenuItem::Command { shortcut: s, .. } => {
            *s = (!shortcut.is_empty()).then(|| shortcut.to_string());
            Ok(())
        }
        _ => not_for_this("shortcut"),
    })
}

/// Makes a command a check item, or an ordinary command again (which also clears its check).
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `on` - Whether it is a check item.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, or it is not a command.
pub fn set_checkable(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    on: bool,
) -> Result<(), ResourceError> {
    change_item(file, name, path, |item| match item {
        MenuItem::Command {
            checkable, checked, ..
        } => {
            *checkable = on;
            *checked &= on;
            Ok(())
        }
        _ => not_for_this("check mark"),
    })
}

/// Sets whether a check item starts checked.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `on` - Whether it starts checked.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, or it is not a check item.
pub fn set_checked(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    on: bool,
) -> Result<(), ResourceError> {
    change_item(file, name, path, |item| match item {
        MenuItem::Command {
            checkable: true,
            checked,
            ..
        } => {
            *checked = on;
            Ok(())
        }
        _ => Err(ResourceError(
            "Only a check item starts checked: make it a check item first".to_string(),
        )),
    })
}

/// Sets whether a command can be chosen.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
/// * `path` - The item's path.
/// * `on` - Whether it can be chosen.
///
/// # Returns
///
/// `Ok(())` once changed.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such item, or it is not a command.
pub fn set_enabled(
    file: &mut FormFile,
    name: &str,
    path: &[usize],
    on: bool,
) -> Result<(), ResourceError> {
    change_item(file, name, path, |item| match item {
        MenuItem::Command { enabled, .. } => {
            *enabled = on;
            Ok(())
        }
        _ => not_for_this("enabled state"),
    })
}

/// Switches a menu between a menu bar and a context menu.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The menu's name.
///
/// # Returns
///
/// The menu's new kind.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such menu.
pub fn toggle_kind(file: &mut FormFile, name: &str) -> Result<MenuKind, ResourceError> {
    let menu = menu_mut(file, name)?;

    menu.kind = match menu.kind {
        MenuKind::Context => MenuKind::Bar,
        _ => MenuKind::Context,
    };
    Ok(menu.kind)
}

/// How an item looks in a menu, to tell whether the preview still matches the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Look {
    /// The item's kind.
    kind: MenuItemKind,
    /// The label; empty for a separator.
    text: String,
    /// The shortcut text; empty for none.
    shortcut: String,
    /// Whether the check mark shows.
    checked: bool,
    /// Whether the item can be chosen.
    enabled: bool,
    /// The submenu's items.
    items: Vec<Look>,
}

/// Returns how resource items look in a menu.
///
/// # Arguments
///
/// * `items` - The items.
///
/// # Returns
///
/// One look per item.
fn looks_of_items(items: &[MenuItem]) -> Vec<Look> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Command {
                label,
                shortcut,
                enabled,
                checkable,
                checked,
                ..
            } => Look {
                kind: if *checkable {
                    MenuItemKind::Check
                } else {
                    MenuItemKind::Normal
                },
                text: label.clone(),
                shortcut: shortcut.clone().unwrap_or_default(),
                checked: *checkable && *checked,
                enabled: *enabled,
                items: Vec::new(),
            },
            MenuItem::Submenu { label, items, .. } => Look {
                kind: MenuItemKind::Submenu,
                text: label.clone(),
                shortcut: String::new(),
                checked: false,
                enabled: true,
                items: looks_of_items(items),
            },
            _ => separator_look(),
        })
        .collect()
}

/// Returns how a separator looks: whatever its widget holds, every separator looks the same.
///
/// # Returns
///
/// The look.
fn separator_look() -> Look {
    Look {
        kind: MenuItemKind::Separator,
        text: String::new(),
        shortcut: String::new(),
        checked: false,
        enabled: true,
        items: Vec::new(),
    }
}

/// Returns how the items of a menu widget look.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `menu` - The menu widget.
///
/// # Returns
///
/// One look per item.
fn looks_of_menu(cache: &WidgetCache, menu: WidgetId) -> Vec<Look> {
    let items = cache
        .get_as::<Menu>(menu)
        .map(Menu::items)
        .unwrap_or_default();

    items
        .into_iter()
        .filter_map(|id| cache.get_as::<MenuItemWidget>(id))
        .map(|item| match item.kind() {
            MenuItemKind::Separator => separator_look(),
            kind => Look {
                kind,
                text: item.get_text(),
                shortcut: item.get_shortcut_text(),
                checked: item.is_checked(),
                enabled: item.is_enabled(),
                items: item
                    .submenu_id()
                    .map(|submenu| looks_of_menu(cache, submenu))
                    .unwrap_or_default(),
            },
        })
        .collect()
}

/// Returns how a menu bar resource looks: each top-level submenu's title and items.
///
/// # Arguments
///
/// * `menu` - The menu resource.
///
/// # Returns
///
/// One title and its items per menu of the bar.
fn bar_looks_of_resource(menu: &MenuResource) -> Vec<(String, Vec<Look>)> {
    menu.items
        .iter()
        .filter_map(|item| match item {
            MenuItem::Submenu { label, items, .. } => Some((label.clone(), looks_of_items(items))),
            _ => None,
        })
        .collect()
}

/// Returns how a menu bar widget looks: each menu's title and items.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `bar` - The menu bar.
///
/// # Returns
///
/// One title and its items per menu of the bar.
fn bar_looks_of_widget(cache: &WidgetCache, bar: WidgetId) -> Vec<(String, Vec<Look>)> {
    cache
        .get_as::<MenuBar>(bar)
        .map(MenuBar::menus)
        .unwrap_or_default()
        .into_iter()
        .map(|menu| {
            let title = cache
                .get_as::<Menu>(menu)
                .map(|m| m.title().to_string())
                .unwrap_or_default();

            (title, looks_of_menu(cache, menu))
        })
        .collect()
}

/// The editor's model: whether it is open, the menu it shows, and the selected item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenusEditor {
    /// The editor is shown in place of the Designer and Code tabs.
    pub open: bool,
    /// The menu being edited; when it is renamed or deleted, the menu selected in the drawer.
    pub menu: Option<String>,
    /// The selected item; `None` when none is.
    pub selected: Option<ItemPath>,
}

/// The IDs of the editor's widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenusEditorIds {
    /// The page, a child of the editor pane.
    pub root: WidgetId,
    /// The Item button.
    pub add_item: WidgetId,
    /// The Separator button.
    pub add_separator: WidgetId,
    /// The Submenu button.
    pub add_submenu: WidgetId,
    /// The Delete button.
    pub delete: WidgetId,
    /// The table of items.
    pub table: WidgetId,
    /// The side pane.
    pub side: WidgetId,
    /// The button naming the menu's kind; a click switches it.
    pub kind: WidgetId,
    /// The Label field.
    pub label: WidgetId,
    /// The Action field.
    pub action: WidgetId,
    /// The Shortcut field.
    pub shortcut: WidgetId,
    /// The Check item check box.
    pub checkable: WidgetId,
    /// The Checked check box.
    pub checked: WidgetId,
    /// The Enabled check box.
    pub enabled: WidgetId,
    /// The Up button.
    pub up: WidgetId,
    /// The Down button.
    pub down: WidgetId,
    /// The Indent button.
    pub indent: WidgetId,
    /// The Outdent button.
    pub outdent: WidgetId,
    /// The preview: a live menu bar, or the place to right-click for a context menu.
    pub preview: WidgetId,
    /// The line of help in the preview.
    pub preview_hint: WidgetId,
}

/// Adds the editor's page to the editor pane, hidden.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `pane` - The editor pane.
///
/// # Returns
///
/// The editor's widget IDs.
pub fn build<S: 'static>(engine: &mut Engine<S>, pane: WidgetId) -> MenusEditorIds {
    let (root, buttons) =
        page::build_page(engine, pane, &["Item", "Separator", "Submenu", "Delete"]);
    let table = TableView::new(VecTable::new(Vec::<[String; 5]>::new()))
        .row_height(ROW_H)
        .header_height(HEADER_H)
        .max_visible_rows(MAX_VISIBLE_ROWS)
        .column(TableColumn::new("Item", ITEM_W).sortable(false))
        .column(TableColumn::new("Key", KEY_W).sortable(false))
        .column(TableColumn::new("Action", ACTION_W).sortable(false))
        .column(TableColumn::new("Shortcut", SHORTCUT_W).sortable(false))
        .column(TableColumn::new("Check", CHECK_W).sortable(false));
    let table = engine.add_child_widget(root, table);
    let side = page::build_side(engine, root);
    let field_x = LABEL_W as i32 + INSET;
    let field_w = SIDE_W - field_x as u32;
    let half_w = (SIDE_W - INSET as u32) / 2;
    let label = |text: &str, y: i32| {
        Text::new(text)
            .size(LABEL_W, BAR_H)
            .at(0, y)
            .justify(TextJustify::Left)
    };
    let button = |text: &str, x: i32, y: i32, w: u32| {
        Button::new(text).without_mnemonic().size(w, BAR_H).at(x, y)
    };
    let field = |hint: &str, y: i32| {
        TextField::new()
            .placeholder(hint)
            .size(field_w, BAR_H)
            .at(field_x, y)
    };

    engine.add_child_widget(side, label("Menu", 0));

    let kind =
        engine.add_child_widget(side, button(kind_label(MenuKind::Bar), field_x, 0, field_w));

    engine.add_child_widget(side, label("Label", ROW_STEP));

    let label_field = engine.add_child_widget(side, field("_Save", ROW_STEP));

    engine.add_child_widget(side, label("Action", 2 * ROW_STEP));

    let action = engine.add_child_widget(side, field("save", 2 * ROW_STEP));

    engine.add_child_widget(side, label("Shortcut", 3 * ROW_STEP));

    let shortcut = engine.add_child_widget(side, field("Ctrl+S", 3 * ROW_STEP));
    let check = |text: &str, y: i32| CheckBox::new(text).size(SIDE_W, BAR_H).at(0, y);
    let checkable = engine.add_child_widget(side, check("Check item", 4 * ROW_STEP));
    let checked = engine.add_child_widget(side, check("Checked", 5 * ROW_STEP));
    let enabled = engine.add_child_widget(side, check("Enabled", 6 * ROW_STEP));
    let right = half_w as i32 + INSET;
    let up = engine.add_child_widget(side, button("Up", 0, 7 * ROW_STEP, half_w));
    let down = engine.add_child_widget(side, button("Down", right, 7 * ROW_STEP, half_w));
    let indent = engine.add_child_widget(side, button("Indent", 0, 8 * ROW_STEP, half_w));
    let outdent = engine.add_child_widget(side, button("Outdent", right, 8 * ROW_STEP, half_w));
    let preview_y = 9 * ROW_STEP + INSET;

    engine.add_child_widget(
        side,
        Text::new("Preview")
            .size(SIDE_W, LABEL_H)
            .at(0, preview_y)
            .justify(TextJustify::Left),
    );

    let mut preview = Panel::new()
        .size(SIDE_W, PREVIEW_BOX_H)
        .at(0, preview_y + LABEL_H as i32 + INSET);

    preview.set_color(BACKDROP_COLOR);

    let preview = engine.add_child_widget(side, preview);
    let preview_hint = engine.add_child_widget(
        preview,
        Text::new("")
            .size(SIDE_W - 2 * INSET as u32, LABEL_H)
            .at(INSET, BAR_HEIGHT as i32 + INSET)
            .justify(TextJustify::Left),
    );

    MenusEditorIds {
        root,
        add_item: buttons[0],
        add_separator: buttons[1],
        add_submenu: buttons[2],
        delete: buttons[3],
        table,
        side,
        kind,
        label: label_field,
        action,
        shortcut,
        checkable,
        checked,
        enabled,
        up,
        down,
        indent,
        outdent,
        preview,
        preview_hint,
    }
}

/// Returns the menu the editor shows: the one it was opened on, or (once that one is renamed
/// or deleted) the menu selected in the project drawer.
///
/// # Arguments
///
/// * `editor` - The editor's model.
/// * `file` - The resource file.
/// * `drawer` - The drawer's selection.
///
/// # Returns
///
/// The menu's name, or `None` when there is no menu to show.
pub fn current_menu(
    editor: &MenusEditor,
    file: &FormFile,
    drawer: Option<&(ResourceKind, String)>,
) -> Option<String> {
    let exists = |name: &str| menu(file, name).is_some();

    editor
        .menu
        .clone()
        .filter(|name| exists(name))
        .or_else(|| match drawer {
            Some((ResourceKind::Menus, name)) if exists(name) => Some(name.clone()),
            _ => None,
        })
}

/// Returns the menu the editor shows, from the application state.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The menu's name, or `None`.
fn state_menu(state: &ChassisState) -> Option<String> {
    state
        .resources
        .as_ref()
        .and_then(|file| current_menu(&state.menus, file, state.drawer_selection.as_ref()))
}

/// Connects the editor's widgets to the application.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `ids` - The editor's widgets.
pub fn connect(engine: &mut Engine<ChassisState>, ids: MenusEditorIds) {
    let adders: [(WidgetId, Maker, &str); 3] = [
        (ids.add_item, new_command, "item"),
        (ids.add_separator, || MenuItem::Separator, "separator"),
        (ids.add_submenu, new_submenu, "submenu"),
    ];

    for (button, make, what) in adders {
        engine.on_click(button, move |state: &mut ChassisState, ui| {
            let after = state.menus.selected.clone();

            edit(state, ui, |file, name| {
                insert(file, name, after.as_deref(), make())
                    .map(|path| (format!("Add {what} to menu {name}"), Some(path)))
            });

            if what != "separator" {
                ui.widgets().set_focus(state.ids.menus.label);
            }
        });
    }

    engine.on_click(ids.delete, |state: &mut ChassisState, ui| {
        with_selected(state, ui, |file, name, path| {
            delete(file, name, path).map(|()| (format!("Delete item from menu {name}"), None))
        });
    });

    let movers: [(WidgetId, Mover, &str); 4] = [
        (ids.up, |f, n, p| move_item(f, n, p, true), "up"),
        (ids.down, |f, n, p| move_item(f, n, p, false), "down"),
        (ids.indent, indent, "into a submenu"),
        (ids.outdent, outdent, "out of its submenu"),
    ];

    for (button, mover, how) in movers {
        engine.on_click(button, move |state: &mut ChassisState, ui| {
            with_selected(state, ui, |file, name, path| {
                mover(file, name, path)
                    .map(|moved| (format!("Move item {how} in menu {name}"), Some(moved)))
            });
        });
    }

    engine.on_click(ids.kind, |state: &mut ChassisState, ui| {
        let keep = state.menus.selected.clone();

        edit(state, ui, |file, name| {
            toggle_kind(file, name).map(|kind| {
                (
                    format!("Make menu {name} a {}", kind_label(kind).to_lowercase()),
                    keep,
                )
            })
        });
    });

    let fields: [(WidgetId, Setter, &str); 3] = [
        (ids.label, set_label, "label"),
        (ids.action, set_action, "action"),
        (ids.shortcut, set_shortcut, "shortcut"),
    ];

    for (field, setter, what) in fields {
        engine.on_editing_finished(field, move |state: &mut ChassisState, ui| {
            let typed = ui
                .widgets()
                .get_as::<TextField>(field)
                .map(TextField::text)
                .unwrap_or_default();

            with_selected(state, ui, |file, name, path| {
                setter(file, name, path, &typed).map(|()| {
                    (
                        format!("Change the {what} of an item of menu {name}"),
                        Some(path.to_vec()),
                    )
                })
            });
        });
    }

    let checks: [(WidgetId, Switch, &str); 3] = [
        (ids.checkable, set_checkable, "check item"),
        (ids.checked, set_checked, "check mark"),
        (ids.enabled, set_enabled, "enabled state"),
    ];

    for (check, switch, what) in checks {
        engine.on_toggle(check, move |state: &mut ChassisState, ui, on| {
            with_selected(state, ui, |file, name, path| {
                switch(file, name, path, on).map(|()| {
                    (
                        format!("Change the {what} of an item of menu {name}"),
                        Some(path.to_vec()),
                    )
                })
            });
        });
    }

    engine.on_selection_change(ids.table, |state: &mut ChassisState, ui| {
        let row = table::selected_row(ui.widgets(), state.ids.menus.table);
        let path = state
            .resources
            .as_ref()
            .zip(state_menu(state))
            .and_then(|(file, name)| {
                row.and_then(|row| rows(file, &name).get(row).map(|r| r.path.clone()))
            });

        state.menus.selected = path;
        app::refresh(ui, state);
    });

    engine.on_context_menu(ids.preview, |state: &mut ChassisState, _ui, _at| {
        let file = state.resources.as_ref()?;
        let resource = menu(file, &state_menu(state)?)?;

        (resource.kind == MenuKind::Context && !resource.items.is_empty())
            .then(|| menu_from_resource("", resource))
    });
}

/// Makes a new item.
type Maker = fn() -> MenuItem;

/// Moves an item, returning its new path.
type Mover = fn(&mut FormFile, &str, &[usize]) -> Result<ItemPath, ResourceError>;

/// Sets a text property of an item.
type Setter = fn(&mut FormFile, &str, &[usize], &str) -> Result<(), ResourceError>;

/// Sets a flag of an item.
type Switch = fn(&mut FormFile, &str, &[usize], bool) -> Result<(), ResourceError>;

/// Changes the menu the editor shows, as one undoable change if anything changed.  A refused
/// change says why in the status bar.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `change` - Changes the resource file's menu by name, returning the change's description
///   and the item to select afterwards.
fn edit(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    change: impl FnOnce(&mut FormFile, &str) -> Result<(String, Option<ItemPath>), ResourceError>,
) {
    let Some(name) = state_menu(state) else {
        return;
    };
    let Some(mut file) = state.resources.clone() else {
        return;
    };

    match change(&mut file, &name) {
        Ok((description, select)) => {
            state.menus.menu = Some(name.clone());
            state.menus.selected = select;

            if Some(&file) != state.resources.as_ref() {
                resource_commands::push_edit(
                    state,
                    ui,
                    description,
                    file,
                    Some((ResourceKind::Menus, name)),
                );
            }

            app::refresh(ui, state);
        }
        Err(error) => {
            state.message = error.to_string();
            app::refresh_status(ui.widgets(), state);
        }
    }
}

/// Changes the selected item, as [`edit`] does; nothing happens when no item is selected.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The window.
/// * `change` - Changes the item at the path, returning the description and the item to select.
fn with_selected(
    state: &mut ChassisState,
    ui: &mut Ui<ChassisState>,
    change: impl FnOnce(
        &mut FormFile,
        &str,
        &[usize],
    ) -> Result<(String, Option<ItemPath>), ResourceError>,
) {
    let Some(path) = state.menus.selected.clone() else {
        return;
    };

    edit(state, ui, |file, name| change(file, name, &path));
}

/// Fills the table with rows, in order, keeping it as it is when it already shows them.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The table.
/// * `wanted` - The rows' cells.
fn sync_rows(cache: &mut WidgetCache, id: WidgetId, wanted: Vec<Vec<String>>) {
    let columns = wanted.first().map_or(0, Vec::len);

    if table::rows(cache, id, columns) == wanted && !wanted.is_empty() {
        return;
    }

    if let Some(view) = cache.get_as_mut::<TableView>(id) {
        if let Some(model) = view.model_mut::<VecTable>() {
            if model.row_count() == 0 && wanted.is_empty() {
                return;
            }

            model.reset(wanted);
            model.take_changes();
        }

        view.apply_change(pushrod_widgets::list_view::ModelChange::Reset);
    }
}

/// Sets a text field's text, unless it has the keyboard focus (the user is typing in it).
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The field.
/// * `text` - The text.
fn set_field(cache: &mut WidgetCache, id: WidgetId, text: &str) {
    if cache.focused() != Some(id)
        && let Some(field) = cache.get_as_mut::<TextField>(id)
        && field.text() != text
    {
        field.set_text(text);
    }
}

/// Sets a check box.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The check box.
/// * `on` - Whether it is checked.
fn set_check(cache: &mut WidgetCache, id: WidgetId, on: bool) {
    if let Some(check) = cache.get_as_mut::<CheckBox>(id)
        && check.is_checked() != on
    {
        check.set_checked(on);
    }
}

/// Shows or hides the editor, and makes its widgets match the resource file: the table's rows
/// and selection, the side pane's fields for the selected item, and the preview.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `editor` - The editor's model.
/// * `file` - The resource file; `None` when no project is open, which hides the editor.
/// * `drawer` - The drawer's selection, which names the menu once the open one is renamed.
pub fn show(
    cache: &mut WidgetCache,
    ids: &MenusEditorIds,
    editor: &MenusEditor,
    file: Option<&FormFile>,
    drawer: Option<&(ResourceKind, String)>,
) {
    let open = editor.open && file.is_some();

    table::set_hidden(cache, ids.root, !open);

    let Some(file) = file.filter(|_| open) else {
        return;
    };
    let name = current_menu(editor, file, drawer);
    let resource = name.as_deref().and_then(|name| menu(file, name));
    let all = name
        .as_deref()
        .map(|name| rows(file, name))
        .unwrap_or_default();

    sync_rows(cache, ids.table, all.iter().map(MenuRow::cells).collect());

    let index = editor
        .selected
        .as_ref()
        .and_then(|path| all.iter().position(|row| &row.path == path));

    if let Some(view) = cache.get_as_mut::<TableView>(ids.table)
        && view.selected_rows().first().copied() != index
    {
        match index {
            Some(row) => {
                view.select(row);
                view.scroll_to_row(row);
            }
            None => view.clear_selection(),
        }
    }

    let row = index.and_then(|i| all.get(i));
    let command = row.is_some_and(|r| r.kind == ItemKind::Command);
    let labelled = row.is_some_and(|r| r.kind != ItemKind::Separator);

    table::set_enabled(cache, ids.kind, resource.is_some());

    for id in [ids.add_item, ids.add_separator, ids.add_submenu] {
        table::set_enabled(cache, id, resource.is_some());
    }

    for id in [ids.delete, ids.up, ids.down, ids.indent, ids.outdent] {
        table::set_enabled(cache, id, row.is_some());
    }

    table::set_enabled(cache, ids.label, labelled);

    for id in [ids.action, ids.shortcut, ids.checkable, ids.enabled] {
        table::set_enabled(cache, id, command);
    }

    table::set_enabled(cache, ids.checked, row.is_some_and(|r| r.check.is_some()));

    if let Some(button) = cache.get_as_mut::<Button>(ids.kind) {
        let label = resource.map_or("", |m| kind_label(m.kind));

        if button.get_text() != label {
            button.set_text(label.to_string());
        }
    }

    set_field(cache, ids.label, row.map_or("", |r| r.label.as_str()));
    set_field(cache, ids.action, row.map_or("", |r| r.action.as_str()));
    set_field(cache, ids.shortcut, row.map_or("", |r| r.shortcut.as_str()));
    set_check(cache, ids.checkable, row.is_some_and(|r| r.check.is_some()));
    set_check(
        cache,
        ids.checked,
        row.and_then(|r| r.check).unwrap_or(false),
    );
    set_check(cache, ids.enabled, row.is_some_and(|r| r.enabled));
    show_preview(cache, ids, resource);
}

/// Makes the preview match the menu: a live menu bar for a menu bar, or help for opening a
/// context menu.  The bar is built again only when the menu's look changed.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `ids` - The editor's widgets.
/// * `resource` - The menu; `None` when no menu is shown.
fn show_preview(cache: &mut WidgetCache, ids: &MenusEditorIds, resource: Option<&MenuResource>) {
    let bar = cache
        .children_of(ids.preview)
        .iter()
        .copied()
        .find(|&id| cache.get_as::<MenuBar>(id).is_some());
    let wanted = resource.filter(|m| m.kind == MenuKind::Bar);
    let current = bar.is_some_and(|bar| {
        wanted.is_some_and(|m| bar_looks_of_widget(cache, bar) == bar_looks_of_resource(m))
    });

    if !current {
        if let Some(bar) = bar {
            cache.close_popups();
            let _ = cache.remove(bar);
        }

        if let Some(menu) = wanted {
            cache.add_child(
                ids.preview,
                Box::new(
                    menu_bar_from_resource(menu)
                        .at(0, 0)
                        .size(SIDE_W, BAR_HEIGHT),
                ),
            );
        }
    }

    let hint = match resource {
        None => "Open a menu to preview it",
        Some(m) if m.items.is_empty() => "The menu is empty",
        Some(m) if m.kind == MenuKind::Context => "Right-click here to open it",
        Some(m) if bar_looks_of_resource(m).is_empty() => "Add a submenu: it is a title",
        Some(_) => "Click a title to open its menu",
    };

    if let Some(text) = cache.get_as_mut::<Text>(ids.preview_hint)
        && text.get_text() != hint
    {
        text.set_text(hint.to_string());
    }
}

/// Opens the editor in place of the Designer and Code tabs, showing a menu.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `host` - The window, or the engine.
/// * `name` - The menu to show; `None` keeps the one shown before.
pub fn open(state: &mut ChassisState, host: &mut impl CommandHost, name: Option<&str>) {
    app::close_resource_editors(state);
    state.menus.open = true;

    if let Some(name) = name
        && state.menus.menu.as_deref() != Some(name)
    {
        state.menus.menu = Some(name.to_string());
        state.menus.selected = None;
    }

    state.message.clear();
    app::refresh(host, state);
}

/// Closes the editor, bringing the Designer and Code tabs back.
///
/// # Arguments
///
/// * `state` - The application state.
pub fn close(state: &mut ChassisState) {
    state.menus.open = false;
}
