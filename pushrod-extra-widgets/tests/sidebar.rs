// Sidebar Tests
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

//! Tests that drive a sidebar and its pages through a headless engine, frame by frame, the way
//! `Engine::run` does.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::composite::Composite;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::Stack;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::sidebar::{SelectionChanged, Sidebar, SidebarItem};
use pushrod_widgets::panel::Panel;

/// What the callbacks saw: the item each `SelectionChanged` payload named, and how many times
/// `on_selection_change` ran.
#[derive(Default)]
struct Log {
    chosen: Vec<usize>,
    changes: usize,
}

/// A window with the mockup's sidebar at (10, 10), beside a stack of four pages.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    sidebar: WidgetId,
    pages: WidgetId,
}

/// The mockup's rows.
fn mockup() -> Sidebar {
    Sidebar::new([
        SidebarItem::heading("Personal"),
        SidebarItem::new("Appearance"),
        SidebarItem::new("Notifications"),
        SidebarItem::heading("System"),
        SidebarItem::new("Storage"),
        SidebarItem::new("Updates").count(3),
    ])
}

/// The middle of each of the mockup's rows, from the sidebar's top.
const APPEARANCE: i32 = 33;
const NOTIFICATIONS: i32 = 55;
const SYSTEM: i32 = 76;
const STORAGE: i32 = 97;
const UPDATES: i32 = 119;

