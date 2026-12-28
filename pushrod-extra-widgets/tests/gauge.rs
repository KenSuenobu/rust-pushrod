// Gauge Tests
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

//! Checks a gauge's values, what it draws, what a screen reader hears, that it takes no input,
//! and how its needle glides.

use std::time::{Duration, Instant};

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::backend::headless::{PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::event::EventMask;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dial::Gauge;

/// The color of the normal range.
const GREEN: Color = Color::RGBA(46, 140, 70, 255);

/// The color of the warning range.
const AMBER: Color = Color::RGBA(214, 150, 0, 255);

/// The color of the danger range.
const RED: Color = Color::RGBA(200, 40, 40, 255);

/// The center of a new gauge, where its needle starts.
const CENTER: Point = Point { x: 86, y: 86 };

/// Returns the mockup's speed gauge.
fn speed() -> Gauge {
    Gauge::new(0.0, 100.0)
        .warning(70.0)
        .danger(90.0)
        .label("Speed")
        .unit("km/h")
}

/// Returns everything a gauge draws.
fn paint(gauge: &Gauge) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    gauge.paint(&mut painter);
    painter.calls
}

/// Returns the tip of the needle: the last line from the center.
fn tip(gauge: &Gauge) -> Point {
    let lines: Vec<_> = paint(gauge)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Line(from, to, _) if (from.x - CENTER.x).abs() <= 1 => {
                ((from.y - CENTER.y).abs() <= 1).then_some(to)
            }
            _ => None,
        })
        .collect();

    // The needle is three lines; the middle one starts at the center.
    lines[lines.len() - 2]
}

/// Returns the text a gauge writes.
fn texts(gauge: &Gauge) -> Vec<String> {
    paint(gauge)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

/// Returns how many pixels of a color a gauge fills.
fn filled(gauge: &Gauge, color: Color) -> u32 {
    paint(gauge)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::FillRect(area, c) if c == color => Some(area.w * area.h),
            _ => None,
        })
        .sum()
}

#[test]
fn a_new_gauge_is_at_its_minimum_and_repairs_its_bounds() {
    let gauge = Gauge::new(100.0, -100.0);

    assert_eq!(gauge.range(), (-100.0, 100.0));
    assert_eq!(gauge.get_value(), -100.0);
    assert_eq!(gauge.get_ticks(), 5);
    assert!(!gauge.is_smoothing());
    assert_eq!((gauge.get_size().w, gauge.get_size().h), (172, 172));
    assert_eq!(Gauge::new(f64::NAN, f64::INFINITY).range(), (0.0, 100.0));
}

#[test]
fn values_are_held_to_the_range_and_bad_ones_are_ignored() {
    let mut gauge = speed();

    gauge.set_value(150.0);
    assert_eq!(gauge.get_value(), 100.0);
    gauge.set_value(f64::NAN);
    assert_eq!(gauge.get_value(), 100.0);
    gauge.set_range(0.0, 50.0);
    assert_eq!(gauge.get_value(), 50.0);
    gauge.set_ticks(1000);
    assert_eq!(gauge.get_ticks(), 20);
    gauge.set_warning(Some(f64::NAN));
    assert_eq!(gauge.get_warning(), None);
}

#[test]
fn the_needle_points_along_the_scale_from_lower_left_to_lower_right() {
    let low = tip(&speed());
    let middle = tip(&speed().value(50.0));
    let high = tip(&speed().value(100.0));

    assert!(low.x < CENTER.x && low.y > CENTER.y, "{low:?}");
    assert_eq!(middle.x, CENTER.x);
    assert!(middle.y < CENTER.y);
    assert!(high.x > CENTER.x && high.y > CENTER.y, "{high:?}");
}

#[test]
fn the_face_shows_the_scale_the_label_and_the_value() {
    let text = texts(&speed().value(45.5));

    for wanted in ["0", "20", "40", "60", "80", "100", "Speed", "45.5 km/h"] {
        assert!(text.iter().any(|t| t == wanted), "{wanted} in {text:?}");
    }

    assert_eq!(texts(&speed().ticks(0)), ["Speed", "0 km/h"]);
    // A small face leaves out the labels, and a smaller one the value too.
    assert_eq!(texts(&speed().size(80, 80)), ["0 km/h"]);
    assert!(texts(&speed().size(40, 40)).is_empty());
}

