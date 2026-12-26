// LevelIndicator Tests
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

//! Drives a level indicator in an engine with the pointer and keyboard, and checks its value,
//! its events, and what it draws.

use std::time::Instant;

use pushrod::accessibility::{AccessActions, Role};
use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::level_indicator::{LevelIndicator, LevelStyle, TextPlacement};

/// The color of the notches.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// The color of an empty segment's frame.
const MID: Color = Color::RGBA(150, 150, 150, 255);

/// A window with one indicator at (10, 10), whose fill runs from x = 15 to 210.
struct Fixture {
    engine: Engine<Vec<f64>>,
    backend: HeadlessBackend,
    log: Vec<f64>,
    id: WidgetId,
}

impl Fixture {
    /// Builds the window around an indicator.
    fn new(indicator: LevelIndicator) -> Self {
        let mut engine: Engine<Vec<f64>> = Engine::new(size(300, 100), 30);
        let id = engine.add_widget(indicator.at(10, 10));

        engine.on_value_change(id, move |log: &mut Vec<f64>, ui| {
            log.push(ui.get::<LevelIndicator>(id).unwrap().get_value());
        });

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(300, 100)),
            log: Vec::new(),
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

    /// Clicks the left button at a point of the window.
    fn click(&mut self, position: Point) {
        self.send(InputEvent::MouseMove { position });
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

    /// Returns the indicator's value.
    fn value(&mut self) -> f64 {
        let id = self.id;

        self.engine
            .widgets()
            .get_as::<LevelIndicator>(id)
            .unwrap()
            .get_value()
    }
}

/// Returns what an indicator draws.
fn painted(indicator: &LevelIndicator) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    indicator.paint(&mut painter);
    painter.calls
}

/// Returns the rectangles filled in one color.
fn fills(indicator: &LevelIndicator, color: Color) -> Vec<Rect> {
    painted(indicator)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::FillRect(area, c) if c == color => Some(area),
            _ => None,
        })
        .collect()
}

/// Returns the rectangles dithered over.
fn dithers(indicator: &LevelIndicator) -> Vec<Rect> {
    painted(indicator)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::DitherOverlay(area, _) => Some(area),
            _ => None,
        })
        .collect()
}

/// A disk of 100 GB with the mockup's thresholds.
fn disk(used: f64) -> LevelIndicator {
    LevelIndicator::new(0.0, 100.0)
        .value(used)
        .warning(70.0)
        .critical(90.0)
}

#[test]
fn the_fill_is_solid_then_hatched_then_dithered() {
    // The fill starts at x = 5 and is 196 pixels long; 70 and 90 are 137 and 176 along it.
    let normal = disk(45.0);

    assert_eq!(fills(&normal, Color::BLACK), vec![Rect::new(5, 5, 88, 14)]);
    // Only the bar's own white background.
    assert_eq!(fills(&normal, Color::WHITE), vec![Rect::new(3, 3, 200, 18)]);
    assert!(dithers(&normal).is_empty());
    assert_eq!(
        fills(&normal, DARK),
        vec![Rect::new(142, 21, 1, 5), Rect::new(181, 21, 1, 5)]
    );

    let warned = disk(80.0);
    let hatching: Vec<i32> = fills(&warned, Color::WHITE)[1..]
        .iter()
        .map(|r| r.x)
        .collect();

    assert_eq!(hatching, vec![142, 146, 150, 154, 158]);
    assert!(dithers(&warned).is_empty());

    assert_eq!(dithers(&disk(96.0)), vec![Rect::new(181, 5, 12, 14)]);
    assert!(dithers(&LevelIndicator::new(0.0, 100.0).value(100.0)).is_empty());
}

