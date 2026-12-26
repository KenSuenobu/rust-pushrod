// Dial Tests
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

//! Drives a dial in an engine with the pointer, keyboard, and wheel, and checks its value, its
//! events, and what it draws.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, Vector, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dial::Dial;

/// What the callbacks reported: each event's name and the value then.
type Log = Vec<(&'static str, f64)>;

/// The center of the circle of a dial at (10, 10) that shows its value.
const CENTER: Point = Point { x: 54, y: 54 };

/// A window with one dial at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    dial: WidgetId,
}

impl Fixture {
    /// Builds the window.
    ///
    /// # Arguments
    ///
    /// * `dial` - The dial to show; its value is shown, so the circle is at [`CENTER`].
    fn new(dial: Dial) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(200, 150), 30);
        let dial = engine.add_widget(dial.show_value(true).at(10, 10));

        engine.on_value_change(dial, move |log: &mut Log, ui| {
            log.push(("changed", ui.get::<Dial>(dial).unwrap().get_value()));
        });
        engine.on_editing_finished(dial, move |log: &mut Log, ui| {
            log.push(("finished", ui.get::<Dial>(dial).unwrap().get_value()));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(200, 150)),
            log: Log::new(),
            dial,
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

    /// Presses the left button at a point of the window.
    fn press(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Moves the pointer.
    fn drag(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
    }

    /// Releases the left button.
    fn release(&mut self, position: Point) {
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

    /// Turns the wheel over the dial.
    fn wheel(&mut self, steps: i32) {
        self.send(InputEvent::MouseMove { position: CENTER });
        self.send(InputEvent::Wheel {
            delta: point(0, steps),
            precise: Vector::new(0.0, steps as f32),
        });
    }

    /// Gives the dial the keyboard.
    fn focus(&mut self) {
        let dial = self.dial;

        assert!(self.engine.widgets().set_focus(dial));
    }

    /// Returns the dial's value.
    fn value(&mut self) -> f64 {
        self.engine
            .widgets()
            .get_as::<Dial>(self.dial)
            .unwrap()
            .get_value()
    }
}

/// Returns what a dial paints.
fn painted(dial: &Dial) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    dial.paint(&mut painter);
    painter.calls
}

/// Returns the lines of one color that a dial paints.
fn lines(dial: &Dial, ink: Color) -> Vec<(Point, Point)> {
    painted(dial)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Line(from, to, color) if color == ink => Some((from, to)),
            _ => None,
        })
        .collect()
}

/// The color of the notches.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

#[test]
fn dragging_up_and_down_turns_it_and_release_finishes() {
    let mut fixture = Fixture::new(Dial::new(0.0, 100.0).value(30.0));

    fixture.press(CENTER);
    assert!(fixture.log.is_empty(), "a press alone changes nothing");

    // 200 pixels is the whole range.
    fixture.drag(point(54, 14));
    assert_eq!(fixture.value(), 50.0);
    fixture.drag(point(54, 34));
    assert_eq!(fixture.value(), 40.0);
    fixture.release(point(54, 34));

    assert_eq!(
        fixture.log,
        vec![("changed", 50.0), ("changed", 40.0), ("finished", 40.0)]
    );

    // The pointer is let go.
    fixture.drag(point(54, 4));
    assert_eq!(fixture.value(), 40.0);
}

#[test]
fn small_movements_add_up_and_ends_hold() {
    let mut fixture = Fixture::new(Dial::new(0.0, 10.0).value(5.0));

    // Each pixel is a twentieth of a step.
    fixture.press(CENTER);
    for y in (34..54).rev() {
        fixture.drag(point(54, y));
    }
    assert_eq!(fixture.value(), 6.0);

    // Past the top, then back: it turns again at once.
    fixture.drag(point(54, -600));
    assert_eq!(fixture.value(), 10.0);
    fixture.drag(point(54, -560));
    assert_eq!(fixture.value(), 8.0);
}

#[test]
fn a_click_that_turns_nothing_reports_nothing() {
    let mut fixture = Fixture::new(Dial::new(0.0, 100.0).value(30.0));

    fixture.press(CENTER);
    fixture.release(CENTER);

    assert!(fixture.log.is_empty());
}

