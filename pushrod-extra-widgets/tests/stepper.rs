// Stepper Tests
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

//! Drives a stepper in an engine with the pointer, keyboard, and wheel, and checks its value,
//! its arrows, and its buddies.

use std::time::{Duration, Instant};

use pushrod::backend::headless::{HeadlessBackend, PaintCall};
use pushrod::engine::Engine;
use pushrod::geometry::{Vector, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_extra_widgets::stepper::{Stepper, StepperBuddies};
use pushrod_widgets::text_field::TextField;

/// What the callback reported: the value after each `ValueChanged`.
type Log = Vec<f64>;

/// A window with a text field at (64, 13) and a stepper at (108, 13).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    now: Instant,
    field: WidgetId,
    stepper: WidgetId,
}

impl Fixture {
    /// Builds the window.
    ///
    /// # Arguments
    ///
    /// * `stepper` - The stepper to show.
    fn new(stepper: Stepper) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 100), 30);
        let field = engine.add_widget(TextField::new().at(64, 13).size(40, 26));
        let stepper = engine.add_widget(stepper.at(108, 13));

        engine.on_value_change(stepper, move |log: &mut Log, ui| {
            log.push(ui.get::<Stepper>(stepper).unwrap().get_value());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 100)),
            log: Log::new(),
            now: Instant::now(),
            field,
            stepper,
        };

        fixture.wait(0);
        fixture
    }

    /// Lets time pass, then draws a frame and delivers what it queued.
    fn wait(&mut self, millis: u64) {
        self.now += Duration::from_millis(millis);
        self.engine.widgets().draw_loop(&mut self.backend);
        self.engine.advance(self.now, &mut self.log);
        self.engine.widgets().draw_loop(&mut self.backend);
    }

    /// Sends one input event, then runs a frame.
    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.wait(0);
    }

    /// Returns one of the arrows.
    fn arrow(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.stepper, name).unwrap()
    }

    /// Moves to an arrow and presses the left button.
    fn press(&mut self, name: &str) {
        let y = if name == "up" { 19 } else { 33 };
        let position = point(115, y);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Releases the left button over an arrow.
    fn release(&mut self, name: &str) {
        let y = if name == "up" { 19 } else { 33 };

        self.send(InputEvent::MouseUp {
            position: point(115, y),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks an arrow.
    fn click(&mut self, name: &str) {
        self.press(name);
        self.release(name);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
    }

    /// Returns the stepper's value.
    fn value(&mut self) -> f64 {
        self.engine
            .widgets()
            .get_as::<Stepper>(self.stepper)
            .unwrap()
            .get_value()
    }

    /// Returns whether an arrow is enabled.
    fn enabled(&mut self, name: &str) -> bool {
        let id = self.arrow(name);

        self.engine.widgets().get(id).unwrap().is_enabled()
    }

    /// Repaints the arrows and returns how many focus outlines they drew: the dotted top
    /// edges, 10 pixels wide inside a 14 pixel arrow.
    fn outlines(&mut self) -> usize {
        for name in ["up", "down"] {
            let id = self.arrow(name);

            self.engine
                .widgets()
                .get_mut(id)
                .unwrap()
                .set_invalidated(true);
        }

        self.backend.painted.clear();
        self.wait(0);

        let edges = self.backend.painted.iter().flat_map(|(_, calls)| calls);

        // Each outline has a top and a bottom edge.
        edges
            .filter(|call| matches!(call, PaintCall::DitherOverlay(r, _) if r.w == 10 && r.h == 1))
            .count()
            / 2
    }

    /// Returns the field's text.
    fn text(&mut self) -> String {
        self.engine
            .widgets()
            .get_as::<TextField>(self.field)
            .unwrap()
            .text()
    }
}

#[test]
fn a_click_steps_once_and_reports_it() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(4.0));

    fixture.click("up");
    assert_eq!(fixture.value(), 5.0);

    fixture.click("down");
    fixture.click("down");
    assert_eq!(fixture.value(), 3.0);
    assert_eq!(fixture.log, vec![5.0, 4.0, 3.0]);
}

#[test]
fn holding_an_arrow_repeats_after_a_delay() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 100.0));

    fixture.press("up");
    assert_eq!(fixture.value(), 1.0);

    // The first tick only starts the clock.
    fixture.wait(10);
    fixture.wait(300);
    assert_eq!(fixture.value(), 1.0, "still within the delay");

    fixture.wait(110);
    assert_eq!(fixture.value(), 2.0);

    fixture.wait(100);
    assert_eq!(fixture.value(), 3.0);

    fixture.release("up");
    fixture.wait(1000);
    assert_eq!(fixture.value(), 3.0);
    assert_eq!(fixture.log, vec![1.0, 2.0, 3.0]);
}

