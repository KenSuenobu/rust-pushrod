// Document Tabs Tests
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

//! Tests that drive document tabs through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which arranges the parts), and
//! the queued events reach the callbacks.  The application in these tests is the usual one: it
//! closes a tab when asked, unless the tab is modified.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::document_tabs::{DocumentTabs, DocumentTabsCallbacks};
use pushrod_widgets::menu::{Menu, MenuItem};

/// The documents of the mockup.
const DOCUMENTS: [&str; 3] = ["main.rs", "lib.rs", "notes.md"];

/// Enough documents to overflow a 300-pixel bar.
const MANY: [&str; 6] = [
    "main.rs",
    "lib.rs",
    "notes.md",
    "plan.md",
    "todo.txt",
    "readme.md",
];

/// Where the bar is in the window.
const AT: (i32, i32) = (10, 10);

/// A window holding document tabs, with the events they reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    tabs: WidgetId,
}

impl Fixture {
    /// Builds the window and draws it.
    ///
    /// # Arguments
    ///
    /// * `titles` - The documents.
    /// * `width` - The bar's width.
    fn new(titles: &[&str], width: u32) -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(420, 240), 30);
        let tabs = engine.add_widget(
            DocumentTabs::new(titles.iter().copied())
                .at(AT.0, AT.1)
                .size(width, 160),
        );

        engine.on_tab_activate(tabs, |log: &mut Vec<String>, _ui, _id, index| {
            log.push(format!("activate {index}"));
        });
        engine.on_tab_close_request(tabs, |log: &mut Vec<String>, ui, id, index| {
            log.push(format!("close {index}"));

            // The application's `can_close`: a modified document stays open.
            if let Some(bar) = ui.get_mut::<DocumentTabs>(id)
                && !bar.is_modified(index)
            {
                bar.remove_tab(index);
            }
        });
        engine.on_tab_move(tabs, |log: &mut Vec<String>, _ui, _id, from, to| {
            log.push(format!("move {from} {to}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(420, 240)),
            log: Vec::new(),
            tabs,
        };

        fixture.frame();
        fixture
    }

    /// Draws a few frames and delivers what they queued.
    fn frame(&mut self) {
        for _ in 0..3 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    /// Returns the bar.
    fn bar(&mut self) -> &mut DocumentTabs {
        self.engine
            .widgets()
            .get_as_mut::<DocumentTabs>(self.tabs)
            .unwrap()
    }

    /// Returns the titles, left to right.
    fn titles(&mut self) -> Vec<String> {
        let bar = self.bar();

        (0..bar.tab_count())
            .map(|i| bar.title(i).unwrap().to_string())
            .collect()
    }

    /// Returns the middle of a tab's title, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab.
    fn tab(&mut self, index: usize) -> Point {
        let rect = self.bar().tab_rect(index).unwrap();

        point(AT.0 + rect.x + 14, AT.1 + 13)
    }

    /// Returns the middle of a tab's close glyph, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `index` - The tab, which must show whole.
    fn glyph(&mut self, index: usize) -> Point {
        let rect = self.bar().tab_rect(index).unwrap();

        point(AT.0 + rect.x + rect.w as i32 - 14, AT.1 + 13)
    }

    /// Returns the middle of an overflow button, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `button` - 0 for ◀, 1 for ▶, 2 for ▼.
    fn arrow(&mut self, button: i32) -> Point {
        let width = self.bar().get_size().w as i32;

        point(AT.0 + width - 52 + button * 17 + 9, AT.1 + 13)
    }

    /// Presses and releases a mouse button at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    /// * `button` - Which button.
    fn click_with(&mut self, position: Point, button: MouseButton) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

        for event in [
            InputEvent::MouseDown {
                position,
                button,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// Clicks the left button at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    fn click(&mut self, position: Point) {
        self.click_with(position, MouseButton::Left);
    }

    /// Drags with the left button from one window position to another, in small steps.
    ///
    /// # Arguments
    ///
    /// * `from` - Where the button goes down.
    /// * `to` - Where it comes up.
    fn drag(&mut self, from: Point, to: Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position: from }, &mut self.log);
        self.engine.dispatch(
            InputEvent::MouseDown {
                position: from,
                button: MouseButton::Left,
                clicks: 1,
            },
            &mut self.log,
        );
        self.frame();

        let steps = 10;

        for step in 1..=steps {
            let position = point(
                from.x + (to.x - from.x) * step / steps,
                from.y + (to.y - from.y) * step / steps,
            );

            self.engine
                .dispatch(InputEvent::MouseMove { position }, &mut self.log);
            self.frame();
        }

        self.engine.dispatch(
            InputEvent::MouseUp {
                position: to,
                button: MouseButton::Left,
                clicks: 1,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    /// * `modifiers` - The modifier keys held.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// Returns whether the bar's menu is open.
    fn menu_open(&mut self) -> bool {
        let menu = self.bar().menu().unwrap();

        self.engine.widgets().is_popup_open(menu)
    }

    /// Returns the menu's items: each label, without its padding, and whether it can be chosen.
    fn menu_rows(&mut self) -> Vec<(String, bool)> {
        let menu = self.bar().menu().unwrap();
        let cache = self.engine.widgets();
        let items = cache.get_as::<Menu>(menu).unwrap().items();

        items
            .into_iter()
            .map(|id| {
                let item = cache.get_as::<MenuItem>(id).unwrap();

                (item.get_text().trim_end().to_string(), item.is_enabled())
            })
            .collect()
    }

    /// Clicks an item of the open menu.
    ///
    /// # Arguments
    ///
    /// * `index` - The item's position.
    fn choose(&mut self, index: usize) {
        let menu = self.bar().menu().unwrap();
        let item = self.engine.widgets().get_as::<Menu>(menu).unwrap().items()[index];
        let origin = self.engine.widgets().absolute_origin(item);
        let extent = self.engine.widgets().get(item).unwrap().get_size();

        self.click(point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        ));
    }
}

#[test]
fn a_new_bar_reports_nothing_and_clicking_a_tab_activates_it() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);

    assert!(fixture.log.is_empty());
    assert_eq!(fixture.bar().active(), Some(0));
    assert!(!fixture.bar().overflows());

    let at = fixture.tab(2);

    fixture.click(at);

    assert_eq!(fixture.bar().active(), Some(2));
    assert_eq!(fixture.log, ["activate 2"]);

    // Clicking the active tab again is not a change.
    fixture.click(at);
    assert_eq!(fixture.log, ["activate 2"]);
}

#[test]
fn the_close_glyph_asks_the_application_which_closes_the_tab() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let at = fixture.glyph(2);

    fixture.click(at);

    assert_eq!(fixture.log, ["close 2"]);
    assert_eq!(fixture.titles(), ["main.rs", "lib.rs"]);
}