#[test]
fn dragging_around_the_rim_follows_the_pointer_round_the_center() {
    let mut fixture = Fixture::new(Dial::new(0.0, 270.0).value(100.0));

    // From the top of the rim a quarter turn clockwise: 90 of 270 degrees.
    fixture.press(point(54, 24));
    fixture.drag(point(84, 54));
    assert_eq!(fixture.value(), 190.0);

    // And back to the left of the center, half a turn anticlockwise in two moves.
    fixture.drag(point(54, 24));
    fixture.drag(point(24, 54));
    assert_eq!(fixture.value(), 10.0);
    fixture.release(point(24, 54));

    assert_eq!(fixture.log.last(), Some(&("finished", 10.0)));
}

#[test]
fn crossing_the_gap_at_the_bottom_does_not_jump() {
    let mut fixture = Fixture::new(Dial::new(0.0, 270.0).value(250.0));

    // From the lower right, clockwise across the bottom to the lower left.
    fixture.press(point(75, 75));
    fixture.drag(point(33, 75));

    assert_eq!(fixture.value(), 270.0);
}

#[test]
fn a_wrapping_dial_rolls_over_both_ways() {
    let mut fixture = Fixture::new(Dial::new(0.0, 360.0).wrapping(true).value(350.0));

    // Clockwise past the top.
    fixture.press(point(44, 24));
    fixture.drag(point(64, 24));
    let value = fixture.value();

    assert!(value > 0.0 && value < 40.0, "{value}");
    fixture.drag(point(44, 24));
    assert_eq!(fixture.value(), 350.0);
    fixture.release(point(44, 24));

    fixture.focus();
    for _ in 0..10 {
        fixture.key(Key::Up);
    }
    assert_eq!(fixture.value(), 0.0);
    fixture.key(Key::Down);
    assert_eq!(fixture.value(), 359.0);
    fixture.key(Key::End);
    assert_eq!(fixture.value(), 359.0);
    fixture.key(Key::Home);
    assert_eq!(fixture.value(), 0.0);
}

#[test]
fn a_wrapping_dial_visits_every_step_that_does_not_divide_the_range() {
    let mut fixture = Fixture::new(Dial::new(0.0, 100.0).wrapping(true).step(30.0));

    fixture.focus();
    for (key, value) in [
        (Key::Up, 30.0),
        (Key::Up, 60.0),
        (Key::Up, 90.0),
        (Key::Up, 0.0),
        (Key::Down, 90.0),
        (Key::Home, 0.0),
        (Key::End, 90.0),
    ] {
        fixture.key(key);
        assert_eq!(fixture.value(), value, "{key:?}");
    }

    fixture.wheel(1);
    assert_eq!(fixture.value(), 0.0);
    fixture.wheel(-1);
    assert_eq!(fixture.value(), 90.0);
}

#[test]
fn keys_and_the_wheel_step_within_the_range() {
    let mut fixture = Fixture::new(Dial::new(0.0, 100.0).value(50.0).step(2.0));

    fixture.focus();
    for (key, value) in [
        (Key::Up, 52.0),
        (Key::Right, 54.0),
        (Key::Down, 52.0),
        (Key::Left, 50.0),
        (Key::PageUp, 70.0),
        (Key::PageDown, 50.0),
        (Key::End, 100.0),
        (Key::Up, 100.0),
        (Key::Home, 0.0),
        (Key::PageDown, 0.0),
    ] {
        fixture.key(key);
        assert_eq!(fixture.value(), value, "{key:?}");
    }

    fixture.wheel(1);
    assert_eq!(fixture.value(), 2.0);
    fixture.wheel(-1);
    assert_eq!(fixture.value(), 0.0);

    // Ten changes by key and two by wheel; the two keys at an end reported nothing, and no
    // drag finished.
    assert_eq!(fixture.log.len(), 10);
    assert!(fixture.log.iter().all(|(name, _)| *name == "changed"));
}

#[test]
fn outline_mode_reports_the_value_once_on_release() {
    let mut fixture = Fixture::new(Dial::new(0.0, 100.0));

    fixture.engine.set_drawing_mode(DrawingMode::Outline);
    fixture.press(CENTER);
    fixture.drag(point(54, 34));
    fixture.drag(point(54, 14));
    assert_eq!(fixture.value(), 20.0);
    assert!(fixture.log.is_empty());

    fixture.release(point(54, 14));
    assert_eq!(fixture.log, vec![("changed", 20.0), ("finished", 20.0)]);
}

