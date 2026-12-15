// Breadcrumb Bar Tests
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

//! Tests that drive a breadcrumb bar through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn (which arranges the parts), and
//! the queued events reach the callbacks.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::direction::LayoutDirection;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::breadcrumb_bar::{BreadcrumbBar, BreadcrumbBarCallbacks, Crumb};
use pushrod_widgets::menu::{Menu, MenuItem};

/// The path used by the mockup.
const PATH: [&str; 4] = ["ContactDialog", "Column", "Row", "Spacer1"];

/// The window's width and height.
const WINDOW: (u32, u32) = (420, 200);

/// A window holding a breadcrumb bar at (10, 10), with the events it reported.
struct Fixture {
    engine: Engine<Vec<String>>,
    backend: HeadlessBackend,
    log: Vec<String>,
    bar: WidgetId,
}

impl Fixture {
    /// Builds the window, with siblings for the "Row" level, and draws it.
    ///
    /// # Arguments
    ///
    /// * `width` - The bar's width.
    fn new(width: u32) -> Self {
        let mut engine: Engine<Vec<String>> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let bar = engine.add_widget(
            BreadcrumbBar::new(PATH)
                .siblings(2, ["Row", "Button_Bar", "Footer"])
                .at(10, 10)
                .size(width, 24),
        );

        engine.on_segment_activate(bar, |log: &mut Vec<String>, _ui, _id, index| {
            log.push(format!("segment {index}"));
        });
        engine.on_sibling_choose(bar, |log: &mut Vec<String>, _ui, _id, level, item| {
            log.push(format!("sibling {level} {item}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Vec::new(),
            bar,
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
    fn bar(&mut self) -> &mut BreadcrumbBar {
        self.engine
            .widgets()
            .get_as_mut::<BreadcrumbBar>(self.bar)
            .unwrap()
    }

    /// Returns the middle of something the bar shows, in window coordinates.
    ///
    /// # Arguments
    ///
    /// * `crumb` - What to find.
    fn at(&mut self, crumb: Crumb) -> Point {
        let rect = self.bar().layout().rect_of(crumb).unwrap();

        point(
            10 + rect.x + rect.w as i32 / 2,
            10 + rect.y + rect.h as i32 / 2,
        )
    }

    /// Clicks the left button at a window position.
    ///
    /// # Arguments
    ///
    /// * `position` - Where.
    fn click_at(&mut self, position: Point) {
        self.engine
            .dispatch(InputEvent::MouseMove { position }, &mut self.log);

        for event in [
            InputEvent::MouseDown {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
            InputEvent::MouseUp {
                position,
                button: MouseButton::Left,
                clicks: 1,
            },
        ] {
            self.engine.dispatch(event, &mut self.log);
            self.frame();
        }
    }

    /// Clicks something the bar shows.
    ///
    /// # Arguments
    ///
    /// * `crumb` - What to click.
    fn click(&mut self, crumb: Crumb) {
        let position = self.at(crumb);

        self.click_at(position);
    }

    /// Presses a key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key.
    fn key(&mut self, key: Key) {
        self.engine.dispatch(
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers::empty(),
                repeat: false,
            },
            &mut self.log,
        );
        self.frame();
    }

    /// Gives the bar the keyboard focus.
    fn focus(&mut self) {
        assert!(self.engine.widgets().set_focus(self.bar));
        self.frame();
    }

    /// Returns whether the bar's menu is open.
    fn menu_open(&mut self) -> bool {
        let menu = self.bar().menu().unwrap();

        self.engine.widgets().is_popup_open(menu)
    }

    /// Returns the labels in the menu, without their padding.
    fn menu_labels(&mut self) -> Vec<String> {
        let menu = self.bar().menu().unwrap();
        let cache = self.engine.widgets();
        let items = cache.get_as::<Menu>(menu).unwrap().items();

        items
            .into_iter()
            .map(|id| {
                let item = cache.get_as::<MenuItem>(id).unwrap();

                item.get_text().trim_end().to_string()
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

        self.click_at(point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        ));
    }
}

#[test]
fn clicking_a_link_segment_reports_its_index() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Segment(1));

    assert_eq!(fixture.log, ["segment 1"]);
}

#[test]
fn the_current_location_is_not_a_link() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Segment(3));

    assert!(fixture.log.is_empty());
}

#[test]
fn releasing_away_from_the_pressed_segment_does_nothing() {
    let mut fixture = Fixture::new(400);
    let from = fixture.at(Crumb::Segment(0));

    for event in [
        InputEvent::MouseMove { position: from },
        InputEvent::MouseDown {
            position: from,
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseUp {
            position: point(from.x, from.y + 60),
            button: MouseButton::Left,
            clicks: 1,
        },
    ] {
        fixture.engine.dispatch(event, &mut fixture.log);
    }

    fixture.frame();

    assert!(fixture.log.is_empty());
}

#[test]
fn a_separator_opens_its_level_and_choosing_reports_it() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(2));
    assert!(fixture.menu_open());
    // The underscore is doubled so it is drawn, not read as a mnemonic marker.
    assert_eq!(fixture.menu_labels(), ["Row", "Button__Bar", "Footer"]);

    fixture.choose(2);

    assert!(!fixture.menu_open());
    assert_eq!(fixture.log, ["sibling 2 2"]);

    // Reopened, nothing is left checked, and Escape chooses nothing.
    fixture.click(Crumb::Separator(2));
    fixture.key(Key::Escape);

    assert!(!fixture.menu_open());
    assert_eq!(fixture.log, ["sibling 2 2"]);
}

#[test]
fn the_menu_opens_below_the_bar_beside_its_separator() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(2));

    let menu = fixture.bar().menu().unwrap();
    let separator = fixture.bar().layout().rect_of(Crumb::Separator(2)).unwrap();
    let origin = fixture.engine.widgets().absolute_origin(menu);

    assert_eq!(origin, point(10 + separator.x + 2 - 13, 10 + 24 + 2));
    assert!(fixture.engine.widgets().get(menu).unwrap().get_size().w >= 138);
}

