// Time Field Tests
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

//! Tests the time field and the date-time field through the engine, as a user drives them: by
//! mouse and keyboard.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::locale::DateOrder;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::time_field::{DateTimeField, Time, TimeField, TimeFormat};
use pushrod_widgets::text_field::TextField;

/// The value after each `ValueChanged`.
type Log = Vec<String>;

fn time(text: &str) -> Time {
    text.parse().unwrap()
}

/// An engine with the widget under test and a text field to move the focus to.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    widget: WidgetId,
    other: WidgetId,
}

impl Harness {
    fn new(widget: impl Widget) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(500, 340), 30);
        let widget = engine.add_widget(widget);
        let other = engine.add_widget(TextField::new().at(400, 12).size(60, 24));

        engine.on_value_change(widget, move |log: &mut Log, ui| {
            let value = if let Some(field) = ui.get::<TimeField>(widget) {
                field.get_value().to_string()
            } else {
                let (date, time) = ui.get::<DateTimeField>(widget).unwrap().get_value();

                format!("{date} {time}")
            };

            log.push(value);
        });

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(500, 340)),
            log: Log::new(),
            widget,
            other,
        };

        harness.frame();
        harness
    }

    /// The mockup's field: 09:30 AM, stepping a quarter of an hour.
    fn mockup() -> Self {
        Self::new(TimeField::new().value(time("09:30")).step(15).at(62, 12))
    }

    fn frame(&mut self) {
        for _ in 0..4 {
            self.engine.widgets().draw_loop(&mut self.backend);
            self.engine.advance(Instant::now(), &mut self.log);
        }
    }

    fn send(&mut self, event: InputEvent) {
        self.engine.dispatch(event, &mut self.log);
        self.frame();
    }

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

    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }

    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.send(InputEvent::Text(c.to_string()));
        }
    }

    fn focus(&mut self, id: WidgetId) {
        assert!(self.engine.widgets().set_focus(id));
        self.frame();
    }

    fn focused(&mut self) -> Option<WidgetId> {
        self.engine.widgets().focused()
    }

    fn part(&mut self, owner: WidgetId, name: &str) -> WidgetId {
        self.engine.widgets().part(owner, name).unwrap()
    }

    fn value(&mut self) -> Time {
        self.engine
            .widgets()
            .get_as::<TimeField>(self.widget)
            .unwrap()
            .get_value()
    }

    /// The middle of the stepper's up or down arrow.
    fn arrow(&mut self, owner: WidgetId, name: &str) -> Point {
        let stepper = self.part(owner, "stepper");
        let arrow = self.part(stepper, name);
        let cache = self.engine.widgets();
        let origin = cache.absolute_origin(arrow);

        point(origin.x + 7, origin.y + 7)
    }

    fn take_log(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

/// A point in the mockup field's box, `x` pixels from the left edge of its text.
fn in_box(x: i32) -> Point {
    point(68 + x, 25)
}

#[test]
fn clicking_the_minute_and_the_up_arrow_adds_the_step_as_in_the_mockup() {
    let mut h = Harness::mockup();

    // Past "09:", on the minute.
    h.click(in_box(26));
    assert_eq!(h.focused(), Some(h.widget));

    let up = h.arrow(h.widget, "up");

    h.click(up);
    assert_eq!(h.value(), time("09:45"));
    assert_eq!(h.take_log(), ["09:45"]);
    // The stepper doesn't take the focus.
    assert_eq!(h.focused(), Some(h.widget));

    let down = h.arrow(h.widget, "down");

    h.click(down);
    h.click(down);
    assert_eq!(h.value(), time("09:15"));
}

#[test]
fn each_part_can_be_clicked() {
    let mut h = Harness::mockup();

    for (x, expected) in [(2, "10:30"), (26, "10:45"), (50, "22:45")] {
        h.click(in_box(x));
        h.key(Key::Up);
        assert_eq!(h.value(), time(expected), "{x}");
    }
}

#[test]
fn arrows_step_and_move_between_the_parts() {
    let mut h = Harness::mockup();

    h.focus(h.widget);
    h.key(Key::Down);
    assert_eq!(h.value(), time("08:30"));
    h.key(Key::Right);
    h.key(Key::Up);
    assert_eq!(h.value(), time("08:45"));
    h.key(Key::End);
    h.key(Key::Up);
    assert_eq!(h.value(), time("20:45"));
    h.key(Key::Home);
    h.key(Key::Up);
    assert_eq!(h.value(), time("21:45"));
}

#[test]
fn digits_fill_one_part_and_go_on_to_the_next() {
    let mut h = Harness::mockup();

    h.focus(h.widget);
    h.typed("1105p");
    assert_eq!(h.value(), time("23:05"));
    assert_eq!(h.take_log().last().map(String::as_str), Some("23:05"));

    h.key(Key::Home);
    // No 12-hour clock has an hour 13, so the 3 is taken alone.
    h.typed("13");
    assert_eq!(h.value(), time("15:05"));
    h.typed("7a");
    assert_eq!(h.value(), time("03:07"));
}

#[test]
fn the_separator_moves_on_from_a_single_digit() {
    let mut h = Harness::mockup();

    h.focus(h.widget);
    h.typed("1:2 ");
    assert_eq!(h.value(), time("01:02"));
    h.typed("p");
    assert_eq!(h.value(), time("13:02"));
}

#[test]
fn the_24_hour_clock_with_seconds_types_through() {
    let mut h = Harness::new(
        TimeField::new()
            .format(TimeFormat::Hour24)
            .seconds(true)
            .at(62, 12),
    );

    h.focus(h.widget);
    h.typed("234559");
    assert_eq!(h.value(), time("23:45:59"));
    h.key(Key::Home);
    h.key(Key::Up);
    assert_eq!(h.value(), time("00:45:59"));
}

#[test]
fn tab_goes_through_the_parts_and_then_leaves() {
    let mut h = Harness::mockup();

    h.focus(h.widget);
    h.key(Key::Tab);
    h.key(Key::Up);
    assert_eq!(h.value(), time("09:45"));
    h.key(Key::Tab);
    assert_eq!(h.focused(), Some(h.widget));
    h.key(Key::Tab);
    assert_eq!(h.focused(), Some(h.other));

    h.key_with(Key::Tab, Modifiers::SHIFT);
    assert_eq!(h.focused(), Some(h.widget));
    // Back in the field, at the hour.
    h.key(Key::Up);
    assert_eq!(h.value(), time("10:45"));
}

#[test]
fn a_disabled_field_does_nothing() {
    let mut h = Harness::mockup();

    h.engine
        .widgets()
        .get_mut(h.widget)
        .unwrap()
        .set_enabled(false);
    h.frame();

    let up = h.arrow(h.widget, "up");

    h.click(up);
    h.click(in_box(2));
    h.key(Key::Up);
    h.typed("11");
    assert_eq!(h.value(), time("09:30"));
    assert!(h.take_log().is_empty());
}

#[test]
fn setting_the_value_reports_nothing_and_properties_are_checked() {
    let mut h = Harness::mockup();
    let field = h
        .engine
        .widgets()
        .get_as_mut::<TimeField>(h.widget)
        .unwrap();
    let text = |s: &str| PropertyValue::Text(s.into());

    assert!(field.set_property("value", &text("14:00")).unwrap());
    assert!(field.set_property("format", &text("24")).unwrap());
    assert!(field.set_property("format", &text("36")).is_err());
    assert!(field.set_property("step", &PropertyValue::Int(0)).is_err());
    assert!(field.set_property("value", &text("later")).is_err());
    h.frame();
    assert_eq!(h.value(), time("14:00"));
    assert!(h.take_log().is_empty());
}

/// The mockup's date-time field: November 24th, 09:45 AM.
fn when() -> Harness {
    Harness::new(
        DateTimeField::new()
            .date_format(DateOrder::MonthDayYear, '/')
            .value(Date::new(2026, 11, 24).unwrap(), time("09:45"))
            .at(62, 12),
    )
}

#[test]
fn either_part_changes_the_one_value() {
    let mut h = when();
    let date = h.part(h.widget, "date");
    let clock = h.part(h.widget, "time");
    let date_field = h.part(date, "field");

    assert_eq!(h.engine.widgets().absolute_origin(clock), point(194, 12));

    let up = h.arrow(clock, "up");

    h.click(up);
    assert_eq!(h.take_log(), ["2026-11-24 10:45"]);

    h.focus(date_field);
    h.key(Key::Home);
    h.key(Key::Up);
    assert_eq!(h.take_log(), ["2026-12-24 10:45"]);

    let value = h
        .engine
        .widgets()
        .get_as::<DateTimeField>(h.widget)
        .unwrap()
        .get_value();

    assert_eq!(value, (Date::new(2026, 12, 24).unwrap(), time("10:45")));
}

#[test]
fn a_set_value_reaches_both_parts_without_an_event() {
    let mut h = when();

    h.engine
        .widgets()
        .get_as_mut::<DateTimeField>(h.widget)
        .unwrap()
        .set_property("value", &PropertyValue::Text("2027-01-02 21:05".into()))
        .unwrap();
    h.frame();

    let date = h.part(h.widget, "date");
    let clock = h.part(h.widget, "time");
    let date_field = h.part(date, "field");
    let cache = h.engine.widgets();

    assert_eq!(
        cache.get_as::<TextField>(date_field).unwrap().text(),
        "01/02/2027"
    );
    assert_eq!(
        cache.get_as::<TimeField>(clock).unwrap().get_value(),
        time("21:05")
    );
    assert!(h.take_log().is_empty());
}
