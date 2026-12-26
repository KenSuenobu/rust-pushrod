// Calendar Tests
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

//! Drives a calendar in an engine with the pointer and keyboard, and checks its selection, its
//! events, and what it draws.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::locale::Weekday;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::{Calendar, CalendarCallbacks, CalendarMode, Date};
use pushrod_widgets::glyph_button::GlyphButton;

/// What the callbacks reported, as text.
type Log = Vec<String>;

/// A window with one calendar at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    calendar: WidgetId,
}

impl Fixture {
    /// Builds the window around a calendar.
    fn new(calendar: Calendar) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(300, 220), 30);
        let calendar = engine.add_widget(calendar.first_weekday(Weekday::Sunday).at(10, 10));

        engine.on_date_select(calendar, |log: &mut Log, _ui, _id, start, end| {
            log.push(format!("{start} to {end}"));
        });
        engine.on_month_change(calendar, |log: &mut Log, _ui, _id, month| {
            log.push(format!("month {month}"));
        });
        engine.on_selection_change(calendar, |log: &mut Log, _ui| log.push("selection".into()));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(300, 220)),
            log: Log::new(),
            calendar,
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

    /// Clicks a point of the window.
    fn click_at(&mut self, position: Point) {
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

    /// Clicks a day of November 2026, whose first day is a Sunday.
    fn click(&mut self, day: i32) {
        self.click_at(over(day));
    }

    /// Presses a key with modifiers.
    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        assert!(self.engine.widgets().set_focus(self.calendar));
        self.send(InputEvent::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
        self.send(InputEvent::KeyUp {
            key,
            modifiers: Modifiers::empty(),
        });
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::empty());
    }

    /// Returns the calendar.
    fn calendar(&mut self) -> &Calendar {
        self.engine
            .widgets()
            .get_as::<Calendar>(self.calendar)
            .unwrap()
    }

    /// Returns the selection as text.
    fn selected(&mut self) -> String {
        written(self.calendar())
    }

    /// Returns whether a button is enabled, and its arrow.
    fn button(&mut self, name: &str) -> (bool, char) {
        let widgets = self.engine.widgets();
        let id = widgets.part(self.calendar, name).unwrap();
        let button = widgets.get_as::<GlyphButton>(id).unwrap();

        (button.is_enabled(), button.get_glyph())
    }
}

/// The window point over a day of November 2026, in a week that starts on Sunday.
fn over(day: i32) -> Point {
    let slot = day - 1;

    point(10 + slot % 7 * 26 + 13, 10 + 42 + slot / 7 * 22 + 10)
}

/// Reads a date that exists.
fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// A day of November 2026.
fn november(day: u8) -> Date {
    Date::new(2026, 11, day).unwrap()
}

/// Writes a calendar's selection.
fn written(calendar: &Calendar) -> String {
    calendar
        .get_selection()
        .map_or("none".into(), |(start, end)| format!("{start} to {end}"))
}

/// The mockup's calendar: November 2026, today the 25th.
fn sample() -> Calendar {
    Calendar::new().today(november(25)).month(november(1))
}

/// Returns what a calendar paints.
fn painted(calendar: &Calendar) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    calendar.paint(&mut painter);
    painter.calls
}

#[test]
fn clicking_a_day_selects_it_and_reports_it_once() {
    let mut f = Fixture::new(sample().date(november(24)));

    f.click(12);

    assert_eq!(f.selected(), "2026-11-12 to 2026-11-12");
    assert_eq!(f.log, ["2026-11-12 to 2026-11-12", "selection"]);

    f.click(12);

    assert_eq!(f.log.len(), 2);

    // Below the 30th there is no day.
    f.click(33);

    assert_eq!(f.log.len(), 2);
}

