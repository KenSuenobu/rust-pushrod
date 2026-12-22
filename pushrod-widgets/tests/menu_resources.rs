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

//! Tests for building menus from menu resources and binding their items to actions by name.
//! Sample data is fictional.

use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::form::{MenuItem as ResourceItem, MenuKind, MenuResource};
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::menu::{
    Menu, MenuBar, MenuItem, MenuItemKind, bind_menu_actions, menu_bar_from_resource,
    menu_from_resource,
};

/// A menu bar resource: File (Save, a separator, Recent > Clear), View (Word wrap, checked),
/// and a top-level command a bar cannot show.
fn bar_resource() -> MenuResource {
    MenuResource::new(
        MenuKind::Bar,
        vec![
            ResourceItem::submenu(
                "_File",
                vec![
                    ResourceItem::command("_Save", "save").with_shortcut("Ctrl+S"),
                    ResourceItem::Separator,
                    ResourceItem::submenu(
                        "_Recent",
                        vec![ResourceItem::command("_Clear", "clear_recent").with_enabled(false)],
                    ),
                ],
            ),
            ResourceItem::submenu(
                "_View",
                vec![ResourceItem::command("_Word wrap", "word_wrap").with_check(true)],
            ),
            ResourceItem::command("Loose", "loose"),
        ],
    )
}

/// Returns the items of a menu.
fn items(engine: &mut Engine, menu: WidgetId) -> Vec<WidgetId> {
    engine.widgets().get_as::<Menu>(menu).unwrap().items()
}

/// Returns a menu item.
fn item(engine: &mut Engine, id: WidgetId) -> &MenuItem {
    engine.widgets().get_as::<MenuItem>(id).unwrap()
}

#[test]
fn a_menu_bar_has_one_menu_per_top_level_submenu() {
    let mut engine: Engine = Engine::new(size(400, 300), 30);
    let bar = engine.add_widget(menu_bar_from_resource(&bar_resource()).size(400, 24));
    let menus = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus();

    assert_eq!(menus.len(), 2);
    assert_eq!(
        engine.widgets().get_as::<Menu>(menus[0]).unwrap().title(),
        "_File"
    );

    let file = items(&mut engine, menus[0]);

    assert_eq!(file.len(), 3);
    assert_eq!(item(&mut engine, file[0]).get_text(), "_Save");
    assert_eq!(item(&mut engine, file[0]).get_shortcut_text(), "Ctrl+S");
    assert_eq!(item(&mut engine, file[0]).get_action_name(), "save");
    assert_eq!(item(&mut engine, file[1]).kind(), MenuItemKind::Separator);
    assert_eq!(item(&mut engine, file[2]).kind(), MenuItemKind::Submenu);

    let recent = item(&mut engine, file[2]).submenu_id().unwrap();
    let clear = items(&mut engine, recent)[0];

    assert!(!item(&mut engine, clear).is_enabled());

    let view = items(&mut engine, menus[1]);
    let wrap = item(&mut engine, view[0]);

    assert_eq!(wrap.kind(), MenuItemKind::Check);
    assert!(wrap.is_checked());
}

#[test]
fn a_context_menu_holds_the_top_level_items() {
    let resource = MenuResource::new(
        MenuKind::Context,
        vec![
            ResourceItem::command("_Copy", "copy"),
            ResourceItem::Separator,
            ResourceItem::command("_Paste", "paste"),
        ],
    );
    let mut engine: Engine = Engine::new(size(400, 300), 30);
    let menu = engine.add_widget(menu_from_resource("", &resource));

    assert_eq!(items(&mut engine, menu).len(), 3);
}

#[test]
fn items_bind_to_registered_actions_by_name() {
    let mut engine: Engine = Engine::new(size(400, 300), 30);
    let save = engine.add_action(Action::new("Save").named("save"));
    let wrap = engine.add_action(Action::new("Word wrap").named("word_wrap").checkable(true));
    let bar = engine.add_widget(menu_bar_from_resource(&bar_resource()).size(400, 24));
    let unbound = bind_menu_actions(&mut engine, bar);

    assert_eq!(unbound, vec!["clear_recent".to_string()]);

    let menus = engine.widgets().get_as::<MenuBar>(bar).unwrap().menus();
    let file = items(&mut engine, menus[0]);
    let view = items(&mut engine, menus[1]);

    assert_eq!(engine.actions().bound_action(file[0]), Some(save));
    assert_eq!(engine.actions().bound_action(view[0]), Some(wrap));
    assert_eq!(engine.actions().bound_action(file[1]), None);
}