#[test]
fn an_arrow_held_to_the_limit_is_disabled_and_not_left_inverted() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(9.0));

    fixture.press("up");
    fixture.wait(10);
    fixture.wait(2000);

    let up = fixture.arrow("up");

    assert_eq!(fixture.value(), 10.0);
    assert!(!fixture.enabled("up"));
    assert!(fixture.enabled("down"));
    assert!(
        !fixture
            .engine
            .widgets()
            .get(up)
            .unwrap()
            .state()
            .contains(VisualState::PRESSED)
    );
    assert_eq!(fixture.log, vec![10.0]);

    // Stepping down brings the arrow back, and it works again.
    fixture.release("up");
    fixture.click("down");
    assert!(fixture.enabled("up"));
    fixture.click("up");
    assert_eq!(fixture.value(), 10.0);
}

#[test]
fn the_arrows_at_the_limits_start_disabled() {
    let mut at_min = Fixture::new(Stepper::new(0.0, 10.0));

    assert!(at_min.enabled("up"));
    assert!(!at_min.enabled("down"));
    at_min.click("down");
    assert_eq!(at_min.value(), 0.0);
    assert!(at_min.log.is_empty());

    let mut empty = Fixture::new(Stepper::new(5.0, 5.0).wraps(true));

    assert!(!empty.enabled("up"));
    assert!(!empty.enabled("down"));
}

#[test]
fn a_wrapping_stepper_goes_round_with_both_arrows_enabled() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).step(4.0).value(8.0).wraps(true));

    assert!(fixture.enabled("up") && fixture.enabled("down"));

    // A step past the end stops at it first.
    fixture.click("up");
    assert_eq!(fixture.value(), 10.0);
    fixture.click("up");
    assert_eq!(fixture.value(), 0.0);
    fixture.click("down");
    assert_eq!(fixture.value(), 10.0);
}

#[test]
fn keys_and_the_wheel_step_and_fractions_do_not_drift() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 5.0).step(0.1));
    let stepper = fixture.stepper;

    assert!(fixture.engine.widgets().set_focus(stepper));
    fixture.key(Key::Up);
    fixture.key(Key::Up);
    fixture.key(Key::Up);
    assert_eq!(fixture.value(), 0.3);
    fixture.key(Key::Down);
    assert_eq!(fixture.value(), 0.2);
    fixture.key(Key::PageUp);
    assert_eq!(fixture.value(), 1.2);
    fixture.key(Key::PageDown);
    assert_eq!(fixture.value(), 0.2);

    fixture.send(InputEvent::MouseMove {
        position: point(115, 19),
    });
    fixture.send(InputEvent::Wheel {
        delta: point(0, 1),
        precise: Vector::new(0.0, 1.0),
    });
    assert_eq!(fixture.value(), 0.3);
}

#[test]
fn a_focused_stepper_outlines_its_arrows() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(4.0));

    assert_eq!(fixture.outlines(), 0);

    // A click focuses the stepper without showing the outline.
    fixture.click("up");
    assert_eq!(fixture.outlines(), 0);

    // Tab to the field, then back to the stepper.
    fixture.key(Key::Tab);
    assert_eq!(fixture.outlines(), 0);
    fixture.key(Key::Tab);
    assert_eq!(fixture.outlines(), 2);

    // A click hides it again.
    fixture.click("up");
    assert_eq!(fixture.outlines(), 0);
}