#[test]
fn a_range_takes_two_clicks_in_either_order() {
    let mut f = Fixture::new(sample().mode(CalendarMode::Range));

    f.click(9);
    f.click(13);

    assert_eq!(f.selected(), "2026-11-09 to 2026-11-13");

    // The third click starts again.
    f.click(20);

    assert_eq!(f.selected(), "2026-11-20 to 2026-11-20");

    f.click(17);

    assert_eq!(f.selected(), "2026-11-17 to 2026-11-20");
    assert_eq!(
        f.log
            .iter()
            .filter(|line| *line != "selection")
            .collect::<Vec<_>>(),
        [
            "2026-11-09 to 2026-11-09",
            "2026-11-09 to 2026-11-13",
            "2026-11-20 to 2026-11-20",
            "2026-11-17 to 2026-11-20",
        ]
    );
}

#[test]
fn shift_click_moves_the_end_of_a_range() {
    let mut f = Fixture::new(sample().range(november(9), november(13)));

    f.send(InputEvent::ModifiersChanged(Modifiers::SHIFT));
    f.click(18);

    assert_eq!(f.selected(), "2026-11-09 to 2026-11-18");

    f.click(3);

    assert_eq!(f.selected(), "2026-11-03 to 2026-11-09");
}

#[test]
fn a_range_can_span_months() {
    let mut f = Fixture::new(sample().mode(CalendarMode::Range));

    f.click(28);
    f.click_at(point(10 + 182 - 9, 19));
    // December 2026 starts on a Tuesday, two columns after November.
    f.click(4);

    assert_eq!(f.selected(), "2026-11-28 to 2026-12-02");
}

#[test]
fn days_outside_the_limits_cannot_be_chosen() {
    let mut f = Fixture::new(sample().min(november(5)).max(november(20)));

    f.click(4);
    f.click(21);

    assert_eq!(f.selected(), "none");

    f.click(5);
    f.key(Key::Left);

    assert_eq!(f.selected(), "2026-11-05 to 2026-11-05");

    f.key(Key::PageDown);

    assert_eq!(f.selected(), "2026-11-20 to 2026-11-20");
    assert_eq!(f.calendar().get_month(), november(1));
    // There is no month to go to.
    assert!(!f.button("previous").0);
    assert!(!f.button("next").0);
}

#[test]
fn the_buttons_change_the_month_and_keep_the_selection() {
    let mut f = Fixture::new(sample().date(november(24)).max(date("2026-12-10")));

    f.click_at(point(10 + 182 - 9, 19));

    assert_eq!(f.calendar().get_month(), date("2026-12-01"));
    assert_eq!(f.selected(), "2026-11-24 to 2026-11-24");
    assert_eq!(f.log, ["month 2026-12-01"]);
    assert!(!f.button("next").0);

    f.click_at(point(19, 19));
    f.click_at(point(19, 19));

    assert_eq!(f.calendar().get_month(), date("2026-10-01"));
    assert!(f.button("next").0);
}

#[test]
fn the_arrow_keys_move_by_day_and_week() {
    let mut f = Fixture::new(sample().date(november(24)));

    f.key(Key::Right);
    f.key(Key::Up);
    f.key(Key::Left);
    f.key(Key::Down);

    assert_eq!(f.selected(), "2026-11-24 to 2026-11-24");

    f.log.clear();
    f.key(Key::Down);

    assert_eq!(f.selected(), "2026-12-01 to 2026-12-01");
    assert_eq!(
        f.log,
        ["month 2026-12-01", "2026-12-01 to 2026-12-01", "selection"]
    );
}

#[test]
fn the_page_keys_move_by_month() {
    let mut f = Fixture::new(sample().date(november(24)));

    f.key(Key::PageDown);

    assert_eq!(f.selected(), "2026-12-24 to 2026-12-24");

    f.key(Key::PageUp);
    f.key(Key::PageUp);

    assert_eq!(f.selected(), "2026-10-24 to 2026-10-24");

    // With nothing chosen, only the month changes.
    let mut f = Fixture::new(sample());

    f.key(Key::PageDown);

    assert_eq!(f.selected(), "none");
    assert_eq!(f.log, ["month 2026-12-01"]);
}