#[test]
fn releasing_away_from_the_close_glyph_closes_nothing() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let at = fixture.glyph(0);

    fixture.drag(at, point(at.x, at.y + 80));

    assert!(fixture.log.is_empty());
    assert_eq!(fixture.bar().tab_count(), 3);
}

#[test]
fn a_modified_tab_is_kept_open_when_the_application_says_so() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);

    fixture.bar().set_modified(1, true);
    fixture.frame();

    // The dot sits where the glyph is; pointing at it shows the × to click.
    let at = fixture.glyph(1);

    fixture.click(at);

    assert_eq!(fixture.log, ["close 1"]);
    assert_eq!(fixture.bar().tab_count(), 3);
    assert!(fixture.bar().is_modified(1));
}

#[test]
fn a_middle_click_on_a_tab_asks_to_close_it() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let at = fixture.tab(1);

    fixture.click_with(at, MouseButton::Middle);

    assert_eq!(fixture.log, ["close 1"]);
    assert_eq!(fixture.titles(), ["main.rs", "notes.md"]);
    assert_eq!(fixture.bar().active(), Some(0));
}

#[test]
fn dragging_a_tab_to_the_front_moves_it_and_reports_the_move() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let from = fixture.tab(1);

    fixture.drag(from, point(AT.0 + 4, from.y));

    assert_eq!(fixture.titles(), ["lib.rs", "main.rs", "notes.md"]);
    assert_eq!(fixture.bar().active(), Some(0));
    assert_eq!(fixture.log, ["activate 1", "move 1 0"]);
}

#[test]
fn dragging_a_tab_to_the_end_passes_each_neighbor_once() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let from = fixture.tab(0);

    fixture.drag(from, point(AT.0 + 240, from.y));

    assert_eq!(fixture.titles(), ["lib.rs", "notes.md", "main.rs"]);
    assert_eq!(fixture.bar().active(), Some(2));
    // Moving the active tab is not a new activation.
    assert_eq!(fixture.log, ["move 0 2"]);
}

#[test]
fn a_press_that_hardly_moves_is_not_a_drag() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let from = fixture.tab(1);

    fixture.drag(from, point(from.x + 2, from.y));

    assert_eq!(fixture.titles(), DOCUMENTS);
    assert_eq!(fixture.log, ["activate 1"]);
}

#[test]
fn the_context_menu_closes_one_tab() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let at = fixture.tab(1);

    fixture.click_with(at, MouseButton::Right);

    assert!(fixture.menu_open());
    assert_eq!(
        fixture.menu_rows(),
        [
            ("_Close".to_string(), true),
            ("Close _Others".to_string(), true),
            ("Close to the _Right".to_string(), true),
        ]
    );

    fixture.choose(0);

    assert!(!fixture.menu_open());
    assert_eq!(fixture.log, ["close 1"]);
    assert_eq!(fixture.titles(), ["main.rs", "notes.md"]);
}

#[test]
fn close_others_asks_for_every_other_tab_from_the_right() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let at = fixture.tab(1);

    fixture.click_with(at, MouseButton::Right);
    fixture.choose(1);

    assert_eq!(fixture.log, ["close 2", "close 0", "activate 0"]);
    assert_eq!(fixture.titles(), ["lib.rs"]);
}

