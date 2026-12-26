// Rating Tests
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

//! Drives a rating in an engine with the pointer, keyboard, and a screen reader, and checks its
//! value, its events, and what it draws.

use std::time::Instant;

use pushrod::accessibility::{AccessAction, AccessActions, Role};
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::rating::{Rating, RatingCallbacks};

/// The values the callbacks reported.
#[derive(Default)]
struct Log {
    /// From `on_rating_change`.
    ratings: Vec<f64>,
    /// How often `on_value_change` ran.
    values: usize,
}

/// A window with one rating at (10, 10), whose star `n` (from 0) is centered at x = 28 + 30n.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window around a rating.
    fn new(rating: Rating) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(300, 100), 30);
        let id = engine.add_widget(rating.at(10, 10));

        engine.on_rating_change(id, |log: &mut Log, _ui, _id, value| log.ratings.push(value));
        engine.on_value_change(id, |log: &mut Log, _ui| log.values += 1);

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(300, 100)),
            log: Log::default(),
            id,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued.
    fn frame(&mut self) {
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(Instant::now(), &mut self.log);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

    /// Moves the pointer.
    fn hover(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
    }

    /// Clicks the left button at a point of the window.
    fn click(&mut self, position: Point) {
        self.hover(position);
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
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

    /// Returns the rating.
    fn rating(&mut self) -> &Rating {
        let id = self.id;

        self.engine.widgets().get_as::<Rating>(id).unwrap()
    }
}

/// Returns the point over a star, `dx` pixels from its center.
fn star(index: i32, dx: i32) -> Point {
    point(28 + 30 * index + dx, 28)
}

/// Returns how many pixels a rating fills black.
fn ink(rating: &Rating) -> u32 {
    let mut painter = RecordingPainter::default();

    rating.paint(&mut painter);
    painter
        .calls
        .iter()
        .map(|call| match call {
            PaintCall::FillRect(area, color) if *color == Color::BLACK => area.w,
            _ => 0,
        })
        .sum()
}

#[test]
fn a_new_rating_matches_the_mockup() {
    let rating = Rating::new(5);

    assert_eq!(rating.get_size(), size(152, 36));
    assert_eq!(rating.get_value(), 0.0);
    assert_eq!(ink(&rating), 0);

    let three = ink(&Rating::new(5).value(3.0));

    assert_eq!(three, 3 * ink(&Rating::new(1).value(1.0)));
    // A half fills about half a star.
    let half = ink(&Rating::new(1).value(0.5));

    assert!(half > three / 8 && half < three / 4, "{half} of {three}");
}

#[test]
fn hovering_previews_without_setting() {
    let mut fixture = Fixture::new(Rating::new(5).value(3.0));
    let three = ink(fixture.rating());

    fixture.hover(star(3, 0));
    assert_eq!(ink(fixture.rating()), three / 3 * 4);
    assert_eq!(fixture.rating().get_value(), 3.0);

    fixture.hover(point(250, 80));
    assert_eq!(ink(fixture.rating()), three);
    assert!(fixture.log.ratings.is_empty());
}

#[test]
fn a_click_sets_the_star_and_reports_it_once() {
    let mut fixture = Fixture::new(Rating::new(5).value(3.0));

    fixture.click(star(3, -10));
    fixture.click(star(3, 5));
    assert_eq!(fixture.rating().get_value(), 4.0);
    assert_eq!(fixture.log.ratings, [4.0]);
    assert_eq!(fixture.log.values, 1);
}

#[test]
fn half_steps_take_the_first_half_of_a_star() {
    let mut fixture = Fixture::new(Rating::new(5).half_steps(true));

    fixture.click(star(2, -5));
    assert_eq!(fixture.rating().get_value(), 2.5);
    fixture.click(star(2, 5));
    assert_eq!(fixture.rating().get_value(), 3.0);
    fixture.key(Key::Left);
    assert_eq!(fixture.log.ratings, [2.5, 3.0, 2.5]);
}

#[test]
fn keys_set_the_value_of_a_focused_rating() {
    let mut fixture = Fixture::new(Rating::new(5).value(3.0));
    let id = fixture.id;

    fixture.engine.widgets().set_focus(id);

    for key in [
        Key::Right,
        Key::Up,
        Key::Right,
        Key::Left,
        Key::Down,
        Key::Home,
        Key::Left,
        Key::End,
    ] {
        fixture.key(key);
    }

    assert_eq!(fixture.log.ratings, [4.0, 5.0, 4.0, 3.0, 0.0, 5.0]);
}

#[test]
fn a_read_only_rating_ignores_input() {
    let mut fixture = Fixture::new(Rating::new(5).value(2.0).read_only(true));
    let id = fixture.id;
    let two = ink(fixture.rating());

    fixture.hover(star(4, 0));
    assert_eq!(ink(fixture.rating()), two);
    fixture.click(star(4, 0));
    assert!(!fixture.engine.widgets().set_focus(id));
    fixture.key(Key::End);

    assert_eq!(fixture.rating().get_value(), 2.0);
    assert!(fixture.log.ratings.is_empty());

    let info = fixture.rating().accessibility();

    assert!(info.read_only);
    assert!(!info.actions.contains(AccessActions::SET_VALUE));
}

#[test]
fn a_disabled_rating_ignores_input() {
    let mut stars = Rating::new(5).value(2.0);

    stars.set_enabled(false);

    let mut fixture = Fixture::new(stars);

    fixture.click(star(4, 0));
    assert_eq!(fixture.rating().get_value(), 2.0);
    assert!(fixture.log.ratings.is_empty());
}

#[test]
fn a_screen_reader_hears_and_sets_the_value() {
    let mut fixture = Fixture::new(Rating::new(5).value(4.0));
    let id = fixture.id;
    let info = fixture.rating().accessibility();

    assert_eq!(info.role, Role::Slider);
    assert_eq!(info.value.as_deref(), Some("4 of 5"));

    assert!(fixture.engine.perform_access_action(
        id,
        AccessAction::SetValue(2.0),
        &mut fixture.log
    ));
    fixture.frame();

    assert_eq!(fixture.rating().get_value(), 2.0);
    assert_eq!(fixture.log.ratings, [2.0]);
    assert_eq!(fixture.log.values, 1);
}

#[test]
fn a_screen_reader_sets_whole_stars_without_half_steps() {
    let mut fixture = Fixture::new(Rating::new(5));
    let id = fixture.id;

    assert!(fixture.engine.perform_access_action(
        id,
        AccessAction::SetValue(2.5),
        &mut fixture.log
    ));
    fixture.frame();

    assert_eq!(fixture.rating().get_value(), 3.0);
    assert_eq!(fixture.log.ratings, [3.0]);
}

#[test]
fn a_right_to_left_rating_counts_from_the_right() {
    let mut fixture = Fixture::new(Rating::new(5));
    let id = fixture.id;

    fixture
        .engine
        .widgets()
        .set_widget_direction(id, Some(pushrod::layout::LayoutDirection::Rtl))
        .unwrap();
    fixture.frame();
    fixture.click(star(4, 0));
    assert_eq!(fixture.rating().get_value(), 1.0);
    fixture.key(Key::Left);
    assert_eq!(fixture.rating().get_value(), 2.0);
}

#[test]
fn values_and_stars_stay_in_range_and_are_properties() {
    let mut rating = Rating::new(0);

    assert_eq!(rating.get_max(), 1);
    rating.set_max(1000);
    assert_eq!(rating.get_max(), 100);

    let mut rating = Rating::new(5).value(9.0);

    assert_eq!(rating.get_value(), 5.0);
    rating.set_value(f64::NAN);
    rating.set_max(3);
    assert_eq!(rating.get_value(), 3.0);
    assert_eq!(rating.get_size(), size(92, 36));
    rating.set_value(-4.0);
    assert_eq!(rating.get_value(), 0.0);
    rating.set_value(1.3);
    assert_eq!(rating.get_value(), 1.5);

    for (name, value) in [
        ("max", PropertyValue::Int(10)),
        ("value", PropertyValue::Float(7.0)),
        ("half_steps", PropertyValue::Bool(true)),
        ("read_only", PropertyValue::Bool(true)),
    ] {
        assert!(rating.set_property(name, &value).unwrap(), "{name}");
        assert!(!rating.set_property(name, &value).unwrap(), "{name}");
    }

    assert!(
        rating
            .set_property("max", &PropertyValue::Bool(true))
            .is_err()
    );
}