#[test]
fn shift_and_the_keys_extend_a_range_and_space_clicks() {
    let mut f = Fixture::new(sample().mode(CalendarMode::Range));

    // The keyboard starts from today.
    f.key(Key::Char(' '));

    assert_eq!(f.selected(), "2026-11-25 to 2026-11-25");

    f.key_with(Key::Right, Modifiers::SHIFT);
    f.key_with(Key::Up, Modifiers::SHIFT);

    assert_eq!(f.selected(), "2026-11-19 to 2026-11-25");

    f.key(Key::Left);

    assert_eq!(f.selected(), "2026-11-18 to 2026-11-18");

    // A key with Ctrl is somebody else's shortcut, and one day can't be extended.
    f.key_with(Key::Left, Modifiers::CTRL);

    assert_eq!(f.selected(), "2026-11-18 to 2026-11-18");

    let mut f = Fixture::new(sample().date(november(24)));

    f.key_with(Key::Right, Modifiers::SHIFT);

    assert_eq!(f.selected(), "2026-11-25 to 2026-11-25");
}

#[test]
fn space_starts_and_ends_a_range_with_plain_keys_between() {
    let mut f = Fixture::new(sample().mode(CalendarMode::Range));

    f.key(Key::Char(' '));
    f.key(Key::Right);
    f.key(Key::Right);

    assert_eq!(f.selected(), "2026-11-25 to 2026-11-27");

    f.key(Key::Char(' '));

    assert_eq!(f.selected(), "2026-11-25 to 2026-11-27");

    // The range is ended, so a plain key chooses one day, and doesn't start another range.
    f.key(Key::Right);

    assert_eq!(f.selected(), "2026-11-28 to 2026-11-28");

    f.click(10);

    assert_eq!(f.selected(), "2026-11-10 to 2026-11-10");

    // The page keys move the end of a started range too, and a click ends it.
    f.key(Key::PageUp);

    assert_eq!(f.selected(), "2026-10-10 to 2026-11-10");

    f.key(Key::PageDown);
    f.click(12);
    f.click(20);

    assert_eq!(f.selected(), "2026-11-20 to 2026-11-20");
}

#[test]
fn a_disabled_calendar_ignores_input() {
    let mut calendar = sample().date(november(24));

    calendar.set_enabled(false);

    let mut f = Fixture::new(calendar);

    f.click(12);
    f.click_at(point(19, 19));

    assert_eq!(f.selected(), "2026-11-24 to 2026-11-24");
    assert_eq!(f.calendar().get_month(), november(1));
    assert!(f.log.is_empty());
    assert!(!f.button("next").0);
}

#[test]
fn right_to_left_the_week_starts_at_the_right() {
    let mut f = Fixture::new(sample());

    f.engine
        .widgets()
        .set_layout_direction(LayoutDirection::Rtl);
    f.frame();
    // The 7th's place from left to right is the 1st's.
    f.click(7);

    assert_eq!(f.selected(), "2026-11-01 to 2026-11-01");

    f.key(Key::Left);

    assert_eq!(f.selected(), "2026-11-02 to 2026-11-02");
    assert_eq!(f.button("previous"), (true, '\u{25B6}'));

    f.click_at(point(10 + 182 - 9, 19));

    assert_eq!(f.calendar().get_month(), date("2026-10-01"));
}

#[test]
fn it_draws_the_mockups_month() {
    let calendar = sample()
        .first_weekday(Weekday::Sunday)
        .date(november(24))
        .marks([november(3), november(24)]);
    let calls = painted(&calendar);
    let box_of = |day: i32| {
        let slot = day - 1;

        Rect::new(slot % 7 * 26 + 1, 42 + slot / 7 * 22, 24, 21)
    };
    let text_at = |day: i32| {
        calls.iter().find_map(|call| match call {
            PaintCall::Text(bounds, text, color) if *bounds == box_of(day) => {
                Some((text.as_str(), *color))
            }
            _ => None,
        })
    };

    assert_eq!(text_at(1), Some(("1", Color::BLACK)));
    assert_eq!(text_at(24), Some(("24", Color::WHITE)));
    assert_eq!(text_at(31), None);
    assert!(calls.contains(&PaintCall::FillRect(box_of(24), Color::BLACK)));
    assert!(calls.contains(&PaintCall::Rect(box_of(25), Color::BLACK)));
    // The dot of the 3rd is black, and that of the selected day is white.
    assert!(calls.contains(&PaintCall::FillRect(Rect::new(64, 60, 3, 2), Color::BLACK)));
    assert!(calls.contains(&PaintCall::FillRect(Rect::new(64, 126, 3, 2), Color::WHITE)));
    assert!(format!("{calls:?}").contains("November 2026"));
}

