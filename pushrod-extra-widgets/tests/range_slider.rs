// Range Slider Tests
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

//! Drives a range slider in an engine with the pointer and keyboard, and checks its values, its
//! events, and what it draws.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::drawing_mode::DrawingMode;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::range_slider::{RangeSlider, RangeSliderCallbacks};

/// What the callbacks reported: each event's name and the values then.
type Log = Vec<(&'static str, f64, f64)>;

/// A window with one range slider at (10, 10), and another control after it.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    slider: WidgetId,
    next: WidgetId,
}

impl Fixture {
    /// Builds the window around a slider.  A slider 118 pixels wide without value text has a
    /// track of 100 pixels starting at window x 19, so over 0 to 100 one pixel is one unit.
    fn new(slider: RangeSlider) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(300, 120), 30);
        let slider = engine.add_widget(slider.size(118, 24).at(10, 10));
        let next = engine.add_widget(RangeSlider::new(0.0, 1.0).at(10, 60));

        engine.on_range_change(slider, |log: &mut Log, _ui, _id, low, high| {
            log.push(("changed", low, high));
        });
        engine.on_editing_finished(slider, move |log: &mut Log, ui| {
            let (low, high) = ui.get::<RangeSlider>(slider).unwrap().get_values();

            log.push(("finished", low, high));
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(300, 120)),
            log: Log::new(),
            slider,
            next,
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

    /// Presses the left button over a value of the track.
    fn press(&mut self, value: i32) {
        let position = over(value);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Moves the pointer over a value of the track.
    fn drag(&mut self, value: i32) {
        self.send(InputEvent::MouseMove {
            position: over(value),
        });
    }

    /// Releases the left button over a value of the track.
    fn release(&mut self, value: i32) {
        self.send(InputEvent::MouseUp {
            position: over(value),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Presses a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Gives the slider the keyboard.
    fn focus(&mut self) {
        assert!(self.engine.widgets().set_focus(self.slider));
    }

    /// Returns the focused widget.
    fn focused(&mut self) -> Option<WidgetId> {
        self.engine.widgets().focused()
    }

    /// Returns the slider's values.
    fn values(&mut self) -> (f64, f64) {
        self.engine
            .widgets()
            .get_as::<RangeSlider>(self.slider)
            .unwrap()
            .get_values()
    }
}

/// The window point over a value of a 0 to 100 slider.
fn over(value: i32) -> Point {
    point(19 + value, 22)
}

/// A 0 to 100 slider by ones, from 20 to 70.
fn sample() -> RangeSlider {
    RangeSlider::new(0.0, 100.0).step(1.0).values(20.0, 70.0)
}

/// Returns what a slider paints.
fn painted(slider: &RangeSlider) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    slider.paint(&mut painter);
    painter.calls
}

#[test]
fn dragging_a_thumb_moves_only_it_and_finishes_on_release() {
    let mut f = Fixture::new(sample());

    f.press(70);
    f.drag(55);

    assert_eq!(f.values(), (20.0, 55.0));
    assert_eq!(f.log, [("changed", 20.0, 55.0)]);

    f.release(55);

    assert_eq!(f.log.last(), Some(&("finished", 20.0, 55.0)));
}

#[test]
fn the_thumbs_cannot_cross() {
    let mut f = Fixture::new(sample());

    f.press(20);
    f.drag(90);
    f.release(90);

    assert_eq!(f.values(), (70.0, 70.0));
}

#[test]
fn the_gap_keeps_the_thumbs_apart() {
    let mut f = Fixture::new(sample().min_gap(5.0));

    f.press(20);
    f.drag(100);

    assert_eq!(f.values(), (65.0, 70.0));

    f.release(100);
    f.press(70);
    f.drag(0);

    assert_eq!(f.values(), (65.0, 70.0));
}

#[test]
fn a_gap_off_the_step_rounds_outward() {
    let mut f = Fixture::new(
        RangeSlider::new(0.0, 100.0)
            .step(10.0)
            .min_gap(15.0)
            .values(20.0, 70.0),
    );

    f.press(20);
    f.drag(100);

    assert_eq!(f.values(), (50.0, 70.0));
}

#[test]
fn dragging_the_span_moves_both_and_stops_at_the_ends() {
    let mut f = Fixture::new(sample());

    f.press(45);
    f.drag(50);

    assert_eq!(f.values(), (25.0, 75.0));

    f.drag(200);

    assert_eq!(f.values(), (50.0, 100.0));

    f.drag(-50);

    assert_eq!(f.values(), (0.0, 50.0));

    f.release(-50);

    assert_eq!(f.log.last(), Some(&("finished", 0.0, 50.0)));
}

#[test]
fn pressing_the_track_moves_the_nearer_thumb() {
    let mut f = Fixture::new(sample());

    f.press(90);
    f.release(90);

    assert_eq!(f.values(), (20.0, 90.0));

    f.press(2);
    f.release(2);

    assert_eq!(f.values(), (2.0, 90.0));
}

#[test]
fn thumbs_at_one_value_come_apart_either_way() {
    let at_fifty = || RangeSlider::new(0.0, 100.0).step(1.0).values(50.0, 50.0);
    let mut f = Fixture::new(at_fifty());

    f.press(50);
    f.drag(30);

    assert_eq!(f.values(), (30.0, 50.0));

    let mut f = Fixture::new(at_fifty());

    f.press(50);
    f.drag(80);

    assert_eq!(f.values(), (50.0, 80.0));
}

#[test]
fn an_outline_drag_announces_once_on_release() {
    let mut f = Fixture::new(sample());

    f.engine.widgets().set_drawing_mode(DrawingMode::Outline);
    f.press(70);
    f.drag(60);
    f.drag(55);

    assert!(f.log.is_empty());

    f.release(55);

    assert_eq!(f.log, [("changed", 20.0, 55.0), ("finished", 20.0, 55.0)]);
}

#[test]
fn the_keys_move_the_focused_thumb() {
    let mut f = Fixture::new(sample());

    f.focus();
    f.key(Key::Right);
    f.key(Key::PageUp);

    assert_eq!(f.values(), (31.0, 70.0));

    f.key(Key::End);

    assert_eq!(f.values(), (70.0, 70.0));

    f.key(Key::Home);
    f.key(Key::Tab);
    f.key(Key::Left);
    f.key(Key::Down);

    assert_eq!(f.values(), (0.0, 68.0));

    f.key(Key::End);

    assert_eq!(f.values(), (0.0, 100.0));
    assert!(f.log.iter().all(|entry| entry.0 == "changed"));
}

#[test]
fn tab_visits_both_thumbs_before_moving_on() {
    let mut f = Fixture::new(sample());

    f.focus();
    f.key(Key::Tab);

    assert_eq!(f.focused(), Some(f.slider));

    f.key(Key::Tab);

    assert_eq!(f.focused(), Some(f.next));

    // Straight back, the upper thumb comes first, then the lower one.
    f.key_with(Key::Tab, Modifiers::SHIFT);
    f.focus();
    f.key(Key::Right);

    assert_eq!(f.values(), (20.0, 71.0));

    f.key_with(Key::Tab, Modifiers::SHIFT);

    assert_eq!(f.focused(), Some(f.slider));

    f.key(Key::Right);

    assert_eq!(f.values(), (21.0, 71.0));

    f.key_with(Key::Tab, Modifiers::SHIFT);

    assert_ne!(f.focused(), Some(f.slider));

    // Left backward, it is entered forward on the lower thumb, and the upper one follows.
    f.focus();
    f.key(Key::Right);
    f.key(Key::Tab);
    f.key(Key::Right);

    assert_eq!(f.values(), (22.0, 72.0));
    assert_eq!(f.focused(), Some(f.slider));
}

#[test]
fn a_click_on_a_thumb_keeps_its_value() {
    // 100 pixels for 0 to 1000, so 204 falls between two of them.
    let mut f = Fixture::new(RangeSlider::new(0.0, 1000.0).values(204.0, 700.0));

    f.press(20);
    f.release(20);

    assert_eq!(f.values(), (204.0, 700.0));
    assert!(f.log.iter().all(|entry| entry.0 == "finished"));
}

#[test]
fn the_focus_outline_stays_inside_at_both_ends() {
    let mut slider = RangeSlider::new(0.0, 100.0).size(118, 24);

    assert_eq!(slider.focus_rect(), Some(Rect::new(0, 0, 18, 24)));

    slider.set_values(100.0, 100.0);

    assert_eq!(slider.focus_rect(), Some(Rect::new(100, 0, 18, 24)));
}

#[test]
fn right_to_left_the_minimum_is_at_the_right() {
    // Right to left, a value is this far from the left end of the track.
    let mirrored = |value: i32| 100 - value;
    let turned = |slider: RangeSlider| {
        let mut f = Fixture::new(slider);

        f.engine
            .widgets()
            .set_layout_direction(LayoutDirection::Rtl);
        f.frame();
        f
    };
    let mut f = turned(sample());

    f.press(mirrored(70));
    f.drag(mirrored(55));
    f.release(mirrored(55));

    assert_eq!(f.values(), (20.0, 55.0));

    f.focus();
    f.key(Key::Left);

    assert_eq!(f.values(), (20.0, 56.0));

    f.key(Key::Right);
    f.key(Key::Right);

    assert_eq!(f.values(), (20.0, 54.0));

    let at_fifty = || RangeSlider::new(0.0, 100.0).step(1.0).values(50.0, 50.0);
    let mut f = turned(at_fifty());

    f.press(mirrored(50));
    f.drag(mirrored(30));

    assert_eq!(f.values(), (30.0, 50.0));

    let mut f = turned(at_fifty());

    f.press(mirrored(50));
    f.drag(mirrored(80));

    assert_eq!(f.values(), (50.0, 80.0));

    // The value text takes the left end, and the track starts after it.
    let mut f = turned(sample().show_value(true));
    let slider = f.engine.widgets().get_as::<RangeSlider>(f.slider).unwrap();
    let calls = painted(slider);
    let text_x = calls.iter().find_map(|call| match call {
        PaintCall::Text(bounds, text, _) if text == "20 to 70" => Some(bounds.x),
        _ => None,
    });
    let track_x = calls.iter().find_map(|call| match call {
        PaintCall::FillRect(bounds, _) if bounds.h == 2 => Some(bounds.x),
        _ => None,
    });

    assert_eq!(text_x, Some(0));
    assert!(track_x > Some(9));
}

#[test]
fn a_disabled_slider_ignores_input() {
    let mut slider = sample();

    slider.set_enabled(false);

    let mut f = Fixture::new(slider);

    f.press(70);
    f.drag(90);
    f.release(90);

    assert_eq!(f.values(), (20.0, 70.0));
    assert!(f.log.is_empty());
}

#[test]
fn values_are_ordered_limited_and_repaired() {
    let slider = RangeSlider::new(100.0, 0.0).values(150.0, -5.0);

    assert_eq!(slider.range(), (0.0, 100.0));
    assert_eq!(slider.get_values(), (0.0, 100.0));
    assert_eq!(
        RangeSlider::new(f64::NAN, f64::INFINITY).range(),
        (0.0, 100.0)
    );
    assert_eq!(
        RangeSlider::new(0.0, 10.0)
            .values(f64::NAN, f64::NAN)
            .get_values(),
        (0.0, 10.0)
    );
    // The maximum is reachable even off the step.
    assert_eq!(
        RangeSlider::new(0.0, 10.0)
            .step(3.0)
            .values(4.0, 10.0)
            .get_values(),
        (3.0, 10.0)
    );
    // At the top the lower value gives way, and a gap wider than the range is the range.
    assert_eq!(
        RangeSlider::new(0.0, 10.0)
            .values(9.0, 10.0)
            .min_gap(4.0)
            .get_values(),
        (6.0, 10.0)
    );
    assert_eq!(
        RangeSlider::new(0.0, 10.0).min_gap(50.0).get_values(),
        (0.0, 10.0)
    );

    let mut narrowed = sample();

    narrowed.set_range(30.0, 60.0);

    assert_eq!(narrowed.get_values(), (30.0, 60.0));
}

#[test]
fn the_low_and_high_properties_stop_at_each_other() {
    let mut slider = sample();

    assert!(
        slider
            .set_property("low", &PropertyValue::Float(90.0))
            .unwrap()
    );
    assert_eq!(slider.get_values(), (70.0, 70.0));
    assert!(
        !slider
            .set_property("high", &PropertyValue::Float(10.0))
            .unwrap()
    );
    assert_eq!(slider.get_values(), (70.0, 70.0));
    assert!(
        slider
            .set_property("show_value", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        slider
            .set_property("low", &PropertyValue::Bool(true))
            .is_err()
    );
}

#[test]
fn it_draws_the_span_thumbs_and_values_as_in_the_mockup() {
    let calls = painted(&sample().size(118, 24));

    assert!(calls.contains(&PaintCall::FillRect(Rect::new(29, 8, 50, 9), Color::BLACK)));
    assert!(calls.contains(&PaintCall::FillRect(Rect::new(23, 3, 12, 18), Color::WHITE)));

    let labelled = painted(&sample().show_value(true));

    assert!(format!("{labelled:?}").contains("20 to 70"));
}
