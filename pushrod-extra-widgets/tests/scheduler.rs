// Scheduler Tests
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

//! Drives a scheduler in an engine with the pointer and keyboard, and checks where it draws its
//! events in each view, what dragging does to the application's model, and its events.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::layout::LayoutDirection;
use pushrod::locale::Weekday;
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::scheduler::{
    ScheduleEvent, ScheduleSource, ScheduleView, Scheduler, SchedulerCallbacks,
};
use pushrod_extra_widgets::time_field::{Time, TimeFormat};

/// What the callbacks reported, as text.
type Log = Vec<String>;

/// The application's model: its events, and whether it takes changes.
struct Diary {
    /// The events.
    events: Vec<ScheduleEvent>,
    /// Whether to refuse what the user drags.
    refuse: bool,
}

impl ScheduleSource for Diary {
    fn events(&self, first: Date, last: Date) -> Vec<ScheduleEvent> {
        self.events
            .iter()
            .filter(|event| event.last_date() >= first && event.date() <= last)
            .cloned()
            .collect()
    }

    fn create(&mut self, event: &ScheduleEvent) -> Option<u64> {
        if self.refuse {
            return None;
        }

        let id = self.events.iter().map(ScheduleEvent::id).max().unwrap_or(0) + 1;

        self.events
            .push(event.clone().with_id(id).with_title("New event"));
        Some(id)
    }

    fn update(&mut self, event: &ScheduleEvent) -> bool {
        if self.refuse {
            return false;
        }

        match self.events.iter_mut().find(|held| held.id() == event.id()) {
            Some(held) => *held = event.clone(),
            None => return false,
        }

        true
    }
}

/// A day of November 2026.
fn november(day: u8) -> Date {
    Date::new(2026, 11, day).unwrap()
}

/// A time of day.
fn time(hour: u8, minute: u8) -> Time {
    Time::new(hour, minute, 0).unwrap()
}

/// The mockup's events, numbered from 1 in this order; the conference is 10.
fn diary() -> Rc<RefCell<Diary>> {
    let timed = [
        (23, 9, 0, 30, "Standup"),
        (23, 10, 0, 90, "Design review"),
        (24, 9, 0, 90, "Budget"),
        (24, 9, 30, 90, "Interviews"),
        (24, 12, 0, 60, "Lunch"),
        (25, 9, 0, 30, "Standup"),
        (25, 14, 0, 60, "Dentist"),
        (26, 13, 0, 120, "Planning"),
        (27, 11, 0, 60, "Demo"),
    ];
    let mut events: Vec<ScheduleEvent> = timed
        .into_iter()
        .enumerate()
        .map(|(index, (day, hour, minute, minutes, title))| {
            ScheduleEvent::new(
                index as u64 + 1,
                title,
                november(day),
                time(hour, minute),
                minutes,
            )
        })
        .collect();

    events.push(ScheduleEvent::all_day(
        10,
        "Conference",
        november(23),
        november(24),
    ));

    Rc::new(RefCell::new(Diary {
        events,
        refuse: false,
    }))
}

/// The mockup's scheduler over a model: the week of November 22, 2026, from Sunday, at 10:20 on
/// the 25th.
fn sample(diary: &Rc<RefCell<Diary>>) -> Scheduler {
    Scheduler::new(diary.clone())
        .first_weekday(Weekday::Sunday)
        .date(november(24))
        .now(november(25), time(10, 20))
}

/// A window with one scheduler at (10, 10).
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    scheduler: WidgetId,
    diary: Rc<RefCell<Diary>>,
}

impl Fixture {
    /// Builds the window around the mockup's scheduler.
    fn new() -> Self {
        let diary = diary();
        let scheduler = sample(&diary);

        Self::with(scheduler, diary)
    }

