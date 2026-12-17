// Drag Value Tests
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

//! Tests that drive a drag value through a headless engine, frame by frame, the way
//! `Engine::run` does: input is dispatched, the frame is drawn, and the queued events reach the
//! callbacks.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::pointer::PointerShape;
use pushrod::registry::{Properties, PropertyValue, WidgetRegistry};
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::drag_value::DragValue;

/// What the callbacks saw.
#[derive(Debug, Default)]
struct Log {
    /// One entry per event: `"changed <value>"` or `"finished <value>"`.
    events: Vec<String>,
}

/// A window with a drag value at (10, 10), 90 by 24, and another to move the focus to.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    id: WidgetId,
    other: WidgetId,
}

impl Fixture {
    /// Builds the window around a drag value.
    ///
    /// # Arguments
    ///
    /// * `value` - The drag value to show.
    fn new(value: DragValue) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(320, 120), 30);
        let id = engine.add_widget(value.at(10, 10));
        let other = engine.add_widget(DragValue::new(0.0).at(200, 10));

        engine.on_value_change(id, move |log: &mut Log, ui| {
            let value = ui
                .get::<DragValue>(id)
                .map_or(f64::NAN, DragValue::get_value);

            log.events.push(format!("changed {value}"));
        });
        engine.on_editing_finished(id, move |log: &mut Log, ui| {
            let value = ui
                .get::<DragValue>(id)
                .map_or(f64::NAN, DragValue::get_value);

            log.events.push(format!("finished {value}"));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(320, 120)),
            log: Log::default(),
            id,
            other,
        };

        fixture.frame();
        fixture
    }

    /// Draws a frame and delivers what it queued, as one turn of `Engine::run`.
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

    /// Presses the left button `x` pixels from the box's left edge, at its middle height.
    fn press(&mut self, x: i32) {
        self.send(InputEvent::MouseMove {
            position: point(10 + x, 22),
        });
        self.send(InputEvent::MouseDown {
            position: point(10 + x, 22),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Moves the pointer to `x` pixels from the box's left edge.
    fn drag_to(&mut self, x: i32) {
        self.send(InputEvent::MouseMove {
            position: point(10 + x, 22),
        });
    }

    /// Releases the left button at `x` pixels from the box's left edge.
    fn release(&mut self, x: i32) {
        self.send(InputEvent::MouseUp {
            position: point(10 + x, 22),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks without moving.
    fn click(&mut self) {
        self.press(40);
        self.release(40);
    }

    /// Presses a key with modifiers.
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Types text.
    fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(text.to_string()));
    }

    /// Returns the drag value.
    fn widget(&mut self) -> &DragValue {
        let id = self.id;

        self.engine.widgets().get_as::<DragValue>(id).unwrap()
    }
}

#[test]
fn dragging_right_raises_the_value_by_the_speed_per_pixel() {
    let mut f = Fixture::new(DragValue::new(120.0));

    f.press(40);
    f.drag_to(57);

    assert!(f.widget().is_dragging());
    assert_eq!(f.widget().get_value(), 137.0);

    f.release(57);

    assert!(!f.widget().is_dragging());
    assert_eq!(f.log.events.last().unwrap(), "finished 137");
    assert!(f.log.events.iter().any(|e| e == "changed 137"));
}

#[test]
fn dragging_left_lowers_the_value_and_the_range_holds() {
    let mut f = Fixture::new(DragValue::new(5.0).range(0.0, 10.0));

    f.press(40);
    f.drag_to(30);

    assert_eq!(f.widget().get_value(), 0.0);

    f.drag_to(80);

    assert_eq!(f.widget().get_value(), 10.0);

    // Back past the end: the value follows from the limit, not from where it would have been.
    f.drag_to(79);

    assert_eq!(f.widget().get_value(), 9.0);
}

#[test]
fn shift_is_fine_and_ctrl_is_coarse() {
    let mut f = Fixture::new(DragValue::new(0.0).decimals(1));

    f.press(40);
    f.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    f.drag_to(60);

    // Twenty pixels at a tenth of the speed.
    assert_eq!(f.widget().get_value(), 2.0);

    f.send(InputEvent::ModifiersChanged(Modifiers::CTRL));
    f.drag_to(61);

    assert_eq!(f.widget().get_value(), 12.0);
}

#[test]
fn slow_drags_add_up_below_the_rounding() {
    let mut f = Fixture::new(DragValue::new(0.0).speed(0.25));

    f.press(40);

    for x in 41..=50 {
        f.drag_to(x);
    }

    // Ten pixels at 0.25 is 2.5, rounded to a whole number.
    assert_eq!(f.widget().get_value(), 3.0);
}

#[test]
fn a_wobble_inside_the_threshold_is_still_a_click() {
    let mut f = Fixture::new(DragValue::new(7.0));

    f.press(40);
    f.drag_to(42);
    f.release(42);

    assert!(f.widget().is_typing());
    assert_eq!(f.widget().get_value(), 7.0);
    assert!(f.log.events.is_empty());
}

#[test]
fn clicking_types_a_value_and_return_commits_arithmetic() {
    let mut f = Fixture::new(DragValue::new(120.0));

    f.click();

    assert!(f.widget().is_typing());
    assert_eq!(f.widget().typed_text(), Some("120"));

    for _ in 0..3 {
        f.key(Key::Backspace, Modifiers::empty());
    }

    f.type_text("12*4+2");
    f.key(Key::Return, Modifiers::empty());

    assert!(!f.widget().is_typing());
    assert_eq!(f.widget().get_value(), 50.0);
    assert_eq!(f.log.events, vec!["changed 50", "finished 50"]);
}

#[test]
fn escape_restores_the_old_value() {
    let mut f = Fixture::new(DragValue::new(120.0));

    f.click();
    f.type_text("9");
    f.key(Key::Escape, Modifiers::empty());

    assert!(!f.widget().is_typing());
    assert_eq!(f.widget().get_value(), 120.0);
    assert!(f.log.events.is_empty());
}

#[test]
fn nonsense_keeps_the_old_value_and_typed_numbers_are_clamped() {
    let mut f = Fixture::new(DragValue::new(5.0).range(0.0, 10.0));

    f.click();
    f.type_text("x");
    f.key(Key::Return, Modifiers::empty());

    assert_eq!(f.widget().get_value(), 5.0);
    assert_eq!(f.log.events, vec!["finished 5"]);

    f.log.events.clear();
    f.click();
    f.key(Key::Backspace, Modifiers::empty());
    f.type_text("99");
    f.key(Key::Return, Modifiers::empty());

    assert_eq!(f.widget().get_value(), 10.0);
}

#[test]
fn leaving_the_box_commits_what_was_typed() {
    let mut f = Fixture::new(DragValue::new(1.0));
    let other = f.other;

    f.click();
    f.key(Key::Backspace, Modifiers::empty());
    f.type_text("42");

    assert!(f.engine.widgets().set_focus(other));
    f.frame();

    assert!(!f.widget().is_typing());
    assert_eq!(f.widget().get_value(), 42.0);
}

#[test]
fn arrow_keys_step_and_return_starts_typing() {
    let mut f = Fixture::new(DragValue::new(10.0).speed(2.0));

    f.click();
    f.key(Key::Escape, Modifiers::empty());
    f.key(Key::Right, Modifiers::empty());
    f.key(Key::Up, Modifiers::CTRL);
    f.key(Key::Left, Modifiers::SHIFT);
    f.key(Key::Down, Modifiers::empty());

    // +2, +20, -0.2 (never below one decimal place, so -1), -2.
    assert_eq!(f.widget().get_value(), 29.0);

    f.key(Key::Return, Modifiers::empty());

    assert!(f.widget().is_typing());
}

#[test]
fn decimals_round_what_is_shown() {
    let mut f = Fixture::new(DragValue::new(0.256).decimals(2).suffix(" %"));

    assert_eq!(f.widget().get_value(), 0.26);
    assert_eq!(f.widget().text(), "0.26 %");

    f.click();

    assert_eq!(f.widget().typed_text(), Some("0.26"));
}

#[test]
fn the_pointer_is_a_horizontal_resize_arrow_until_typing() {
    let mut f = Fixture::new(DragValue::new(1.0));

    assert_eq!(
        f.widget().pointer_shape(point(5, 5)),
        Some(PointerShape::ResizeEW)
    );

    f.click();

    assert_eq!(
        f.widget().pointer_shape(point(5, 5)),
        Some(PointerShape::Text)
    );
}

#[test]
fn bad_settings_are_repaired() {
    let widget = DragValue::new(f64::NAN)
        .range(10.0, f64::NAN)
        .speed(-1.0)
        .decimals(200);

    assert_eq!(widget.get_range(), (10.0, 1_000_000_000.0));
    assert_eq!(widget.get_value(), 10.0);
    assert_eq!(widget.get_speed(), 1.0);
    assert_eq!(widget.get_decimals(), 10);
}

#[test]
fn properties_round_trip() {
    let mut widget = DragValue::new(5.0);

    assert!(
        widget
            .set_property("value", &PropertyValue::Float(7.0))
            .unwrap()
    );
    assert!(
        !widget
            .set_property("value", &PropertyValue::Float(7.0))
            .unwrap()
    );
    widget.set_property("max", &PropertyValue::Int(6)).unwrap();
    widget
        .set_property("prefix", &PropertyValue::Text("X".into()))
        .unwrap();
    widget
        .set_property("decimals", &PropertyValue::Int(2))
        .unwrap();

    assert_eq!(widget.get_value(), 6.0);
    assert_eq!(widget.get_prefix(), "X");
    assert!(
        widget
            .set_property("decimals", &PropertyValue::Int(11))
            .is_err()
    );
    assert!(
        widget
            .set_property("nonsense", &PropertyValue::Int(1))
            .is_err()
    );
}

#[test]
fn it_is_registered_as_extra_drag_value() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);
    pushrod_extra_widgets::register(&mut registry);

    let made = registry
        .create(
            "extra.drag_value",
            &Properties::new()
                .with_float("value", 50.0)
                .with_float("max", 100.0)
                .with_text("suffix", " %"),
        )
        .unwrap();
    let mut engine: Engine<Log> = Engine::new(size(100, 100), 30);
    let id = engine.widgets().add(made);

    assert_eq!(
        engine.widgets().get_as::<DragValue>(id).unwrap().text(),
        "50 %"
    );
    assert!(
        registry
            .events("extra.drag_value")
            .unwrap()
            .iter()
            .any(|e| e.callback == Some("on_value_change"))
    );
}
