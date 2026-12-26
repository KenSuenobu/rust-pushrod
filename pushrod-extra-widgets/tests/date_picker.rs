// Date Picker Tests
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

//! Tests the date picker through the engine, as a user drives it: by mouse and keyboard.

use std::time::Instant;

use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::properties::Property;
use pushrod::registry::PropertyValue;
use pushrod::widget::{VisualState, Widget, WidgetId};
use pushrod_extra_widgets::calendar::{Calendar, Date};
use pushrod_extra_widgets::date_picker::{DatePicker, DatePickerCallbacks};
use pushrod_widgets::text_field::TextField;

/// What the callbacks saw, in order.
type Log = Vec<String>;

/// A day of November 2026.
fn november(day: u8) -> Date {
    Date::new(2026, 11, day).unwrap()
}

/// An engine with one picker, placed as in the mockup, and another field to move the focus to.
struct Harness {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    picker: WidgetId,
    other: WidgetId,
}

impl Harness {
    fn new(picker: DatePicker) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(500, 340), 30);
        let picker = engine.add_widget(picker.today(november(25)).at(50, 12));
        let other = engine.add_widget(TextField::new().at(400, 12).size(60, 24));

        engine.on_value_change(picker, |log: &mut Log, _ui| log.push("value".into()));
        engine.on_date_change(picker, |log: &mut Log, _ui, _id, date| {
            log.push(date.to_string());
        });

        let mut harness = Self {
            engine,
            backend: HeadlessBackend::new(size(500, 340)),
            log: Log::new(),
            picker,
            other,
        };

        harness.frame();
        harness
    }

    /// The mockup's picker: November 24th, month first.
    fn mockup() -> Self {
        Self::new(
            DatePicker::new()
                .format(pushrod::locale::DateOrder::MonthDayYear, '/')
                .value(november(24)),
        )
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

    fn part(&mut self, name: &str) -> WidgetId {
        self.engine.widgets().part(self.picker, name).unwrap()
    }

    fn field(&mut self) -> &TextField {
        let id = self.part("field");

        self.engine.widgets().get_as::<TextField>(id).unwrap()
    }

    fn text(&mut self) -> String {
        self.field().text()
    }

    fn value(&mut self) -> Option<Date> {
        self.engine
            .widgets()
            .get_as::<DatePicker>(self.picker)
            .unwrap()
            .get_value()
    }

    fn calendar(&mut self) -> WidgetId {
        self.engine
            .widgets()
            .get_as::<DatePicker>(self.picker)
            .and_then(DatePicker::calendar)
            .unwrap()
    }

    fn selection(&mut self) -> Option<(Date, Date)> {
        let id = self.calendar();

        self.engine
            .widgets()
            .get_as::<Calendar>(id)
            .unwrap()
            .get_selection()
    }

    fn is_open(&mut self) -> bool {
        let popover = self.part("popover");

        self.engine.widgets().is_popup_open(popover)
    }

    fn open(&mut self) {
        let button = self.center("button");

        self.click(button);
        assert!(self.is_open());
    }

    /// The middle of a part, in window coordinates.
    fn center(&mut self, name: &str) -> Point {
        let id = self.part(name);

        self.center_of(id)
    }

    /// The middle of a widget, in window coordinates.
    fn center_of(&mut self, id: WidgetId) -> Point {
        let cache = self.engine.widgets();
        let origin = cache.absolute_origin(id);
        let extent = cache.get(id).unwrap().get_size();

        point(
            origin.x + extent.w as i32 / 2,
            origin.y + extent.h as i32 / 2,
        )
    }

    /// The middle of a day in the open calendar, whose month starts on a Sunday (November
    /// 2026), with weeks starting on Sunday.
    fn day(&mut self, day: u8) -> Point {
        let id = self.calendar();
        let origin = self.engine.widgets().absolute_origin(id);
        let (column, row) = (i32::from(day - 1) % 7, i32::from(day - 1) / 7);

        point(origin.x + column * 27 + 13, origin.y + 42 + row * 22 + 11)
    }

    /// Focuses the field with the caret in the day, as in the mockup's last panel.
    fn focus_day(&mut self) {
        let field = self.part("field");

        assert!(self.engine.widgets().set_focus(field));
        self.frame();
        self.key(Key::Home);
        for _ in 0..4 {
            self.key(Key::Right);
        }
    }

    fn take_log(&mut self) -> Log {
        std::mem::take(&mut self.log)
    }
}