#[test]
fn segments_past_a_threshold_are_patterned_and_empty_ones_framed() {
    let signal = |value: f64| {
        LevelIndicator::new(0.0, 5.0)
            .level_style(LevelStyle::Discrete(5))
            .warning(3.5)
            .critical(4.5)
            .value(value)
    };
    let empty = |indicator: &LevelIndicator| {
        painted(indicator)
            .into_iter()
            .filter(|call| matches!(call, PaintCall::Rect(_, c) if *c == MID))
            .count()
    };

    // As in the mockup: 4 of 5, the fourth dithered and not hatched.
    let four = signal(4.0);

    assert_eq!(fills(&four, Color::BLACK).len(), 4);
    assert_eq!(dithers(&four), vec![Rect::new(123, 5, 37, 14)]);
    assert_eq!(empty(&four), 1);
    // Only the bar's background and the empty segment are white: no hatching.
    assert_eq!(fills(&four, Color::WHITE).len(), 2);

    // The critical segment is hatched as well as dithered.
    let five = signal(5.0);

    assert_eq!(dithers(&five).len(), 2);
    assert!(fills(&five, Color::WHITE).iter().any(|r| r.w == 1));
    // A segment only fills once the level reaches its end.
    assert_eq!(fills(&signal(3.9), Color::BLACK).len(), 3);
    // Segments have no notches.
    assert!(fills(&four, DARK).is_empty());
}

#[test]
fn text_goes_below_inside_or_beside() {
    let text_area = |indicator: &LevelIndicator| {
        painted(indicator).into_iter().find_map(|call| match call {
            PaintCall::Text(area, _, _) => Some(area),
            _ => None,
        })
    };
    let below = disk(45.0).text("45 GB of 100 GB");

    assert_eq!(text_area(&below).map(|a| a.y >= 27), Some(true));
    assert_eq!(text_area(&disk(45.0)), None);

    let inside = disk(45.0)
        .text("45 GB")
        .text_placement(TextPlacement::Inside);
    let area = text_area(&inside).unwrap();

    assert!(area.y >= 3 && area.y + area.h as i32 <= 21, "{area:?}");

    // The plate keeps off the end of the fill: right of a low level, left of a high one.
    let plated = |used: f64| {
        let indicator = disk(used).text("GB").text_placement(TextPlacement::Inside);

        text_area(&indicator).unwrap()
    };
    let (low, high) = (plated(10.0), plated(96.0));

    assert_eq!(low.x + low.w as i32, 201);
    assert_eq!(high.x, 5);

    let beside = disk(45.0)
        .text("45 GB")
        .text_placement(TextPlacement::Beside)
        .size(270, 44);

    assert!(text_area(&beside).unwrap().x >= 154);
    assert_eq!(beside.focus_rect(), Some(Rect::new(1, 1, 150, 22)));
}

#[test]
fn a_display_only_indicator_ignores_clicks_and_keys() {
    let mut fixture = Fixture::new(disk(45.0));
    let id = fixture.id;

    fixture.click(point(190, 22));
    fixture.key(Key::Tab);
    fixture.key(Key::Right);

    assert_eq!(fixture.value(), 45.0);
    assert!(fixture.log.is_empty());
    assert!(!fixture.engine.widgets().get(id).unwrap().is_focusable());
}

#[test]
fn a_click_and_the_keys_set_an_editable_value() {
    let mut fixture = Fixture::new(disk(45.0).editable(true));

    fixture.click(point(210, 22));
    assert_eq!(fixture.value(), 100.0);
    fixture.click(point(15, 22));
    assert_eq!(fixture.value(), 0.0);
    fixture.click(point(113, 22));
    assert_eq!(fixture.value(), 50.0);
    // Below the bar is not a click on it.
    fixture.click(point(190, 45));
    assert_eq!(fixture.value(), 50.0);

    for (key, value) in [
        (Key::Right, 51.0),
        (Key::Up, 52.0),
        (Key::Left, 51.0),
        (Key::Down, 50.0),
        (Key::End, 100.0),
        (Key::Right, 100.0),
        (Key::Home, 0.0),
    ] {
        fixture.key(key);
        assert_eq!(fixture.value(), value, "{key:?}");
    }

    // The key at the end changed nothing, so reported nothing.
    assert_eq!(fixture.log.len(), 9);
}

