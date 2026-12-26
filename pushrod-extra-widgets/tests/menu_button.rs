// Menu Button Tests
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

//! Tests the menu button and the split button through the engine, as a user drives them: by
//! mouse and keyboard, with menu items and the split button bound to actions.

use std::time::Instant;

use pushrod::action::{Action, ActionId, Shortcut};
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::menu_button::{MenuButton, MenuButtonCallbacks, SplitButton};
use pushrod_widgets::container::Container;
use pushrod_widgets::menu::{Menu, MenuItem};

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// An engine with a menu button and a split button, their items bound to actions.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    sort: WidgetId,
    save_button: WidgetId,
    save: ActionId,
}

impl Harness {
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 300), 30);
        let name = engine.add_action(Action::new("Name"));
        let save = engine.add_action(
            Action::new("Save").shortcut(Shortcut::new(Key::Char('s'), Modifiers::CTRL)),
        );
        let save_as = engine.add_action(Action::new("Save As").enabled(false));
        let item =
            |engine: &Engine<Log>, id| MenuItem::from_action(engine.actions().get(id).unwrap());
        let sort_menu = Menu::new("").item(item(&engine, name));
        let save_menu = Menu::new("")
            .item(item(&engine, save))
            .item(item(&engine, save_as));
        let sort = engine.add_widget(MenuButton::new("Sort by", sort_menu).at(20, 20));
        let save_button = engine.add_widget(SplitButton::new("Save", save_menu).at(200, 20));

        for (button, actions) in [(sort, vec![name]), (save_button, vec![save, save_as])] {
            let menu = menu_of(&mut engine, button);
            let items = engine.widgets().get_as::<Menu>(menu).unwrap().items();

            for (action, item) in actions.into_iter().zip(items) {
                assert!(engine.bind_widget(action, item));
            }
        }

        assert!(engine.bind_widget(save, save_button));
        engine.on_action(name, |log: &mut Log, _ui| log.push("Name".into()));
        engine.on_action(save, |log: &mut Log, _ui| log.push("Save".into()));
        engine.on_action(save_as, |log: &mut Log, _ui| log.push("Save As".into()));
        engine.on_click(save_button, |log: &mut Log, _ui| log.push("clicked".into()));
        engine.on_menu_open(sort, |log: &mut Log, _ui, _id| log.push("sort open".into()));
        engine.on_menu_open(save_button, |log: &mut Log, _ui, _id| {
            log.push("save open".into());
        });

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 300)),
            log: Log::new(),
            sort,
            save_button,
            save,
        };

        harness.frame();
        harness
    }

    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn mouse_down(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn mouse_up(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    fn click(&mut self, position: Point) {
        self.mouse_down(position);
        self.mouse_up(position);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    fn focus(&mut self, id: WidgetId) {
        assert!(self.engine.widgets().set_focus(id));
    }

    fn is_open(&mut self, button: WidgetId) -> bool {
        let menu = menu_of(&mut self.engine, button);

        self.engine.widgets().is_popup_open(menu)
    }

    /// Returns the middle of one of a button's menu items, in window coordinates.
    fn item_center(&mut self, button: WidgetId, index: usize) -> Point {
        let menu = menu_of(&mut self.engine, button);
        let cache = self.engine.widgets();
        let item = cache.get_as::<Menu>(menu).unwrap().items()[index];
        let origin = cache.absolute_origin(item);
        let extent = cache.get(item).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    fn take_log(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

fn menu_of(engine: &mut Engine<Log>, button: WidgetId) -> WidgetId {
    let cache = engine.widgets();

    cache
        .get_as::<MenuButton>(button)
        .and_then(MenuButton::menu)
        .or_else(|| {
            cache
                .get_as::<SplitButton>(button)
                .and_then(SplitButton::menu)
        })
        .unwrap()
}

/// The middle of the menu button.
const SORT: Point = Point { x: 63, y: 33 };
/// The middle of the split button's label part.
const MAIN: Point = Point { x: 225, y: 33 };
/// The middle of the split button's arrow part.
const ARROW: Point = Point { x: 261, y: 33 };

#[test]
fn a_click_opens_the_menu_under_the_button_and_another_closes_it() {
    let mut h = Harness::new();

    h.click(SORT);
    assert!(h.is_open(h.sort));
    assert_eq!(h.take_log(), ["sort open"]);

    let menu = menu_of(&mut h.engine, h.sort);

    assert_eq!(h.engine.widgets().absolute_origin(menu), point(20, 45));

    h.click(SORT);
    assert!(!h.is_open(h.sort));
    assert!(h.take_log().is_empty());
}

#[test]
fn the_menu_opens_under_a_button_in_a_scrolled_container() {
    let mut h = Harness::new();
    let container = Container::new(point(0, 100), size(300, 100), size(300, 600));
    let container = h.engine.add_widget(container);
    let content = h
        .engine
        .widgets()
        .get_as::<Container>(container)
        .unwrap()
        .content();
    let menu = Menu::new("").item(MenuItem::new("One"));
    let button = h
        .engine
        .add_child_widget(content, MenuButton::new("Scrolled", menu).at(20, 220));

    h.engine
        .widgets()
        .get_as_mut::<Container>(container)
        .unwrap()
        .scroll_to(point(0, 200));
    h.frame();

    // Scrolled into view, at y=120 in the window.
    let shown = h.engine.widgets().absolute_origin(button);

    assert_eq!(shown, point(20, 120));

    h.click(point(shown.x + 10, shown.y + 10));
    assert!(h.is_open(button));

    let menu = menu_of(&mut h.engine, button);

    assert_eq!(h.engine.widgets().absolute_origin(menu), point(20, 145));
}

#[test]
fn choosing_an_item_runs_its_action_and_closes_the_menu() {
    let mut h = Harness::new();

    h.click(SORT);
    h.take_log();

    let item = h.item_center(h.sort, 0);

    h.click(item);
    assert_eq!(h.take_log(), ["Name"]);
    assert!(!h.is_open(h.sort));
    assert!(
        !h.engine
            .widgets()
            .get_as::<MenuButton>(h.sort)
            .unwrap()
            .is_open()
    );
}

#[test]
fn space_return_and_alt_down_open_the_menu_button_s_menu() {
    for (key, modifiers) in [
        (Key::Char(' '), Modifiers::empty()),
        (Key::Return, Modifiers::empty()),
        (Key::Down, Modifiers::ALT),
    ] {
        let mut h = Harness::new();

        h.focus(h.sort);
        h.key(key, modifiers);
        assert!(h.is_open(h.sort), "{key:?}");
        assert_eq!(h.take_log(), ["sort open"]);

        h.key(Key::Down, Modifiers::empty());
        h.key(Key::Return, Modifiers::empty());
        assert_eq!(h.take_log(), ["Name"]);
        assert!(!h.is_open(h.sort));
    }
}

#[test]
fn escape_closes_the_menu() {
    let mut h = Harness::new();

    h.click(SORT);
    h.key(Key::Escape, Modifiers::empty());

    assert!(!h.is_open(h.sort));
}

#[test]
fn the_label_part_runs_the_default_action_and_opens_no_menu() {
    let mut h = Harness::new();

    h.click(MAIN);

    let mut log = h.take_log();

    log.sort();
    assert_eq!(log, ["Save", "clicked"]);
    assert!(!h.is_open(h.save_button));
}

#[test]
fn a_press_on_the_label_part_released_elsewhere_does_nothing() {
    let mut h = Harness::new();

    for release in [ARROW, point(300, 200)] {
        h.mouse_down(MAIN);
        h.mouse_up(release);

        assert!(h.take_log().is_empty(), "released at {release:?}");
        assert!(!h.is_open(h.save_button));
    }
}

#[test]
fn the_arrow_part_opens_the_menu_and_runs_nothing() {
    let mut h = Harness::new();

    h.click(ARROW);

    assert!(h.is_open(h.save_button));
    assert_eq!(h.take_log(), ["save open"]);

    h.click(ARROW);
    assert!(!h.is_open(h.save_button));
}

#[test]
fn the_label_part_closes_an_open_menu_and_clicks() {
    let mut h = Harness::new();

    h.click(ARROW);
    h.take_log();
    h.click(MAIN);

    assert!(!h.is_open(h.save_button));
    assert!(h.take_log().contains(&"Save".to_string()));
}

#[test]
fn space_and_return_click_the_split_button_and_alt_down_opens_its_menu() {
    let mut h = Harness::new();

    h.focus(h.save_button);

    for key in [Key::Char(' '), Key::Return] {
        h.key(key, Modifiers::empty());
        assert!(h.take_log().contains(&"Save".to_string()), "{key:?}");
        assert!(!h.is_open(h.save_button));
    }

    h.key(Key::Down, Modifiers::ALT);
    assert!(h.is_open(h.save_button));
    assert_eq!(h.take_log(), ["save open"]);
}

#[test]
fn items_follow_their_actions_shortcut_and_enabled_state() {
    let mut h = Harness::new();
    let menu = menu_of(&mut h.engine, h.save_button);
    let items = h.engine.widgets().get_as::<Menu>(menu).unwrap().items();
    let save = h.engine.widgets().get_as::<MenuItem>(items[0]).unwrap();

    assert_eq!(save.get_shortcut_text(), "Ctrl+S");

    h.click(ARROW);
    h.take_log();

    let disabled = h.item_center(h.save_button, 1);

    h.click(disabled);
    assert!(h.take_log().is_empty());
}

#[test]
fn disabling_the_default_action_disables_the_split_button() {
    let mut h = Harness::new();

    h.engine.set_action_enabled(h.save, false);
    h.frame();
    h.click(MAIN);
    h.click(ARROW);

    assert!(h.take_log().is_empty());
    assert!(!h.is_open(h.save_button));
}

#[test]
fn the_text_property_sets_the_label() {
    let mut button = MenuButton::new("Sort by", Menu::new(""));

    assert!(
        button
            .set_property(
                "text",
                &pushrod::registry::PropertyValue::Text("_View".into())
            )
            .unwrap()
    );
    assert_eq!(button.get_text(), "_View");
    assert_eq!(button.mnemonic(), Some('v'));
}