impl Fixture {
    /// Builds the window around a sidebar, bound to four pages.
    fn new(build: impl FnOnce(Sidebar) -> Sidebar) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(400, 240), 30);
        let pages = engine.add_widget(Panel::new().at(170, 10).size(200, 200));

        for _ in 0..4 {
            engine.add_child_widget(pages, Panel::new().size(200, 200));
        }

        engine
            .widgets()
            .get_mut(pages)
            .unwrap()
            .set_layout(Box::new(Stack::new()));

        let sidebar = engine.add_widget(build(mockup().stack(pages).at(10, 10).size(150, 154)));

        engine.on_selection_change(sidebar, |log: &mut Log, _ui| log.changes += 1);
        engine.on_custom::<SelectionChanged, _>(move |log: &mut Log, _ui, _source, changed| {
            assert_eq!(changed.id, sidebar);
            log.chosen.push(changed.index);
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(400, 240)),
            log: Log::default(),
            sidebar,
            pages,
        };

        fixture.frame();
        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Clicks at a point of the sidebar.
    fn click(&mut self, x: i32, y: i32) {
        let position = point(10 + x, 10 + y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            button: MouseButton::Left,
            clicks: 1,
            position,
        });
        self.send(InputEvent::MouseUp {
            button: MouseButton::Left,
            clicks: 1,
            position,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns a part of the sidebar.
    fn part(&mut self, name: &str) -> WidgetId {
        self.engine
            .widgets()
            .get_as::<Sidebar>(self.sidebar)
            .unwrap()
            .part_list()
            .get(name)
            .unwrap()
    }

    /// Returns the selected item and the page that shows.
    fn shown(&mut self) -> (Option<usize>, Option<usize>) {
        let cache = self.engine.widgets();

        (
            cache.get_as::<Sidebar>(self.sidebar).unwrap().selected(),
            cache.current(self.pages),
        )
    }

    /// Returns whether a part is hidden.
    fn hidden(&mut self, name: &str) -> bool {
        let part = self.part(name);

        self.engine.widgets().get(part).unwrap().is_hidden()
    }

    /// Runs a change on the sidebar, then a frame.
    fn change(&mut self, change: impl FnOnce(&mut Sidebar)) {
        change(
            self.engine
                .widgets()
                .get_as_mut::<Sidebar>(self.sidebar)
                .unwrap(),
        );
        self.frame();
    }
}

#[test]
fn clicking_an_item_selects_it_shows_its_page_and_reports_it() {
    let mut fixture = Fixture::new(|sidebar| sidebar);

    assert_eq!(fixture.shown(), (Some(0), Some(0)));

    fixture.click(40, STORAGE);

    assert_eq!(fixture.shown(), (Some(2), Some(2)));
    assert_eq!(fixture.log.chosen, [2]);
    assert_eq!(fixture.log.changes, 1);

    fixture.click(40, UPDATES);
    fixture.click(40, UPDATES);
    fixture.click(40, NOTIFICATIONS);
    fixture.click(40, APPEARANCE);

    assert_eq!(fixture.shown(), (Some(0), Some(0)));
    assert_eq!(fixture.log.chosen, [2, 3, 1, 0]);
    assert_eq!(fixture.log.changes, 4);
}

#[test]
fn headings_and_the_space_below_the_rows_choose_nothing() {
    let mut fixture = Fixture::new(|sidebar| sidebar);

    fixture.click(40, 10);
    fixture.click(40, SYSTEM);
    fixture.click(40, 145);

    assert_eq!(fixture.shown(), (Some(0), Some(0)));
    assert!(fixture.log.chosen.is_empty());
}

#[test]
fn keys_move_the_selection_over_the_headings() {
    let mut fixture = Fixture::new(|sidebar| sidebar);
    let list = fixture.part("list");

    assert!(fixture.engine.widgets().set_focus(list));

    fixture.key(Key::Down);
    fixture.key(Key::Down);

    assert_eq!(fixture.shown(), (Some(2), Some(2)));

    fixture.key(Key::Up);
    assert_eq!(fixture.shown(), (Some(1), Some(1)));

    fixture.key(Key::End);
    fixture.key(Key::Down);
    assert_eq!(fixture.shown(), (Some(3), Some(3)));

    fixture.key(Key::Home);
    fixture.key(Key::Up);
    assert_eq!(fixture.shown(), (Some(0), Some(0)));

    fixture.key(Key::PageDown);
    assert_eq!(fixture.shown(), (Some(3), Some(3)));

    fixture.key(Key::PageUp);
    assert_eq!(fixture.shown(), (Some(0), Some(0)));
    assert_eq!(fixture.log.chosen, [1, 2, 1, 3, 0, 3, 0]);
}

#[test]
fn selecting_from_code_shows_the_page_and_emits_nothing() {
    let mut fixture = Fixture::new(|sidebar| sidebar);

    fixture.change(|sidebar| sidebar.select(3));
    fixture.change(|sidebar| sidebar.select(40));
    fixture.change(|sidebar| sidebar.set_count(3, None));

    assert_eq!(fixture.shown(), (Some(3), Some(3)));
    assert!(fixture.log.chosen.is_empty());
    assert_eq!(fixture.log.changes, 0);
}

#[test]
fn a_disabled_sidebar_ignores_the_user() {
    let mut fixture = Fixture::new(|sidebar| sidebar);

    fixture.change(|sidebar| sidebar.set_enabled(false));
    fixture.click(40, STORAGE);

    assert_eq!(fixture.shown(), (Some(0), Some(0)));
    assert!(fixture.log.chosen.is_empty());
}

#[test]
fn the_filter_field_narrows_the_list_and_keeps_item_numbers() {
    let mut fixture = Fixture::new(|sidebar| sidebar.filter_field(true).size(150, 182));
    let filter = fixture.part("filter");

    assert!(!fixture.hidden("filter"));
    assert!(fixture.engine.widgets().set_focus(filter));

    for c in "UPD".chars() {
        fixture.send(InputEvent::Text(c.to_string()));
    }

    // Only the System heading and Updates are left, below the field and the gap.
    fixture.click(40, 28 + 2 + 10);

    assert_eq!(fixture.shown(), (Some(0), Some(0)));

    fixture.click(40, 28 + 2 + 20 + 11);

    assert_eq!(fixture.shown(), (Some(3), Some(3)));
    assert_eq!(fixture.log.chosen, [3]);
}

#[test]
fn up_and_down_work_from_the_filter_field() {
    let mut fixture = Fixture::new(|sidebar| sidebar.filter_field(true).size(150, 182));
    let filter = fixture.part("filter");

    assert!(fixture.engine.widgets().set_focus(filter));

    fixture.key(Key::Down);
    fixture.key(Key::End);

    assert_eq!(fixture.shown(), (Some(1), Some(1)));
}

#[test]
fn a_long_list_scrolls_to_the_selection_and_by_the_wheel() {
    let mut fixture = Fixture::new(|sidebar| sidebar.size(150, 70));

    assert!(!fixture.hidden("scroll"));

    fixture.change(|sidebar| sidebar.select(3));

    // Storage and Updates are in view, under the System heading.
    fixture.click(40, 2 + 20 + 11);

    assert_eq!(fixture.shown(), (Some(2), Some(2)));

    fixture.send(InputEvent::MouseMove {
        position: point(50, 40),
    });
    fixture.send(InputEvent::wheel(point(0, 3)));

    // Back at the top: the first item is under the Personal heading.
    fixture.click(40, APPEARANCE);

    assert_eq!(fixture.shown(), (Some(0), Some(0)));
}

#[test]
fn a_list_that_fits_has_no_scroll_bar() {
    let mut fixture = Fixture::new(|sidebar| sidebar);

    assert!(fixture.hidden("scroll"));
    assert!(fixture.hidden("filter"));
}

#[test]
fn properties_read_and_replace_the_items_and_selection() {
    let mut sidebar = Sidebar::new([
        SidebarItem::heading("System"),
        SidebarItem::new("Storage").icon("disk.png"),
        SidebarItem::new("Updates").count(3),
    ]);
    let property = |sidebar: &Sidebar, name: &str| {
        sidebar
            .properties()
            .into_iter()
            .find(|p| p.name == name)
            .map(|p| p.value)
    };

    assert_eq!(
        property(&sidebar, "items"),
        Some(PropertyValue::Text(
            "# System\nStorage\t\tdisk.png\nUpdates\t3".into()
        ))
    );
    assert_eq!(
        sidebar.set_property("selected", &PropertyValue::Int(1)),
        Ok(true)
    );
    assert!(
        sidebar
            .set_property("selected", &PropertyValue::Int(2))
            .is_err()
    );
    assert_eq!(
        sidebar.set_property("filter", &PropertyValue::Bool(true)),
        Ok(true)
    );
    assert_eq!(
        sidebar.set_property("items", &PropertyValue::Text("Only".into())),
        Ok(true)
    );
    assert_eq!(sidebar.selected(), Some(0));
    assert_eq!(
        sidebar.set_property("items", &PropertyValue::Text("# Empty".into())),
        Ok(true)
    );
    assert_eq!(sidebar.selected(), None);
}

#[test]
fn the_accessibility_value_stays_when_the_selection_is_out_of_view() {
    let mut fixture = Fixture::new(|sidebar| sidebar.size(150, 70));
    let list = fixture.part("list");
    let value = |fixture: &mut Fixture| {
        let cache = fixture.engine.widgets();

        cache.get(list).unwrap().accessibility().value
    };

    fixture.send(InputEvent::MouseMove {
        position: point(50, 40),
    });
    fixture.send(InputEvent::wheel(point(0, -3)));

    // Scrolled to the bottom, past the selected first item.
    assert_eq!(value(&mut fixture).as_deref(), Some("Appearance"));
}

#[test]
fn a_label_starting_with_a_hash_stays_an_item_through_the_items_property() {
    let mut sidebar = Sidebar::new([SidebarItem::new("#general").count(2)]);
    let items = sidebar
        .properties()
        .into_iter()
        .find(|p| p.name == "items")
        .unwrap()
        .value;

    assert_eq!(sidebar.set_property("items", &items), Ok(false));
    assert_eq!(sidebar.selected(), Some(0));
}