#[test]
fn a_disabled_dial_does_not_turn() {
    let mut fixture = Fixture::new(Dial::new(0.0, 100.0).value(30.0));
    let dial = fixture.dial;

    fixture
        .engine
        .widgets()
        .get_mut(dial)
        .unwrap()
        .set_enabled(false);
    fixture.press(CENTER);
    fixture.drag(point(54, 14));
    fixture.release(point(54, 14));
    fixture.wheel(3);

    assert_eq!(fixture.value(), 30.0);
    assert!(fixture.log.is_empty());
}

#[test]
fn values_are_limited_snapped_and_repaired() {
    let mut dial = Dial::new(100.0, 0.0).step(30.0);

    assert_eq!(dial.range(), (0.0, 100.0));
    dial.set_value(44.0);
    assert_eq!(dial.get_value(), 30.0);
    // The largest value is reachable even off the step.
    dial.set_value(99.0);
    assert_eq!(dial.get_value(), 100.0);
    dial.set_value(f64::NAN);
    assert_eq!(dial.get_value(), 100.0);
    dial.set_step(-1.0);
    dial.set_value(12.5);
    assert_eq!((dial.get_step(), dial.get_value()), (0.0, 12.5));
    dial.set_range(f64::NAN, f64::INFINITY);
    assert_eq!(dial.range(), (0.0, 100.0));

    let angle = Dial::new(0.0, 360.0).wrapping(true);

    assert_eq!(angle.value(360.0).get_value(), 0.0);
    assert_eq!(
        Dial::new(-180.0, 180.0)
            .wrapping(true)
            .value(190.0)
            .get_value(),
        -170.0
    );
    assert_eq!(
        Dial::new(5.0, 5.0).wrapping(true).value(9.0).get_value(),
        5.0
    );

    let wide = Dial::new(f64::MIN, f64::MAX).value(1.0e300);

    assert!(wide.get_value().is_finite());
    assert!(!painted(&wide).is_empty());
}

#[test]
fn it_draws_the_circle_notches_indicator_and_value_of_the_mockup() {
    let dial = Dial::new(0.0, 100.0)
        .value(50.0)
        .show_value(true)
        .prefix("Volume");

    // Eleven notches, the middle one straight up from the center at (44, 44).
    let notches = lines(&dial, DARK);

    assert_eq!(notches.len(), 11);
    assert_eq!(notches[5], (point(44, 7), point(44, 3)));

    // Halfway, the indicator points straight up, three pixels wide.
    assert_eq!(
        lines(&dial, Color::BLACK),
        vec![
            (point(43, 44), point(43, 15)),
            (point(44, 44), point(44, 15)),
            (point(45, 44), point(45, 15)),
        ]
    );
    assert!(painted(&dial).iter().any(|call| matches!(
        call,
        PaintCall::Text(area, text, _) if text == "Volume 50" && area.y == 88
    )));
    assert_eq!(dial.focus_rect(), Some(Rect::new(0, 0, 89, 89)));

    let plain = Dial::new(0.0, 100.0).notches(0);

    assert!(lines(&plain, DARK).is_empty());
    assert!(
        !painted(&plain)
            .iter()
            .any(|call| matches!(call, PaintCall::Text(..)))
    );
}

#[test]
fn properties_read_and_set_the_dial() {
    let mut dial = Dial::new(0.0, 100.0);

    for (name, value) in [
        ("max", PropertyValue::Float(10.0)),
        ("value", PropertyValue::Float(4.0)),
        ("step", PropertyValue::Float(2.0)),
        ("wrapping", PropertyValue::Bool(true)),
        ("notches", PropertyValue::Int(-3)),
        ("show_value", PropertyValue::Bool(true)),
        ("prefix", PropertyValue::Text("Pan".into())),
    ] {
        assert!(dial.set_property(name, &value).unwrap(), "{name}");
    }

    assert_eq!(dial.range(), (0.0, 10.0));
    assert_eq!(dial.get_value(), 4.0);
    assert_eq!(dial.get_notches(), 0);
    assert!(dial.is_wrapping() && dial.shows_value());
    assert_eq!(dial.get_prefix(), "Pan");
    assert!(dial.properties().iter().any(|p| p.name == "notches"));
    assert!(
        dial.set_property("value", &PropertyValue::Text("x".into()))
            .is_err()
    );
}