    /// Builds the window around a scheduler.
    fn with(scheduler: Scheduler, diary: Rc<RefCell<Diary>>) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(600, 460), 30);
        let scheduler = engine.add_widget(scheduler.at(10, 10));

        engine.on_schedule_change(scheduler, |log: &mut Log, _ui, _id, change, event| {
            log.push(format!("{change:?} {}", written(event)));
        });
        engine.on_schedule_view_change(scheduler, |log: &mut Log, _ui, _id, view, first, last| {
            log.push(format!("{view:?} {first} to {last}"));
        });
        engine.on_selection_change(scheduler, |log: &mut Log, _ui| log.push("selection".into()));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(600, 460)),
            log: Log::new(),
            scheduler,
            diary,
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

    /// Releases the left button at a point of the window.
    fn lift(&mut self, position: Point) {
        self.send(InputEvent::MouseUp {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks a point of the window.
    fn click(&mut self, position: Point) {
        self.press(position);
        self.lift(position);
    }

    /// Presses at one point of the window, moves to another by way of a third, and releases.
    fn drag(&mut self, from: Point, to: Point) {
        self.press(from);
        self.send(InputEvent::MouseMove {
            position: point((from.x + to.x) / 2, (from.y + to.y) / 2),
        });
        self.send(InputEvent::MouseMove { position: to });
        self.lift(to);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        assert!(self.engine.widgets().set_focus(self.scheduler));
        self.send(InputEvent::KeyDown {
            key,
            modifiers: Modifiers::empty(),
            repeat: false,
        });
        self.send(InputEvent::KeyUp {
            key,
            modifiers: Modifiers::empty(),
        });
    }

    /// Returns the scheduler.
    fn scheduler(&mut self) -> &Scheduler {
        self.engine
            .widgets()
            .get_as::<Scheduler>(self.scheduler)
            .unwrap()
    }

    /// Changes the scheduler from code, then runs a frame.
    fn change(&mut self, apply: impl FnOnce(&mut Scheduler)) {
        apply(
            self.engine
                .widgets()
                .get_as_mut::<Scheduler>(self.scheduler)
                .unwrap(),
        );
        self.frame();
    }

    /// Returns where an event is drawn, in the scheduler's coordinates.
    fn bounds(&mut self, event: u64) -> Option<Rect> {
        self.scheduler().event_bounds(event)
    }

    /// Returns an event of the model, as text.
    fn held(&self, event: u64) -> String {
        let diary = self.diary.borrow();

        written(diary.events.iter().find(|held| held.id() == event).unwrap())
    }

    /// Returns the days shown, as text.
    fn range(&mut self) -> String {
        let (first, last) = self.scheduler().visible_range();

        format!("{first} to {last}")
    }
}

/// Writes an event: its number, title, day or days, and for a timed one its start and minutes.
fn written(event: &ScheduleEvent) -> String {
    if event.is_all_day() {
        format!(
            "{} {:?} {} to {}",
            event.id(),
            event.title(),
            event.date(),
            event.last_date()
        )
    } else {
        format!(
            "{} {:?} {} {} for {}",
            event.id(),
            event.title(),
            event.date(),
            event.start(),
            event.minutes()
        )
    }
}

/// The window point over a day of the week view (0 for Sunday the 22nd) at a minute of the day:
/// the hours start 75 pixels down and are scrolled to 8:00, at 40 pixels an hour.
fn over(column: i32, minute: i32) -> Point {
    point(
        10 + 48 + column * 68 + 30,
        10 + 75 + (minute - 480) * 40 / 60,
    )
}

/// The window point in the middle of a day of the month view: seven columns across 540 pixels,
/// and six weeks from 51 pixels down.
fn month_day(week: i32, column: i32) -> Point {
    point(10 + column * 540 / 7 + 38, 10 + 51 + week * 368 / 6 + 40)
}

/// Returns the text a scheduler draws.
fn drawn(scheduler: &Scheduler) -> Vec<String> {
    let mut painter = RecordingPainter::default();

    scheduler.paint(&mut painter);
    painter
        .calls
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn the_week_puts_each_event_in_its_day_and_hours() {
    let mut f = Fixture::new();

    assert_eq!(f.range(), "2026-11-22 to 2026-11-28");
    // Monday's standup: the second column, from 9:00 for half an hour.
    assert_eq!(f.bounds(1), Some(Rect::new(118, 115, 64, 20)));
    // Tuesday's lunch, an hour from noon, and Friday's demo.
    assert_eq!(f.bounds(5), Some(Rect::new(186, 235, 64, 40)));
    assert_eq!(f.bounds(9), Some(Rect::new(390, 195, 64, 40)));
    // The conference is a bar over Monday and Tuesday, above the hours.
    assert_eq!(f.bounds(10), Some(Rect::new(118, 56, 133, 16)));
    assert_eq!(f.bounds(99), None);
}

#[test]
fn overlapping_events_are_side_by_side() {
    let mut f = Fixture::new();
    let budget = f.bounds(3).unwrap();
    let interviews = f.bounds(4).unwrap();

    // Each has half of Tuesday; the earlier one is on the left.
    assert_eq!(budget, Rect::new(186, 115, 31, 60));
    assert_eq!(interviews, Rect::new(218, 135, 32, 60));
    assert!(budget.x + budget.w as i32 <= interviews.x);
    assert!(budget.intersection(&interviews).is_none());

    // In the day view too, across the whole width.
    f.change(|scheduler| scheduler.set_view(ScheduleView::Day));

    assert_eq!(f.bounds(3), Some(Rect::new(50, 115, 235, 60)));
    assert_eq!(f.bounds(4), Some(Rect::new(286, 135, 236, 60)));
    // Lunch overlaps nothing, and has the day's whole width.
    assert_eq!(f.bounds(5), Some(Rect::new(50, 235, 472, 40)));
}

#[test]
fn every_view_shows_the_same_events() {
    let mut f = Fixture::new();
    let tuesday = [3, 4, 5, 10];

    // The week has all ten.
    for event in 1..=10 {
        assert!(f.bounds(event).is_some(), "week: {event}");
    }

    // The day has Tuesday's four, and no others.
    f.change(|scheduler| scheduler.set_view(ScheduleView::Day));

    for event in 1..=10 {
        assert_eq!(
            f.bounds(event).is_some(),
            tuesday.contains(&event),
            "day: {event}"
        );
    }

    assert_eq!(f.range(), "2026-11-24 to 2026-11-24");

    // The month has room for three lines a day: Tuesday shows the conference and the budget,
    // and counts the other two.
    f.change(|scheduler| scheduler.set_view(ScheduleView::Month));

    assert_eq!(f.range(), "2026-11-01 to 2026-12-12");

    for event in 1..=10 {
        assert_eq!(
            f.bounds(event).is_some(),
            ![4, 5].contains(&event),
            "month: {event}"
        );
    }

    assert_eq!(f.bounds(3), Some(Rect::new(156, 266, 74, 14)));
    assert_eq!(f.bounds(10), Some(Rect::new(79, 251, 151, 14)));

    let texts = drawn(f.scheduler());

    assert!(texts.contains(&"+2 more".to_string()), "{texts:?}");
    assert!(texts.contains(&"November 2026".to_string()));
}

#[test]
fn each_view_draws_its_title_headings_and_events() {
    let diary = diary();
    let week = drawn(&sample(&diary).size(900, 420));

    for text in [
        "11/22/2026 \u{2013} 11/28/2026",
        "Sun 22",
        "Wed 25",
        "all-day",
        "9 AM",
        "Conference",
        "Design review",
        "10 \u{2013} 11:30 AM",
        "Demo",
        "11 AM \u{2013} 12 PM",
    ] {
        assert!(week.contains(&text.to_string()), "{text}: {week:?}");
    }

    let day = drawn(
        &sample(&diary)
            .view(ScheduleView::Day)
            .time_format(TimeFormat::Hour24),
    );

    for text in [
        "Tuesday, 11/24/2026",
        "Tue 24",
        "09:00",
        "Budget",
        "09:00 \u{2013} 10:30",
        "Interviews",
        "Lunch",
    ] {
        assert!(day.contains(&text.to_string()), "{text}: {day:?}");
    }

    assert!(!day.contains(&"Demo".to_string()));

    let month = drawn(&sample(&diary).view(ScheduleView::Month).size(1400, 420));

    for text in [
        "November 2026",
        "Sun",
        "Sat",
        "30",
        "9 AM Standup",
        "10 AM Design review",
        "2 PM Dentist",
        "Conference",
        "+2 more",
    ] {
        assert!(month.contains(&text.to_string()), "{text}: {month:?}");
    }
}

#[test]
fn dragging_over_empty_hours_creates_an_event_snapped_to_half_hours() {
    let mut f = Fixture::new();

    // Thursday, from 9:05 down to 10:20.
    f.drag(over(4, 545), over(4, 620));

    assert_eq!(f.held(11), "11 \"New event\" 2026-11-26 09:00 for 90");
    assert_eq!(
        f.log,
        [
            "selection",
            "Created 11 \"New event\" 2026-11-26 09:00 for 90"
        ]
    );
    assert_eq!(f.scheduler().selected(), Some(11));
    assert_eq!(f.bounds(11), Some(Rect::new(322, 115, 64, 60)));
}

#[test]
fn dragging_upward_creates_the_same_event() {
    let mut f = Fixture::new();

    f.drag(over(4, 620), over(4, 545));

    assert_eq!(f.held(11), "11 \"New event\" 2026-11-26 09:00 for 90");
}

#[test]
fn a_click_on_empty_hours_creates_nothing() {
    let mut f = Fixture::new();

    f.click(over(4, 545));

    assert_eq!(f.diary.borrow().events.len(), 10);
    assert!(f.log.is_empty());
}

#[test]
fn snap_sets_the_step_and_the_shortest_event() {
    let diary = diary();
    let mut f = Fixture::with(sample(&diary).snap(15), diary);

    // From 9:05 to 9:10 is within one quarter of an hour.
    f.drag(over(4, 545), over(4, 551));

    assert_eq!(f.held(11), "11 \"New event\" 2026-11-26 09:00 for 15");
    assert_eq!(f.scheduler().get_snap(), 15);
}

#[test]
fn dragging_an_event_moves_it_to_another_day_and_time() {
    let mut f = Fixture::new();

    // Friday's demo, held at 11:20, to Thursday at about 10:25: an hour earlier, snapped.
    f.drag(over(5, 680), over(4, 625));

    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-26 10:00 for 60");
    assert_eq!(
        f.log,
        ["selection", "Moved 9 \"Demo\" 2026-11-26 10:00 for 60"]
    );
    assert_eq!(f.bounds(9), Some(Rect::new(322, 155, 64, 40)));
}

#[test]
fn a_moved_event_stays_within_its_day() {
    let mut f = Fixture::new();

    // Far below the hours: the event stops at midnight, as long as it was.
    f.drag(over(5, 680), point(over(5, 0).x, 4000));

    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-27 23:00 for 60");

    // Over the all-day row the pointer counts as the first time in view, 8:00: held at 11:20,
    // the event moves 3 hours and 20 minutes earlier, snapped.
    let mut f = Fixture::new();

    f.drag(over(5, 680), point(over(5, 0).x, 10 + 60));

    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-27 07:30 for 60");
}

#[test]
fn dragging_the_bottom_edge_changes_the_end() {
    let mut f = Fixture::new();
    let dentist = f.bounds(7).unwrap();

    assert_eq!(dentist, Rect::new(254, 315, 64, 40));

    // Two pixels above its bottom edge, down to about 3:25.
    f.drag(point(10 + 284, 10 + 353), over(3, 925));

    assert_eq!(f.held(7), "7 \"Dentist\" 2026-11-25 14:00 for 90");
    assert_eq!(
        f.log,
        ["selection", "Resized 7 \"Dentist\" 2026-11-25 14:00 for 90"]
    );
}

#[test]
fn dragging_the_top_edge_changes_the_start() {
    let mut f = Fixture::new();

    // One pixel below its top edge, up to about 1:40.
    f.drag(point(10 + 284, 10 + 316), over(3, 820));

    assert_eq!(f.held(7), "7 \"Dentist\" 2026-11-25 13:30 for 90");
    assert_eq!(f.log[1], "Resized 7 \"Dentist\" 2026-11-25 13:30 for 90");
}

#[test]
fn an_event_is_never_resized_shorter_than_the_snap() {
    let mut f = Fixture::new();

    // The bottom edge, dragged above the top.
    f.drag(point(10 + 284, 10 + 353), over(3, 700));

    assert_eq!(f.held(7), "7 \"Dentist\" 2026-11-25 14:00 for 30");
}

#[test]
fn a_click_selects_an_event_and_changes_nothing() {
    let mut f = Fixture::new();

    f.click(over(5, 680));

    assert_eq!(f.scheduler().selected(), Some(9));
    assert_eq!(f.log, ["selection"]);
    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-27 11:00 for 60");

    // Again: nothing new to report.
    f.click(over(5, 680));

    assert_eq!(f.log, ["selection"]);

    // On empty hours: nothing is selected.
    f.click(over(0, 680));

    assert_eq!(f.scheduler().selected(), None);
    assert_eq!(f.log, ["selection", "selection"]);
}

#[test]
fn a_source_that_refuses_keeps_its_events() {
    let mut f = Fixture::new();

    f.diary.borrow_mut().refuse = true;
    f.drag(over(5, 680), over(4, 625));
    f.drag(over(4, 545), over(4, 620));

    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-27 11:00 for 60");
    assert_eq!(f.diary.borrow().events.len(), 10);
    // Only the press on the demo, and then on empty hours, was reported.
    assert_eq!(f.log, ["selection", "selection"]);
    assert_eq!(f.bounds(9), Some(Rect::new(390, 195, 64, 40)));
}

#[test]
fn escape_abandons_a_drag() {
    let mut f = Fixture::new();

    f.press(over(5, 680));
    f.send(InputEvent::MouseMove {
        position: over(4, 625),
    });
    f.key(Key::Escape);
    f.lift(over(4, 625));

    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-27 11:00 for 60");
    assert_eq!(f.log, ["selection"]);
}

#[test]
fn the_all_day_row_creates_moves_and_resizes_by_days() {
    let mut f = Fixture::new();
    let row = 10 + 31 + 22 + 10;
    let day = |column: i32| point(10 + 48 + column * 68 + 30, row);

    // Over Thursday and Friday, where the row is empty.
    f.drag(day(4), day(5));

    assert_eq!(f.held(11), "11 \"New event\" 2026-11-26 to 2026-11-27");
    assert_eq!(f.bounds(11), Some(Rect::new(322, 56, 133, 16)));

    // The conference, held on Monday, a day later.
    f.drag(day(1), day(2));

    assert_eq!(f.held(10), "10 \"Conference\" 2026-11-24 to 2026-11-25");

    // Its right edge, two days back: it keeps its first day.
    f.drag(point(10 + 48 + 4 * 68 - 3, row), day(1));

    assert_eq!(f.held(10), "10 \"Conference\" 2026-11-24 to 2026-11-24");
    assert_eq!(
        f.log,
        [
            "selection",
            "Created 11 \"New event\" 2026-11-26 to 2026-11-27",
            "selection",
            "Moved 10 \"Conference\" 2026-11-24 to 2026-11-25",
            "Resized 10 \"Conference\" 2026-11-24 to 2026-11-24"
        ]
    );
}

#[test]
fn the_month_moves_an_event_to_another_day_and_keeps_its_time() {
    let diary = diary();
    let mut f = Fixture::with(sample(&diary).view(ScheduleView::Month), diary);
    let dentist = f.bounds(7).unwrap();

    // Wednesday the 25th has the standup, then the dentist.
    assert_eq!(dentist, Rect::new(233, 266, 74, 14));

    // To Friday of the week before.
    f.drag(
        point(10 + dentist.x + 20, 10 + dentist.y + 7),
        month_day(2, 5),
    );

    assert_eq!(f.held(7), "7 \"Dentist\" 2026-11-20 14:00 for 60");
    assert_eq!(
        f.log,
        ["selection", "Moved 7 \"Dentist\" 2026-11-20 14:00 for 60"]
    );
}

#[test]
fn the_month_creates_an_all_day_event_over_the_days_dragged() {
    let diary = diary();
    let mut f = Fixture::with(sample(&diary).view(ScheduleView::Month), diary);

    // From Thursday the 5th back to Tuesday the 3rd.
    f.drag(month_day(0, 4), month_day(0, 2));

    assert_eq!(f.held(11), "11 \"New event\" 2026-11-03 to 2026-11-05");
    assert_eq!(
        f.log[1],
        "Created 11 \"New event\" 2026-11-03 to 2026-11-05"
    );
    assert_eq!(f.bounds(11), Some(Rect::new(156, 67, 228, 14)));
}

#[test]
fn clicking_the_count_opens_that_day() {
    let diary = diary();
    let mut f = Fixture::with(sample(&diary).view(ScheduleView::Month), diary);

    // Under Tuesday the 24th's conference and budget.
    f.click(point(10 + 156 + 20, 10 + 281 + 6));

    assert_eq!(f.scheduler().get_view(), ScheduleView::Day);
    assert_eq!(f.scheduler().get_date(), november(24));
    assert_eq!(f.log, ["Day 2026-11-24 to 2026-11-24"]);
    assert!(f.bounds(4).is_some());
}

#[test]
fn the_buttons_go_to_other_days_and_views() {
    let mut f = Fixture::new();
    let button = |x: i32| point(10 + x, 10 + 15);

    f.click(button(38));
    assert_eq!(f.range(), "2026-11-29 to 2026-12-05");

    f.click(button(17));
    f.click(button(17));
    assert_eq!(f.range(), "2026-11-15 to 2026-11-21");

    // Today is the 25th.
    f.click(button(80));
    assert_eq!(f.range(), "2026-11-22 to 2026-11-28");
    assert_eq!(f.scheduler().get_date(), november(25));

    f.click(button(510));
    assert_eq!(f.scheduler().get_view(), ScheduleView::Month);

    f.click(button(38));
    assert_eq!(f.scheduler().get_date(), Date::new(2026, 12, 25).unwrap());

    f.click(button(416));
    assert_eq!(f.scheduler().get_view(), ScheduleView::Day);

    f.click(button(38));
    f.click(button(463));
    assert_eq!(f.scheduler().get_view(), ScheduleView::Week);

    assert_eq!(
        f.log,
        [
            "Week 2026-11-29 to 2026-12-05",
            "Week 2026-11-22 to 2026-11-28",
            "Week 2026-11-15 to 2026-11-21",
            "Week 2026-11-22 to 2026-11-28",
            "Month 2026-11-01 to 2026-12-12",
            "Month 2026-11-29 to 2027-01-09",
            "Day 2026-12-25 to 2026-12-25",
            "Day 2026-12-26 to 2026-12-26",
            "Week 2026-12-20 to 2026-12-26",
        ]
    );
}

#[test]
fn the_keys_page_select_and_scroll() {
    let mut f = Fixture::new();

    f.key(Key::Right);
    assert_eq!(f.scheduler().selected(), Some(10));

    f.key(Key::Right);
    f.key(Key::Right);
    assert_eq!(f.scheduler().selected(), Some(2));

    f.key(Key::Left);
    assert_eq!(f.scheduler().selected(), Some(1));

    // 9:00 is 40 pixels under the top of the hours; an hour up, it is 80.
    assert_eq!(f.bounds(1).unwrap().y, 115);
    f.key(Key::Up);
    assert_eq!(f.bounds(1).unwrap().y, 155);
    f.key(Key::Down);
    f.key(Key::Down);
    assert_eq!(f.bounds(1).unwrap().y, 75);

    f.key(Key::PageDown);
    assert_eq!(f.range(), "2026-11-29 to 2026-12-05");

    f.key(Key::PageUp);
    f.key(Key::PageUp);
    assert_eq!(f.range(), "2026-11-15 to 2026-11-21");

    f.key(Key::Home);
    assert_eq!(f.range(), "2026-11-22 to 2026-11-28");
    assert_eq!(f.log.iter().filter(|line| *line == "selection").count(), 4);
}

#[test]
fn the_wheel_scrolls_the_hours() {
    let mut f = Fixture::new();

    f.send(InputEvent::MouseMove {
        position: over(0, 600),
    });
    f.send(InputEvent::wheel(point(0, 1)));

    // One step up shows an hour earlier.
    assert_eq!(f.bounds(1).unwrap().y, 155);
}

#[test]
fn scroll_to_puts_a_time_at_the_top() {
    let mut f = Fixture::new();

    f.change(|scheduler| scheduler.scroll_to(time(9, 0)));
    assert_eq!(f.bounds(1).unwrap().y, 75);

    // Midnight is as far as the hours go: 344 of their 960 pixels are in view.
    f.change(|scheduler| scheduler.scroll_to(time(23, 0)));
    assert_eq!(f.bounds(1).unwrap().y, 75 + 360 - 616);
}

#[test]
fn right_to_left_the_days_run_from_the_right() {
    let mut f = Fixture::new();

    f.engine
        .widgets()
        .set_layout_direction(LayoutDirection::Rtl);
    f.frame();

    // Lunch is 186 pixels from the right edge instead of the left.
    assert_eq!(f.bounds(5), Some(Rect::new(540 - 186 - 64, 235, 64, 40)));

    // Thursday is the fifth column from the right.
    let mirrored = |at: Point| point(10 + 539 - (at.x - 10), at.y);

    f.drag(mirrored(over(4, 545)), mirrored(over(4, 620)));

    assert_eq!(f.held(11), "11 \"New event\" 2026-11-26 09:00 for 90");
    assert_eq!(f.scheduler().event_at(point(540 - 190, 240)), Some(5));
}

#[test]
fn event_at_finds_the_event_under_a_point() {
    let mut f = Fixture::new();

    assert_eq!(f.scheduler().event_at(point(190, 240)), Some(5));
    assert_eq!(f.scheduler().event_at(point(190, 60)), Some(10));
    assert_eq!(f.scheduler().event_at(point(60, 240)), None);
}

#[test]
fn refresh_reads_what_the_application_changed() {
    let mut f = Fixture::new();

    f.diary.borrow_mut().events.retain(|event| event.id() != 9);
    assert!(f.bounds(9).is_some());

    f.change(Scheduler::refresh);

    assert_eq!(f.bounds(9), None);
    assert!(f.log.is_empty());
}

#[test]
fn weeks_follow_the_first_weekday() {
    let mut f = Fixture::new();

    f.change(|scheduler| scheduler.set_first_weekday(Some(Weekday::Monday)));

    assert_eq!(f.range(), "2026-11-23 to 2026-11-29");
    assert_eq!(f.scheduler().get_first_weekday(), Weekday::Monday);

    f.change(|scheduler| scheduler.set_view(ScheduleView::Month));

    // November 2026 starts on a Sunday, the last day of a week from Monday.
    assert_eq!(f.range(), "2026-10-26 to 2026-12-06");
}

#[test]
fn properties_read_and_write_the_view_date_snap_clock_and_week() {
    let diary = diary();
    let mut scheduler = sample(&diary);
    let mut set =
        |name: &str, text: &str| scheduler.set_property(name, &PropertyValue::Text(text.into()));

    assert!(set("view", "month").unwrap());
    assert!(!set("view", "Month").unwrap());
    assert!(set("date", "2027-01-15").unwrap());
    assert!(set("time_format", "24").unwrap());
    assert!(set("first_weekday", "monday").unwrap());
    assert!(set("view", "year").is_err());
    assert!(set("date", "2026-02-30").is_err());
    assert!(set("time_format", "13").is_err());
    assert!(set("first_weekday", "someday").is_err());
    assert!(
        scheduler
            .set_property("snap", &PropertyValue::Int(15))
            .unwrap()
    );
    assert!(
        scheduler
            .set_property("snap", &PropertyValue::Int(0))
            .is_err()
    );

    assert_eq!(scheduler.get_view(), ScheduleView::Month);
    assert_eq!(scheduler.get_date(), Date::new(2027, 1, 15).unwrap());
    assert_eq!(scheduler.get_time_format(), TimeFormat::Hour24);
    assert_eq!(scheduler.get_snap(), 15);

    let read = |name: &str| {
        scheduler
            .properties()
            .into_iter()
            .find(|property| property.name == name)
            .map(|property| property.value)
    };

    assert_eq!(read("view"), Some(PropertyValue::Text("month".into())));
    assert_eq!(read("date"), Some(PropertyValue::Text("2027-01-15".into())));
    assert_eq!(read("snap"), Some(PropertyValue::Int(15)));
    assert_eq!(read("time_format"), Some(PropertyValue::Text("24".into())));
    assert_eq!(
        read("first_weekday"),
        Some(PropertyValue::Text("monday".into()))
    );
}

#[test]
fn a_disabled_scheduler_ignores_the_pointer() {
    let mut f = Fixture::new();

    f.change(|scheduler| scheduler.set_enabled(false));
    f.drag(over(5, 680), over(4, 625));

    assert_eq!(f.held(9), "9 \"Demo\" 2026-11-27 11:00 for 60");
    assert!(f.log.is_empty());
}