#[test]
fn the_field_shows_the_value_and_the_button_sits_against_it() {
    let mut h = Harness::mockup();

    assert_eq!(h.text(), "11/24/2026");
    assert!(!h.is_open());

    let button = h.part("button");

    assert_eq!(h.engine.widgets().absolute_origin(button), point(172, 14));
}

#[test]
fn the_button_opens_the_calendar_as_in_the_mockup_and_closes_it() {
    let mut h = Harness::mockup();

    h.open();

    let popover = h.part("popover");

    // Ten pixels left of the picker, under it, as drawn.
    assert_eq!(h.engine.widgets().absolute_origin(popover), point(40, 36));
    assert_eq!(h.selection(), Some((november(24), november(24))));

    let button = h.part("button");
    let state = h.engine.widgets().get(button).unwrap().state();

    assert!(state.contains(VisualState::PRESSED));

    let center = h.center("button");

    h.click(center);
    assert!(!h.is_open());
    assert!(h.take_log().is_empty());
}

#[test]
fn choosing_a_day_fills_the_field_closes_the_calendar_and_reports_once() {
    let mut h = Harness::mockup();

    h.open();

    let day = h.day(30);

    h.click(day);
    assert!(!h.is_open());
    assert_eq!(h.value(), Some(november(30)));
    assert_eq!(h.text(), "11/30/2026");
    assert_eq!(h.take_log(), ["value", "2026-11-30"]);

    let field = h.part("field");

    assert_eq!(h.engine.widgets().focused(), Some(field));
}

#[test]
fn clicking_the_chosen_day_closes_without_reporting() {
    let mut h = Harness::mockup();

    h.open();

    let day = h.day(24);

    h.click(day);
    assert!(!h.is_open());
    assert!(h.take_log().is_empty());
}

#[test]
fn arrows_and_return_choose_in_the_calendar_and_escape_keeps_the_value() {
    let mut h = Harness::mockup();

    h.open();
    h.key(Key::Right);
    h.key(Key::Escape);
    assert!(!h.is_open());
    assert_eq!(h.value(), Some(november(24)));

    h.open();
    assert_eq!(h.selection(), Some((november(24), november(24))));
    h.key(Key::Right);
    h.key(Key::Return);
    assert!(!h.is_open());
    assert_eq!(h.text(), "11/25/2026");
}

#[test]
fn return_in_the_calendar_of_an_empty_picker_chooses_the_outlined_day() {
    let mut h =
        Harness::new(DatePicker::new().format(pushrod::locale::DateOrder::MonthDayYear, '/'));

    h.open();
    assert_eq!(h.selection(), None);
    h.key(Key::Return);
    assert!(!h.is_open());
    assert_eq!(h.value(), Some(november(25)));
    assert_eq!(h.text(), "11/25/2026");
}

#[test]
fn a_typed_date_updates_the_value_and_the_calendar() {
    let mut h = Harness::mockup();

    h.focus_day();
    h.key(Key::Home);
    for _ in 0..3 {
        h.key(Key::Right);
    }
    // Over the day: 1, then 5.
    h.typed("15");
    assert_eq!(h.text(), "11/15/2026");
    assert_eq!(h.value(), Some(november(15)));
    assert_eq!(h.take_log().last().map(String::as_str), Some("2026-11-15"));

    h.open();
    assert_eq!(h.selection(), Some((november(15), november(15))));
}

#[test]
fn a_new_date_typed_into_an_empty_field_is_taken() {
    let mut h =
        Harness::new(DatePicker::new().format(pushrod::locale::DateOrder::YearMonthDay, '-'));
    let field = h.part("field");

    assert!(h.engine.widgets().set_focus(field));
    h.typed("20261103");
    assert_eq!(h.text(), "2026-11-03");
    assert_eq!(h.value(), Some(november(3)));
}