#[test]
fn only_days_outside_the_limits_are_dithered() {
    let washed = |calendar: &Calendar| {
        painted(calendar)
            .iter()
            .filter(|call| format!("{call:?}").starts_with("Dither"))
            .count()
    };

    assert_eq!(washed(&sample()), 0);
    assert_eq!(washed(&sample().min(november(5)).max(november(28))), 6);
}

#[test]
fn the_first_weekday_moves_the_days() {
    let monday = sample().first_weekday(Weekday::Monday).date(november(1));

    // Sunday the 1st is in the last column of the first row, inside the focus outline's margin.
    assert_eq!(monday.focus_rect(), Some(Rect::new(159, 44, 20, 17)));
    assert!(monday.focus_on_dark());
    assert_eq!(monday.get_first_weekday(), Weekday::Monday);
}

#[test]
fn selections_and_limits_set_from_code_are_repaired() {
    let mut calendar = sample().range(november(13), november(9));

    assert_eq!(written(&calendar), "2026-11-09 to 2026-11-13");

    calendar.set_limits(Some(november(20)), Some(november(11)));

    assert_eq!(calendar.limits(), (Some(november(11)), Some(november(20))));
    assert_eq!(written(&calendar), "2026-11-11 to 2026-11-13");

    calendar.set_month(date("2030-01-01"));

    assert_eq!(calendar.get_month(), november(1));

    calendar.set_mode(CalendarMode::Single);

    assert_eq!(written(&calendar), "2026-11-11 to 2026-11-11");

    calendar.set_selection(None);

    assert_eq!(written(&calendar), "none");
}

#[test]
fn properties_are_text_and_bad_text_is_refused() {
    let mut calendar = sample().mode(CalendarMode::Range);
    let mut set =
        |name: &str, text: &str| calendar.set_property(name, &PropertyValue::Text(text.into()));

    assert!(set("end", "2026-11-13").unwrap());
    assert!(set("start", "2026-11-09").unwrap());
    assert!(!set("start", "2026-11-09").unwrap());
    assert!(set("marks", "2026-11-18\n2026-11-03").unwrap());
    assert!(set("first_weekday", "Monday").unwrap());
    assert!(set("start", "2026-02-30").is_err());
    assert!(set("marks", "soon").is_err());
    assert!(set("mode", "many").is_err());
    assert!(set("first_weekday", "someday").is_err());

    assert_eq!(written(&calendar), "2026-11-09 to 2026-11-13");
    assert_eq!(calendar.get_marks(), [november(3), november(18)]);
    assert_eq!(calendar.get_first_weekday(), Weekday::Monday);
    assert!(
        calendar
            .set_property("start", &PropertyValue::Text(String::new()))
            .unwrap()
    );
    assert_eq!(written(&calendar), "none");
}

#[test]
fn a_screen_reader_hears_the_selection() {
    let value = |calendar: &Calendar| calendar.accessibility().value.unwrap();

    assert_eq!(value(&sample()), "November 2026");
    assert_eq!(value(&sample().date(november(24))), "11/24/2026");
    assert_eq!(
        value(&sample().range(november(9), november(13))),
        "11/9/2026 to 11/13/2026"
    );
}

#[test]
fn a_new_calendar_shows_the_current_month() {
    let before = Date::today();
    let month = Calendar::new().get_month();
    let after = Date::today();

    assert!(
        [before, after].iter().any(|day| {
            (day.year(), day.month(), 1) == (month.year(), month.month(), month.day())
        })
    );
}
