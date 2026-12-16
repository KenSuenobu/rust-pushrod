// Pushrod Widgets
// Context menu tests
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

//! Tests for context menus: opening on a secondary click and the Menu key, dynamic menus,
//! choosing an item, closing, and staying inside the window.

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::menu::{ContextMenus, Menu, MenuItem};

type Log = Vec<String>;

/// A 300 by 200 window with a button at (10, 10), 100 by 24.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    button: WidgetId,
}

impl Fixture {
    fn new() -> Self {
        let mut engine: Engine<Log> = Engine::new(size(300, 200), 60);
        let mut row = Button::new("Row").at(10, 10).size(100, 24);

        row.set_behavior(row.behavior() | Behavior::FOCUSABLE);

        let button = engine.add_widget(row);
        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(300, 200)),
            log: Log::new(),
            button,
        };

        fixture.frame();
        fixture
    }

    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.run_idle(&mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    fn mouse(&mut self, button: MouseButton, x: i32, y: i32) {
        self.send(InputEvent::MouseDown {
            position: point(x, y),
            button,
            clicks: 1,
        });
    }

    fn right_click(&mut self, x: i32, y: i32) {
        self.mouse(MouseButton::Right, x, y);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    fn top(&mut self) -> Option<WidgetId> {
        self.engine.widgets().top_popup()
    }

    fn open_count(&mut self) -> usize {
        self.engine.widgets().open_popups().len()
    }
}

fn menu() -> Menu {
    Menu::new("")
        .item(MenuItem::new("_Copy"))
        .item(MenuItem::new("_Paste"))
}

#[test]
fn a_secondary_click_opens_the_menu_at_the_pointer() {
    let mut f = Fixture::new();
    let id = f.engine.set_context_menu(f.button, menu());

    f.right_click(20, 20);

    assert_eq!(f.top(), Some(id));
    assert_eq!(
        f.engine.widgets().get(id).unwrap().get_origin(),
        point(20, 20)
    );
    assert!(!f.engine.widgets().get(id).unwrap().is_hidden());
}

#[test]
fn other_buttons_open_nothing() {
    let mut f = Fixture::new();

    f.engine.set_context_menu(f.button, menu());
    f.mouse(MouseButton::Left, 20, 20);
    f.mouse(MouseButton::Middle, 20, 20);

    assert_eq!(f.open_count(), 0);
}

#[test]
fn a_widget_without_a_menu_opens_nothing() {
    let mut f = Fixture::new();

    f.right_click(20, 20);

    assert_eq!(f.open_count(), 0);
}

#[test]
fn the_menu_key_and_shift_f10_open_the_menu_of_the_focused_widget() {
    let mut f = Fixture::new();
    let id = f.engine.set_context_menu(f.button, menu());

    assert!(f.engine.widgets().set_focus(f.button));
    f.key(Key::Menu, Modifiers::empty());
    assert_eq!(f.top(), Some(id));

    f.key(Key::Escape, Modifiers::empty());
    assert_eq!(f.open_count(), 0);

    f.key(Key::F(10), Modifiers::SHIFT);
    assert_eq!(f.top(), Some(id));

    f.key(Key::Escape, Modifiers::empty());
    f.key(Key::F(10), Modifiers::empty());
    assert_eq!(f.open_count(), 0);
}

#[test]
fn a_dynamic_menu_is_built_for_each_request() {
    let mut f = Fixture::new();

    f.engine
        .on_context_menu(f.button, |log: &mut Log, _ui, at| {
            log.push(format!("asked {},{}", at.x, at.y));

            (at.x < 50).then(menu)
        });

    f.right_click(60, 20);
    assert_eq!(f.open_count(), 0);

    f.right_click(20, 20);
    assert_eq!(f.open_count(), 1);

    let first = f.top().unwrap();

    f.right_click(45, 12);
    assert_eq!(f.open_count(), 1);
    assert_ne!(f.top(), Some(first));
    assert!(
        f.engine.widgets().get(first).is_none(),
        "the old menu is removed"
    );
    assert_eq!(f.log.len(), 3);
}

#[test]
fn a_request_over_a_child_goes_to_the_nearest_ancestor_with_a_menu() {
    let mut engine: Engine<Log> = Engine::new(size(300, 200), 60);
    let panel = engine.add_widget(pushrod_widgets::panel::Panel::new().at(0, 0).size(200, 100));

    engine.add_child_widget(panel, Button::new("Row").at(10, 10).size(100, 24));

    let id = engine.set_context_menu(panel, menu());
    let mut log = Log::new();

    engine.dispatch(
        InputEvent::MouseDown {
            position: point(20, 20),
            button: MouseButton::Right,
            clicks: 1,
        },
        &mut log,
    );

    assert_eq!(engine.widgets().top_popup(), Some(id));
}

#[test]
fn choosing_an_item_runs_its_callback_and_closes_the_menu() {
    let mut f = Fixture::new();
    let id = f.engine.set_context_menu(f.button, menu());
    let copy = f.engine.widgets().get_as::<Menu>(id).unwrap().items()[0];

    f.engine
        .on_click(copy, |log: &mut Log, _| log.push("copy".to_string()));
    f.right_click(20, 20);
    f.key(Key::Down, Modifiers::empty());
    f.key(Key::Return, Modifiers::empty());

    assert_eq!(f.log, vec!["copy".to_string()]);
    assert_eq!(f.open_count(), 0);
}

#[test]
fn a_press_outside_closes_the_menu() {
    let mut f = Fixture::new();

    f.engine.set_context_menu(f.button, menu());
    f.right_click(20, 20);
    assert_eq!(f.open_count(), 1);

    f.mouse(MouseButton::Left, 250, 150);
    assert_eq!(f.open_count(), 0);
}

#[test]
fn a_menu_near_the_edge_stays_inside_the_window() {
    let mut f = Fixture::new();
    let id = f.engine.set_context_menu(f.button, menu());

    f.right_click(295, 195);

    let menu = f.engine.widgets().get(id).unwrap();

    assert!(menu.get_origin().x + menu.get_size().w as i32 <= 300);
    assert!(menu.get_origin().y + menu.get_size().h as i32 <= 200);
    assert!(menu.get_origin().x >= 0 && menu.get_origin().y >= 0);
}