#[test]
fn pressing_the_separator_again_closes_the_menu() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(2));
    fixture.click(Crumb::Separator(2));

    assert!(!fixture.menu_open());
    assert!(fixture.log.is_empty());
}

#[test]
fn a_separator_with_nothing_to_list_opens_nothing() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(1));

    assert!(!fixture.menu_open());
}

#[test]
fn a_press_outside_closes_the_menu_without_choosing() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(2));
    fixture.click_at(point(400, 190));

    assert!(!fixture.menu_open());
    assert!(fixture.log.is_empty());
}

#[test]
fn a_narrow_bar_collapses_leading_segments_into_a_menu() {
    let mut fixture = Fixture::new(180);
    let hidden = fixture.bar().layout().hidden;

    assert!(hidden >= 1);

    fixture.click(Crumb::Overflow);
    assert!(fixture.menu_open());
    assert_eq!(fixture.menu_labels(), PATH[..hidden]);

    fixture.choose(0);

    assert_eq!(fixture.log, ["segment 0"]);
}

#[test]
fn the_keyboard_moves_between_segments_and_activates() {
    let mut fixture = Fixture::new(400);

    fixture.focus();
    assert_eq!(fixture.bar().cursor(), Crumb::Segment(3));

    // Return on the current location does nothing.
    fixture.key(Key::Return);
    assert!(fixture.log.is_empty());

    fixture.key(Key::Left);
    fixture.key(Key::Left);
    fixture.key(Key::Return);
    fixture.key(Key::Right);
    fixture.key(Key::Char(' '));

    assert_eq!(fixture.log, ["segment 1", "segment 2"]);

    // The ends stop.
    for _ in 0..6 {
        fixture.key(Key::Left);
    }

    assert_eq!(fixture.bar().cursor(), Crumb::Segment(0));
}

#[test]
fn down_opens_the_level_menu_and_the_keyboard_chooses() {
    let mut fixture = Fixture::new(400);

    fixture.focus();
    fixture.key(Key::Left);
    fixture.key(Key::Down);
    assert!(fixture.menu_open());

    // Left and Right bubbling up from the menu leave the bar's cursor alone.
    fixture.key(Key::Left);
    assert_eq!(fixture.bar().cursor(), Crumb::Segment(2));

    fixture.key(Key::Down);
    fixture.key(Key::Down);
    fixture.key(Key::Return);

    assert!(!fixture.menu_open());
    assert_eq!(fixture.log, ["sibling 2 1"]);
}

#[test]
fn the_keyboard_reaches_the_collapsed_segments() {
    let mut fixture = Fixture::new(180);

    fixture.focus();

    for _ in 0..4 {
        fixture.key(Key::Left);
    }

    assert_eq!(fixture.bar().cursor(), Crumb::Overflow);

    fixture.key(Key::Return);
    fixture.key(Key::Down);
    fixture.key(Key::Return);

    assert_eq!(fixture.log, ["segment 0"]);
}

#[test]
fn replacing_the_path_closes_the_menu() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(2));
    fixture.bar().set_segments(["ContactDialog", "Column"]);
    fixture.frame();

    assert!(!fixture.menu_open());
    assert!(fixture.log.is_empty());
}

#[test]
fn replacing_a_levels_items_closes_its_menu() {
    let mut fixture = Fixture::new(400);

    fixture.click(Crumb::Separator(2));

    // Another level's items leave the menu alone.
    fixture.bar().set_siblings(1, ["Column"]);
    fixture.frame();
    assert!(fixture.menu_open());

    fixture.bar().set_siblings(2, ["Footer", "Row"]);
    fixture.frame();

    assert!(!fixture.menu_open());
    assert!(fixture.log.is_empty());

    // Reopened, the menu lists the new items.
    fixture.click(Crumb::Separator(2));
    assert_eq!(fixture.menu_labels(), ["Footer", "Row"]);
}

#[test]
fn a_screen_reader_is_told_where_the_keyboard_is() {
    let mut fixture = Fixture::new(180);

    fixture.focus();
    assert_eq!(
        fixture.bar().accessibility().value.as_deref(),
        Some("Spacer1")
    );

    for _ in 0..4 {
        fixture.key(Key::Left);
    }

    assert_eq!(
        fixture.bar().accessibility().value.as_deref(),
        Some("\u{2026}")
    );
}

#[test]
fn a_right_to_left_bar_runs_from_the_right_and_swaps_the_arrows() {
    let mut fixture = Fixture::new(400);

    fixture.engine.set_layout_direction(LayoutDirection::Rtl);
    fixture.frame();

    let first = fixture.bar().layout().rect_of(Crumb::Segment(0)).unwrap();

    assert_eq!(first.x + first.w as i32, 400);

    fixture.focus();
    fixture.key(Key::Right);
    fixture.key(Key::Return);

    assert_eq!(fixture.log, ["segment 2"]);
}