#[test]
fn the_ranges_are_colored_only_when_there_is_a_threshold() {
    let plain = Gauge::new(0.0, 100.0);
    let banded = speed();

    for color in [GREEN, AMBER, RED] {
        assert_eq!(filled(&plain, color), 0);
        assert!(filled(&banded, color) > 0);
    }

    // Most of the scale is normal, and more of it is in warning than in danger per pixel of
    // thickness.
    assert!(filled(&banded, GREEN) > filled(&banded, AMBER));

    let warned = Gauge::new(0.0, 100.0).warning(70.0);

    assert!(filled(&warned, AMBER) > filled(&banded, AMBER));
    assert_eq!(filled(&warned, RED), 0);

    // A danger value below the warning value leaves no warning range.
    let crossed = Gauge::new(0.0, 100.0).warning(70.0).danger(30.0);

    assert_eq!(filled(&crossed, AMBER), 0);
    assert!(filled(&crossed, RED) > filled(&banded, RED));
}

#[test]
fn a_screen_reader_hears_a_read_only_value_named_by_the_label() {
    let heard = |value: f64| -> AccessInfo { speed().value(value).accessibility() };
    let info = heard(45.0);

    assert_eq!(info.role, Role::ProgressIndicator);
    assert_eq!(info.name, "Speed");
    assert_eq!(info.value.as_deref(), Some("45 km/h"));
    assert!(info.read_only);
    assert!(!info.actions.contains(AccessActions::SET_VALUE));
    assert!(!info.actions.contains(AccessActions::FOCUS));

    let numeric = info.numeric.unwrap();

    assert_eq!(
        (numeric.value, numeric.min, numeric.max),
        (45.0, 0.0, 100.0)
    );
    assert_eq!(heard(70.0).value.as_deref(), Some("70 km/h"));
    assert_eq!(heard(78.0).value.as_deref(), Some("78 km/h, warning"));
    assert_eq!(heard(95.0).value.as_deref(), Some("95 km/h, danger"));
}

