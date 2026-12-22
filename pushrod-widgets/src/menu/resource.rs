// Pushrod Widgets
// Menus built from menu resources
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

//! Builds a [`MenuBar`] or a [`Menu`] from a menu resource, so a program loads its menus at run
//! time by ID instead of building them in code, and binds their items to its actions by name.
//!
//! ```text
//!   ResourceManager::menu(ids::menus::MAIN)   the MenuResource
//!     -> menu_bar_from_resource               a MenuBar, one Menu per top-level submenu
//!     -> Engine::add_widget                   the bar's items get their IDs
//!     -> bind_menu_actions                    each item bound to the action of its name
//! ```
//!
//! | Resource item | Menu item |
//! |---|---|
//! | `Command` | [`MenuItem::new`] with its action name, shortcut text, and enabled state; a check item is [`MenuItem::checkable`] |
//! | `Separator` | [`MenuItem::separator`] |
//! | `Submenu` | [`MenuItem::submenu`], its items built the same way |
//!
//! A `_` before a letter of a label marks its mnemonic, as in every menu.

use pushrod::engine::Engine;
use pushrod::form::{MenuItem as ResourceItem, MenuResource};
use pushrod::widget::WidgetId;

use super::{Menu, MenuBar, MenuItem, MenuItemKind};

/// Builds the menu item for one resource item, with any submenu it opens.
///
/// # Arguments
///
/// * `item` - The resource item.
///
/// # Returns
///
/// The menu item, or `None` for an item kind this version does not know.
pub fn menu_item_from_resource(item: &ResourceItem) -> Option<MenuItem> {
    match item {
        ResourceItem::Command {
            label,
            action,
            shortcut,
            enabled,
            checkable,
            checked,
            ..
        } => {
            let mut built = MenuItem::new(label.clone()).enabled(*enabled);

            if !action.is_empty() {
                built = built.action_name(action.clone());
            }

            if let Some(shortcut) = shortcut {
                built = built.shortcut_text(shortcut.clone());
            }

            if *checkable {
                built = built.checkable(*checked);
            }

            Some(built)
        }
        ResourceItem::Separator => Some(MenuItem::separator()),
        ResourceItem::Submenu { label, items, .. } => {
            Some(MenuItem::new(label.clone()).submenu(menu_from_items(label, items)))
        }
        _ => None,
    }
}

/// Builds a menu holding resource items.
///
/// # Arguments
///
/// * `title` - The menu's title, shown in a menu bar; `_` marks its mnemonic.
/// * `items` - The resource items, top to bottom.
///
/// # Returns
///
/// The menu, hidden until it is opened.
pub fn menu_from_items(title: &str, items: &[ResourceItem]) -> Menu {
    items
        .iter()
        .filter_map(menu_item_from_resource)
        .fold(Menu::new(title), Menu::item)
}

/// Builds a menu from a menu resource: a context menu, or a single menu of any resource.
///
/// # Arguments
///
/// * `title` - The menu's title; a context menu's title is not shown.
/// * `resource` - The menu resource.
///
/// # Returns
///
/// The menu, holding the resource's top-level items.
pub fn menu_from_resource(title: &str, resource: &MenuResource) -> Menu {
    menu_from_items(title, &resource.items)
}

/// Builds a menu bar from a menu resource.  Each top-level submenu becomes one of the bar's
/// menus, titled with its label; a top-level command or separator has no menu to open, so it
/// is left out.
///
/// # Arguments
///
/// * `resource` - The menu resource, normally a `MenuKind::Bar`.
///
/// # Returns
///
/// The menu bar; give it a size before adding it.
pub fn menu_bar_from_resource(resource: &MenuResource) -> MenuBar {
    resource
        .items
        .iter()
        .filter_map(|item| match item {
            ResourceItem::Submenu { label, items, .. } => Some(menu_from_items(label, items)),
            _ => None,
        })
        .fold(MenuBar::new(), MenuBar::menu)
}

/// Collects the items of a menu bar or menu, and of every submenu they open.
///
/// # Arguments
///
/// * `engine` - The engine.
/// * `root` - A [`MenuBar`] or [`Menu`] already added to the engine.
///
/// # Returns
///
/// The item IDs, menu by menu.
fn menu_items<S: 'static>(engine: &mut Engine<S>, root: WidgetId) -> Vec<WidgetId> {
    let cache = engine.widgets();
    let mut menus: Vec<WidgetId> = cache
        .get_as::<MenuBar>(root)
        .map_or_else(|| vec![root], MenuBar::menus);
    let mut items = Vec::new();
    let mut next = 0;

    while let Some(&menu) = menus.get(next) {
        next += 1;

        let Some(menu) = cache.get_as::<Menu>(menu) else {
            continue;
        };

        for item in menu.items() {
            if let Some(submenu) = cache
                .get_as::<MenuItem>(item)
                .and_then(MenuItem::submenu_id)
            {
                menus.push(submenu);
            }

            items.push(item);
        }
    }

    items
}

/// Binds each item of a menu bar or menu (and its submenus) to the registered action named by
/// the item's action name.  A bound item takes the action's label, enabled state, and checked
/// state, and choosing it triggers the action.  Separators and submenu items are not bound.
///
/// # Arguments
///
/// * `engine` - The engine, with its actions registered (`Action::named`).
/// * `root` - A [`MenuBar`] or [`Menu`] already added to the engine.
///
/// # Returns
///
/// The action names no registered action has, each once, in the order found; empty when every
/// item was bound.
pub fn bind_menu_actions<S: 'static>(engine: &mut Engine<S>, root: WidgetId) -> Vec<String> {
    let mut unbound = Vec::new();

    for item in menu_items(engine, root) {
        let Some((kind, name)) = engine
            .widgets()
            .get_as::<MenuItem>(item)
            .map(|i| (i.kind(), i.get_action_name()))
        else {
            continue;
        };

        if matches!(kind, MenuItemKind::Separator | MenuItemKind::Submenu) {
            continue;
        }

        let bound = engine
            .actions()
            .find_by_name(&name)
            .is_some_and(|action| engine.bind_widget(action, item));

        if !bound && !unbound.contains(&name) {
            unbound.push(name);
        }
    }

    unbound
}