#[test]
fn a_click_and_the_keys_move_by_segments() {
    let mut fixture = Fixture::new(
        LevelIndicator::new(0.0, 5.0)
            .level_style(LevelStyle::Discrete(5))
            .editable(true),
    );

    // The third segment runs from x = 93 to 131.
    fixture.click(point(100, 22));
    assert_eq!(fixture.value(), 3.0);
    fixture.key(Key::Right);
    assert_eq!(fixture.value(), 4.0);
    fixture.key(Key::Left);
    fixture.key(Key::Left);
    assert_eq!(fixture.value(), 2.0);
    // The left edge of the bar empties it.
    fixture.click(point(13, 22));
    assert_eq!(fixture.value(), 0.0);
    assert_eq!(fixture.log, vec![3.0, 4.0, 3.0, 2.0, 0.0]);
}

#[test]
fn a_disabled_indicator_is_not_set() {
    let mut fixture = Fixture::new(disk(45.0).editable(true));
    let id = fixture.id;

    fixture
        .engine
        .widgets()
        .get_mut(id)
        .unwrap()
        .set_enabled(false);
    fixture.click(point(190, 22));

    assert_eq!(fixture.value(), 45.0);
    assert!(fixture.log.is_empty());
}

#[test]
fn values_and_sizes_are_repaired() {
    let mut indicator = LevelIndicator::new(100.0, 0.0)
        .value(200.0)
        .warning(f64::NAN)
        .level_style(LevelStyle::Discrete(0));

    assert_eq!(indicator.range(), (0.0, 100.0));
    assert_eq!(indicator.get_value(), 100.0);
    assert_eq!(indicator.get_warning(), None);
    assert_eq!(indicator.get_level_style(), LevelStyle::Continuous);
    indicator.set_value(f64::NAN);
    assert_eq!(indicator.get_value(), 100.0);
    indicator.set_level_style(LevelStyle::Discrete(u32::MAX));
    assert_eq!(indicator.get_level_style(), LevelStyle::Discrete(100));
    indicator.set_range(f64::NAN, f64::INFINITY);
    assert_eq!(indicator.range(), (0.0, 100.0));

    for (width, height) in [(0, 0), (1, 1), (8, 8), (u16::MAX.into(), 3)] {
        let small = disk(96.0)
            .text("96 GB")
            .text_placement(TextPlacement::Inside)
            .size(width, height);

        assert!(!painted(&small).is_empty());
    }

    let flat = LevelIndicator::new(5.0, 5.0).warning(5.0).value(5.0);

    assert!(fills(&flat, Color::BLACK).is_empty());
}

#[test]
fn properties_read_and_set_the_indicator() {
    let mut indicator = LevelIndicator::new(0.0, 100.0);
    let names = |i: &LevelIndicator| -> Vec<String> {
        i.properties().iter().map(|p| p.name.to_string()).collect()
    };

    assert!(!names(&indicator).contains(&"warning".to_string()));

    for (name, value) in [
        ("max", PropertyValue::Float(10.0)),
        ("value", PropertyValue::Float(8.0)),
        ("warning", PropertyValue::Float(7.0)),
        ("critical", PropertyValue::Float(9.0)),
        ("segments", PropertyValue::Int(10)),
        ("text", PropertyValue::Text("8 of 10".into())),
        ("text_placement", PropertyValue::Text("inside".into())),
        ("editable", PropertyValue::Bool(true)),
    ] {
        assert!(indicator.set_property(name, &value).unwrap(), "{name}");
        assert!(!indicator.set_property(name, &value).unwrap(), "{name}");
    }

    assert_eq!(indicator.get_critical(), Some(9.0));
    assert!(names(&indicator).contains(&"warning".to_string()));
    assert!(
        indicator
            .set_property("text_placement", &PropertyValue::Text("above".into()))
            .is_err()
    );
    assert!(
        indicator
            .set_property("segments", &PropertyValue::Text("5".into()))
            .is_err()
    );
}

#[test]
fn a_screen_reader_hears_the_level_and_can_set_only_an_editable_one() {
    let shown = disk(45.0).accessibility();

    assert_eq!(shown.role, Role::ProgressIndicator);
    assert!(!shown.actions.contains(AccessActions::SET_VALUE));

    let edited = disk(45.0).text("45 GB").editable(true).accessibility();

    assert_eq!(edited.role, Role::Slider);
    assert!(edited.actions.contains(AccessActions::SET_VALUE));
    assert_eq!(edited.value.as_deref(), Some("45 GB"));
}