#[test]
fn close_to_the_right_asks_for_the_later_tabs_and_is_off_on_the_last() {
    let mut fixture = Fixture::new(&MANY[..4], 400);
    let at = fixture.tab(1);

    fixture.click_with(at, MouseButton::Right);
    fixture.choose(2);

    assert_eq!(fixture.log, ["close 3", "close 2"]);
    assert_eq!(fixture.titles(), ["main.rs", "lib.rs"]);

    let last = fixture.tab(1);

    fixture.click_with(last, MouseButton::Right);

    let rows = fixture.menu_rows();

    assert!(rows[1].1);
    assert!(!rows[2].1);

    fixture.key(Key::Escape, Modifiers::empty());

    assert!(!fixture.menu_open());
    assert_eq!(fixture.log, ["close 3", "close 2"]);
}

#[test]
fn overflowing_tabs_show_arrows_that_scroll_the_strip() {
    let mut fixture = Fixture::new(&MANY, 300);

    assert!(fixture.bar().overflows());
    assert!(fixture.bar().tab_rect(0).is_some());
    assert!(fixture.bar().tab_rect(5).is_none());

    let forward = fixture.arrow(1);

    fixture.click(forward);

    assert!(fixture.bar().tab_rect(0).is_none());
    assert!(fixture.bar().tab_rect(1).is_some());

    let back = fixture.arrow(0);

    fixture.click(back);
    fixture.click(back);

    assert!(fixture.bar().tab_rect(0).is_some());
    // Scrolling changes what shows, not the active tab.
    assert!(fixture.log.is_empty());
}

#[test]
fn the_tab_list_shows_every_tab_and_choosing_one_brings_it_into_sight() {
    let mut fixture = Fixture::new(&MANY, 300);
    let list = fixture.arrow(2);

    fixture.click(list);

    assert!(fixture.menu_open());

    let labels: Vec<String> = fixture
        .menu_rows()
        .into_iter()
        .map(|(label, _)| label)
        .collect();

    assert_eq!(labels, MANY);

    fixture.choose(5);

    assert_eq!(fixture.bar().active(), Some(5));
    assert_eq!(fixture.log, ["activate 5"]);

    // The chosen tab shows whole: its glyph can be clicked.
    let glyph = fixture.glyph(5);

    fixture.click(glyph);

    assert_eq!(fixture.log, ["activate 5", "close 5", "activate 4"]);
}

#[test]
fn the_wheel_scrolls_overflowing_tabs() {
    let mut fixture = Fixture::new(&MANY, 300);
    let at = fixture.tab(0);

    fixture
        .engine
        .dispatch(InputEvent::MouseMove { position: at }, &mut fixture.log);
    fixture
        .engine
        .dispatch(InputEvent::wheel(point(0, -1)), &mut fixture.log);
    fixture.frame();

    assert!(fixture.bar().tab_rect(0).is_none());
}

#[test]
fn the_keyboard_moves_between_tabs() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);

    assert!(fixture.engine.widgets().set_focus(fixture.tabs));
    fixture.frame();

    fixture.key(Key::Tab, Modifiers::CTRL);
    assert_eq!(fixture.bar().active(), Some(1));

    fixture.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    fixture.key(Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(fixture.bar().active(), Some(2));

    fixture.key(Key::Home, Modifiers::empty());
    assert_eq!(fixture.bar().active(), Some(0));

    fixture.key(Key::Left, Modifiers::empty());
    assert_eq!(fixture.bar().active(), Some(0));

    fixture.key(Key::Right, Modifiers::empty());
    fixture.key(Key::End, Modifiers::empty());
    assert_eq!(fixture.bar().active(), Some(2));

    assert_eq!(
        fixture.log,
        [
            "activate 1",
            "activate 0",
            "activate 2",
            "activate 0",
            "activate 1",
            "activate 2"
        ]
    );
}

#[test]
fn the_application_adds_activates_and_removes_tabs() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);

    let index = fixture.bar().add_tab("plan.md");

    assert_eq!(index, 3);
    assert_eq!(fixture.bar().active(), Some(0));

    fixture.bar().set_active(index);
    fixture.frame();
    assert_eq!(fixture.log, ["activate 3"]);

    // Removing the active tab activates its neighbor and says so.
    fixture.bar().remove_tab(3);
    fixture.frame();
    assert_eq!(fixture.log, ["activate 3", "activate 2"]);
    assert_eq!(fixture.bar().title(2), Some("notes.md"));
}

#[test]
fn the_page_fills_the_bar_under_the_tabs() {
    let mut fixture = Fixture::new(&DOCUMENTS, 400);
    let page = fixture.bar().page().unwrap();
    let widget = fixture.engine.widgets().get(page).unwrap();

    assert_eq!(widget.get_origin(), point(1, 26));
    assert_eq!(widget.get_size(), size(398, 133));
}