#[test]
fn leaving_the_field_clamps_a_date_outside_the_limits_and_restores_other_text() {
    let mut h = Harness::new(
        DatePicker::new()
            .format(pushrod::locale::DateOrder::MonthDayYear, '/')
            .min(november(5))
            .max(november(20)),
    );
    let field = h.part("field");

    assert!(h.engine.widgets().set_focus(field));
    h.typed("11302026");
    // Outside the limits, so not taken while typing.
    assert_eq!(h.value(), None);
    h.key(Key::Return);
    assert_eq!(h.value(), Some(november(20)));
    assert_eq!(h.text(), "11/20/2026");

    h.key(Key::Backspace);
    assert_eq!(h.text(), "11/20/202");

    let other = h.center_of(h.other);

    h.click(other);
    assert_eq!(h.text(), "11/20/2026");
    assert_eq!(h.value(), Some(november(20)));
}

#[test]
fn days_outside_the_limits_cannot_be_clicked() {
    let mut h = Harness::new(DatePicker::new().max(november(20)).value(november(12)));

    h.open();

    let day = h.day(27);

    h.click(day);
    assert_eq!(h.value(), Some(november(12)));
    assert!(h.is_open());
}

#[test]
fn up_and_down_step_the_part_under_the_caret_and_select_it() {
    let mut h = Harness::mockup();

    h.focus_day();
    h.key(Key::Up);
    assert_eq!(h.text(), "11/25/2026");
    assert_eq!(h.field().selected_text(), "25");
    h.key(Key::Down);
    h.key(Key::Down);
    assert_eq!(h.text(), "11/23/2026");
    assert_eq!(h.value(), Some(november(23)));

    h.key(Key::Home);
    h.key(Key::Up);
    assert_eq!(h.text(), "12/23/2026");
    assert_eq!(h.field().selected_text(), "12");

    h.key(Key::End);
    h.key(Key::Down);
    assert_eq!(h.text(), "12/23/2025");
    assert_eq!(h.field().selected_text(), "2025");
}

#[test]
fn stepping_stops_at_the_limits_and_an_empty_field_starts_from_today() {
    let mut h = Harness::new(
        DatePicker::new()
            .format(pushrod::locale::DateOrder::MonthDayYear, '/')
            .max(november(25)),
    );
    let field = h.part("field");

    assert!(h.engine.widgets().set_focus(field));
    h.key(Key::Up);
    assert_eq!(h.text(), "11/25/2026");
    h.key(Key::Up);
    assert_eq!(h.value(), Some(november(25)));
}

#[test]
fn alt_down_opens_the_calendar() {
    let mut h = Harness::mockup();

    h.focus_day();
    h.key_with(Key::Down, Modifiers::ALT);
    assert!(h.is_open());
    assert_eq!(h.value(), Some(november(24)));
}

#[test]
fn a_disabled_picker_does_nothing() {
    let mut h = Harness::mockup();

    h.open();
    h.engine
        .widgets()
        .get_mut(h.picker)
        .unwrap()
        .set_enabled(false);
    h.frame();
    assert!(!h.is_open());

    let button = h.center("button");

    h.click(button);
    assert!(!h.is_open());
    let field = h.part("field");

    assert!(!h.engine.widgets().get(field).unwrap().is_enabled());
}

#[test]
fn properties_read_and_write_the_picker() {
    let mut h = Harness::mockup();
    let picker = h
        .engine
        .widgets()
        .get_as_mut::<DatePicker>(h.picker)
        .unwrap();
    let text = |s: &str| PropertyValue::Text(s.into());

    assert!(picker.set_property("format", &text("dd.mm.yyyy")).unwrap());
    assert!(picker.set_property("max", &text("2026-11-10")).unwrap());
    assert!(picker.set_property("format", &text("later")).is_err());
    assert!(picker.set_property("value", &text("later")).is_err());
    assert!(
        picker
            .properties()
            .contains(&Property::text("value", "2026-11-10"))
    );
    h.frame();
    assert_eq!(h.text(), "10.11.2026");
    assert!(h.take_log().is_empty());
}