#[test]
fn tab_shows_the_outline_of_a_stepper_that_is_the_only_stop() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(4.0));
    let field = fixture.field;

    fixture
        .engine
        .widgets()
        .get_mut(field)
        .unwrap()
        .set_enabled(false);
    fixture.click("up");
    assert_eq!(fixture.outlines(), 0);

    fixture.key(Key::Tab);
    assert_eq!(fixture.outlines(), 2);
}

#[test]
fn a_disabled_stepper_does_not_step() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(4.0));
    let stepper = fixture.stepper;

    fixture
        .engine
        .widgets()
        .get_mut(stepper)
        .unwrap()
        .set_enabled(false);
    fixture.wait(0);
    assert!(!fixture.enabled("up") && !fixture.enabled("down"));
    fixture.click("up");
    assert_eq!(fixture.value(), 4.0);
}

#[test]
fn a_text_field_buddy_follows_and_is_followed() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(4.0));
    let (field, stepper) = (fixture.field, fixture.stepper);

    fixture.engine.buddy(stepper, field);
    assert_eq!(fixture.text(), "4");

    fixture.click("up");
    assert_eq!(fixture.text(), "5");

    let type_in = |fixture: &mut Fixture, text: &str| {
        fixture
            .engine
            .set_widget_property(field, "text", &PropertyValue::Text(text.into()))
            .unwrap();
        fixture.wait(0);
    };

    type_in(&mut fixture, "10");
    assert_eq!(fixture.value(), 10.0);
    assert!(!fixture.enabled("up"));

    // Text that is not a number leaves the value as it is.
    type_in(&mut fixture, "ten");
    assert_eq!(fixture.value(), 10.0);
    assert_eq!(fixture.text(), "ten");

    fixture.click("down");
    assert_eq!(fixture.text(), "9");
}

#[test]
fn numeric_buddies_share_the_value() {
    let mut fixture = Fixture::new(Stepper::new(0.0, 10.0).value(4.0));
    let stepper = fixture.stepper;
    let other = fixture
        .engine
        .add_widget(Stepper::new(0.0, 10.0).at(200, 13));

    fixture.wait(0);
    fixture.engine.buddy(stepper, other);
    fixture.click("up");

    let value = fixture
        .engine
        .widgets()
        .get_as::<Stepper>(other)
        .unwrap()
        .get_value();

    assert_eq!(value, 5.0);
}

#[test]
fn properties_and_setters_keep_the_range_and_value_legal() {
    let mut stepper = Stepper::new(10.0, f64::NAN).step(-2.0).value(500.0);

    assert_eq!(stepper.range(), (10.0, 100.0));
    assert_eq!(stepper.get_step(), 2.0);
    assert_eq!(stepper.get_value(), 100.0);

    stepper.set_step(0.0);
    stepper.set_value(f64::INFINITY);
    assert_eq!((stepper.get_step(), stepper.get_value()), (2.0, 100.0));

    stepper.set_range(20.0, 0.0);
    assert_eq!(stepper.range(), (0.0, 20.0));
    assert_eq!(stepper.get_value(), 20.0);

    for (name, value) in [
        ("min", PropertyValue::Float(1.0)),
        ("max", PropertyValue::Float(8.0)),
        ("step", PropertyValue::Float(3.0)),
        ("value", PropertyValue::Float(2.0)),
        ("wraps", PropertyValue::Bool(true)),
    ] {
        assert!(stepper.set_property(name, &value).unwrap(), "{name}");
        assert!(
            stepper
                .properties()
                .iter()
                .any(|p| p.name == name && p.value == value),
            "{name}"
        );
    }

    assert!(
        stepper
            .set_property("value", &PropertyValue::Bool(true))
            .is_err()
    );
}