#[test]
fn input_does_not_change_a_gauge_or_give_it_the_focus() {
    let mut engine: Engine<u32> = Engine::new(size(200, 200), 30);
    let id = engine.add_widget(speed().value(30.0));
    let mut changes = 0;

    engine.on_value_change(id, |changes: &mut u32, _| *changes += 1);

    for event in [
        InputEvent::MouseDown {
            position: point(120, 60),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::MouseMove {
            position: point(40, 40),
        },
        InputEvent::MouseUp {
            position: point(40, 40),
            button: MouseButton::Left,
            clicks: 1,
        },
        InputEvent::KeyDown {
            key: Key::Up,
            modifiers: Modifiers::empty(),
            repeat: false,
        },
    ] {
        engine.dispatch(event, &mut changes);
    }

    assert_eq!(value(&mut engine, id), 30.0);
    assert_eq!(engine.widgets().focused(), None);
    assert_eq!(changes, 0);
}

/// Returns the value of the gauge in an engine.
fn value(engine: &mut Engine<u32>, id: WidgetId) -> f64 {
    engine.widgets().get_as::<Gauge>(id).unwrap().get_value()
}

/// An engine with one smoothed gauge and a clock of its own.
struct Gliding {
    engine: Engine<u32>,
    id: WidgetId,
    now: Instant,
}

impl Gliding {
    /// Builds the window around a smoothed gauge.
    fn new() -> Self {
        let mut engine: Engine<u32> = Engine::new(size(200, 200), 30);
        let id = engine.add_widget(speed().smoothing(true));

        Self {
            engine,
            id,
            now: Instant::now(),
        }
    }

    /// Returns the gauge.
    fn gauge(&mut self) -> &mut Gauge {
        self.engine.widgets().get_as_mut::<Gauge>(self.id).unwrap()
    }

    /// Shows a value, as an application does.
    fn show(&mut self, value: f64) {
        self.gauge().set_value(value);
        self.engine.widgets().request_animation(self.id);
    }

    /// Runs one frame, some time after the last.
    fn frame(&mut self, milliseconds: u64) {
        self.now += Duration::from_millis(milliseconds);
        self.engine.advance(self.now, &mut 0);
    }
}

#[test]
fn a_smoothed_needle_glides_to_the_value_and_then_stops_asking_for_ticks() {
    let mut f = Gliding::new();
    let target = tip(&speed().value(100.0));
    let start = tip(f.gauge());

    f.frame(0);
    f.show(100.0);
    assert_eq!(f.gauge().get_value(), 100.0);
    assert_eq!(tip(f.gauge()), start);

    f.frame(16);

    let middle = tip(f.gauge());

    assert!(middle != start && middle != target, "{middle:?}");

    for _ in 0..200 {
        f.frame(16);
    }

    assert_eq!(tip(f.gauge()), target);
    assert!(!f.engine.widgets().animation_requested());
}

#[test]
fn a_long_pause_does_not_make_the_needle_jump() {
    let mut f = Gliding::new();

    f.frame(0);
    f.show(100.0);
    f.frame(5000);

    assert_ne!(tip(f.gauge()), tip(&speed().value(100.0)));
}

#[test]
fn the_needle_jumps_with_reduced_motion_or_without_smoothing_or_while_disabled() {
    let target = tip(&speed().value(80.0));
    let mut f = Gliding::new();

    f.engine.set_reduced_motion(true);
    f.show(80.0);
    f.frame(16);
    assert_eq!(tip(f.gauge()), target);

    let mut f = Gliding::new();

    f.gauge().set_enabled(false);
    f.gauge().set_value(80.0);
    assert_eq!(tip(f.gauge()), target);

    let mut f = Gliding::new();

    f.gauge().set_value(80.0);
    f.gauge().set_smoothing(false);
    assert_eq!(tip(f.gauge()), target);
    assert_eq!(f.gauge().event_mask(), EventMask::NONE);
}

#[test]
fn properties_read_and_set_the_gauge() {
    let mut gauge = Gauge::new(0.0, 10.0);

    for (name, value) in [
        ("max", PropertyValue::Float(200.0)),
        ("value", PropertyValue::Float(120.0)),
        ("warning", PropertyValue::Float(100.0)),
        ("danger", PropertyValue::Float(150.0)),
        ("ticks", PropertyValue::Int(4)),
        ("label", PropertyValue::Text("Load".to_string())),
        ("unit", PropertyValue::Text("%".to_string())),
        ("smoothing", PropertyValue::Bool(true)),
    ] {
        assert!(gauge.set_property(name, &value).unwrap(), "{name}");
        assert!(!gauge.set_property(name, &value).unwrap(), "{name}");
        assert!(
            gauge
                .properties()
                .iter()
                .any(|p| p.name == name && p.value == value),
            "{name}"
        );
    }

    assert_eq!(gauge.get_danger(), Some(150.0));
    assert_eq!(gauge.get_label(), "Load");
    assert_eq!(gauge.get_unit(), "%");
    assert!(
        gauge
            .set_property("value", &PropertyValue::Bool(true))
            .is_err()
    );
}

#[test]
fn a_needle_under_a_hidden_parent_catches_up_when_the_parent_is_shown() {
    let mut engine: Engine<u32> = Engine::new(size(200, 200), 30);
    let page = engine.add_widget(Gauge::new(0.0, 1.0).size(200, 200));
    let id = engine.add_child_widget(page, speed().smoothing(true));
    let mut f = Gliding {
        engine,
        id,
        now: Instant::now(),
    };
    let start = tip(f.gauge());

    f.engine.widgets().get_mut(page).unwrap().set_hidden(true);
    f.frame(0);
    f.show(100.0);
    f.frame(16);
    assert_eq!(tip(f.gauge()), start);
    // Waiting for the page doesn't keep the run loop awake.
    assert!(!f.engine.widgets().animation_requested());

    f.engine.widgets().get_mut(page).unwrap().set_hidden(false);

    for _ in 0..200 {
        f.frame(16);
    }

    assert_eq!(tip(f.gauge()), tip(&speed().value(100.0)));
}

#[test]
fn hiding_or_disabling_a_gauge_partway_through_a_glide_puts_the_needle_on_the_value() {
    let target = tip(&speed().value(100.0));

    for hide in [true, false] {
        let mut f = Gliding::new();

        f.frame(0);
        f.show(100.0);
        f.frame(16);
        assert_ne!(tip(f.gauge()), target);

        if hide {
            f.gauge().set_hidden(true);
        } else {
            f.gauge().set_enabled(false);
        }

        assert_eq!(tip(f.gauge()), target);
    }
}

#[test]
fn a_small_face_writes_the_value_below_the_hub() {
    for side in [69, 80] {
        let gauge = speed().size(side, side);
        let calls = paint(&gauge);
        let top = calls
            .iter()
            .find_map(|call| match call {
                PaintCall::Text(area, text, _) if text == "0 km/h" => Some(area.y),
                _ => None,
            })
            .unwrap();

        // The hub reaches five pixels below the center.
        assert!(top > side as i32 / 2 + 5, "{side}: {top}");
    }
}

#[test]
fn a_new_value_is_announced() {
    assert!(speed().accessibility().announced);
}
