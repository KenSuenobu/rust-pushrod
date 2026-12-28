// Timeline Tests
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

//! Drives a timeline in an engine with the pointer, wheel, and keyboard, and checks where it
//! draws its bars, milestones, and arrows at each zoom, what dragging does to its items, and its
//! events.

use std::time::Instant;

use pushrod::backend::headless::{HeadlessBackend, PaintCall, RecordingPainter};
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::time_field::Time;
use pushrod_extra_widgets::timeline::{Timeline, TimelineCallbacks, TimelineItem, TimelineZoom};
use pushrod_widgets::scroll_bar::ScrollBar;

/// What the callbacks reported, as text.
type Log = Vec<String>;

/// Where the timeline is in the window.
const AT: (i32, i32) = (10, 10);

/// The left edge of the chart, in the timeline: the list is 150 pixels and its line one more.
const CHART_X: i32 = 151;

/// The top of the first row, in the timeline: the axis is 36 pixels and its line one more.
const CHART_Y: i32 = 37;

/// A moment of November or December 2026.
fn day(month: u8, day: u8, hour: u8, minute: u8) -> (Date, Time) {
    (
        Date::new(2026, month, day).unwrap(),
        Time::new(hour, minute, 0).unwrap(),
    )
}

/// Midnight at the start of a day of November 2026.
fn nov(on: u8) -> (Date, Time) {
    day(11, on, 0, 0)
}

/// The mockup's plan: four tasks and two milestones, numbered from 1, each waiting for the one
/// before it or two.
fn plan() -> Vec<TimelineItem> {
    vec![
        TimelineItem::task(1, "Research", nov(2), nov(7)).progress(1.0),
        TimelineItem::task(2, "Design", nov(9), nov(18))
            .progress(0.6)
            .after(1),
        TimelineItem::task(3, "Build", nov(16), nov(28))
            .progress(0.25)
            .after(2),
        TimelineItem::task(4, "Docs", nov(23), day(12, 5, 0, 0)).after(2),
        TimelineItem::milestone(5, "Review", nov(30)).after(3),
        TimelineItem::milestone(6, "Release", day(12, 7, 0, 0))
            .after(4)
            .after(5),
    ]
}

/// The mockup's timeline: the plan at days, at 10:00 on Friday, November 13, 2026.
fn sample() -> Timeline {
    Timeline::new().items(plan()).now(
        Date::new(2026, 11, 13).unwrap(),
        Time::new(10, 0, 0).unwrap(),
    )
}

/// The size of the window and of the timeline in it: wide enough that the chart, 933 pixels,
/// shows the plan from Research to Review at days.
const WINDOW: (u32, u32) = (1200, 340);

/// The width of the timeline in the tests.
const WIDE: u32 = 1100;

/// The right edge of the chart, in the timeline: the scroll bar is 16 pixels.
const CHART_RIGHT: i32 = WIDE as i32 - 16;

/// A window with one timeline.
struct Fixture {
    engine: Engine<Log>,
    backend: HeadlessBackend,
    log: Log,
    timeline: WidgetId,
}

impl Fixture {
    /// Builds the window around a timeline.
    fn with(timeline: Timeline) -> Self {
        let mut engine: Engine<Log> = Engine::new(size(WINDOW.0, WINDOW.1), 30);
        let timeline = engine.add_widget(timeline.size(WIDE, 300).at(AT.0, AT.1));

        engine.on_timeline_change(timeline, |log: &mut Log, _ui, _id, change, item| {
            log.push(format!("{change:?} {}", written(item)));
        });
        engine.on_selection_change(timeline, |log: &mut Log, _ui| log.push("selection".into()));

        let mut fixture = Self {
            engine,
            backend: HeadlessBackend::new(size(WINDOW.0, WINDOW.1)),
            log: Log::new(),
            timeline,
        };

        fixture.frame();
        fixture
    }

    /// Builds the window around the mockup's timeline, editable.
    fn editable() -> Self {
        Self::with(sample().editable(true))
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

    /// Presses the left button at a point of the timeline.
    fn press(&mut self, at: Point) {
        let position = window(at);

        self.send(InputEvent::MouseMove { position });
        self.send(InputEvent::MouseDown {
            position,
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Moves the pointer to a point of the timeline.
    fn hover(&mut self, at: Point) {
        self.send(InputEvent::MouseMove {
            position: window(at),
        });
    }

    /// Releases the left button at a point of the timeline.
    fn lift(&mut self, at: Point) {
        self.send(InputEvent::MouseUp {
            position: window(at),
            button: MouseButton::Left,
            clicks: 1,
        });
    }

    /// Clicks a point of the timeline.
    fn click(&mut self, at: Point) {
        self.press(at);
        self.lift(at);
    }

    /// Presses at one point of the timeline, moves to another by way of a third, and releases.
    fn drag(&mut self, from: Point, to: Point) {
        self.press(from);
        self.hover(point((from.x + to.x) / 2, (from.y + to.y) / 2));
        self.hover(to);
        self.lift(to);
    }

    /// Presses a key.
    fn key(&mut self, key: Key) {
        assert!(self.engine.widgets().set_focus(self.timeline));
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

    /// Turns the wheel over a point of the timeline, with some modifiers held.
    fn wheel(&mut self, at: Point, steps: Point, modifiers: Modifiers) {
        self.hover(at);
        self.send(InputEvent::ModifiersChanged(modifiers));
        self.send(InputEvent::wheel(steps));
        self.send(InputEvent::ModifiersChanged(Modifiers::empty()));
    }

    /// Returns the timeline.
    fn timeline(&mut self) -> &Timeline {
        self.engine
            .widgets()
            .get_as::<Timeline>(self.timeline)
            .unwrap()
    }

    /// Changes the timeline from code, then runs a frame.
    fn change(&mut self, apply: impl FnOnce(&mut Timeline)) {
        apply(
            self.engine
                .widgets()
                .get_as_mut::<Timeline>(self.timeline)
                .unwrap(),
        );
        self.frame();
    }

    /// Returns where an item is drawn, in the timeline's coordinates.
    fn bounds(&mut self, item: u64) -> Rect {
        self.timeline().item_bounds(item).unwrap()
    }

    /// Returns an item, as text.
    fn item(&mut self, id: u64) -> String {
        let timeline = self.timeline();

        written(
            timeline
                .get_items()
                .iter()
                .find(|item| item.id() == id)
                .unwrap(),
        )
    }
}

/// Returns the window point of a point of the timeline.
fn window(at: Point) -> Point {
    point(AT.0 + at.x, AT.1 + at.y)
}

/// Returns the middle of a rectangle.
fn middle(area: Rect) -> Point {
    point(area.x + area.w as i32 / 2, area.y + area.h as i32 / 2)
}

/// Writes an item: its number, name, start, and end.
fn written(item: &TimelineItem) -> String {
    let (start, end) = (item.start(), item.end());

    format!(
        "{} {:?} {} {} to {} {}",
        item.id(),
        item.name(),
        start.0,
        start.1,
        end.0,
        end.1
    )
}

/// Returns what a timeline draws.
fn calls(timeline: &Timeline) -> Vec<PaintCall> {
    let mut painter = RecordingPainter::default();

    timeline.paint(&mut painter);
    painter.calls
}

/// Returns the text a timeline draws.
fn drawn(timeline: &Timeline) -> Vec<String> {
    calls(timeline)
        .into_iter()
        .filter_map(|call| match call {
            PaintCall::Text(_, text, _) => Some(text),
            _ => None,
        })
        .collect()
}

/// Returns whether a timeline fills a rectangle with a color.
fn fills(timeline: &Timeline, area: Rect, color: Color) -> bool {
    calls(timeline)
        .into_iter()
        .any(|call| call == PaintCall::FillRect(area, color))
}

/// Returns the minutes a pixel is at a zoom, as the module documents them.
fn minutes_per_pixel(zoom: TimelineZoom) -> f64 {
    match zoom {
        TimelineZoom::Hours => 60.0 / 48.0,
        TimelineZoom::Days => 1440.0 / 28.0,
        TimelineZoom::Weeks => 144.0,
        TimelineZoom::Months => 480.0,
        _ => 365.0 * 1440.0 / 120.0,
    }
}

#[test]
fn the_mockups_plan_is_drawn_in_its_rows_at_28_pixels_a_day() {
    let mut fixture = Fixture::with(sample());

    // The axis starts 40 pixels before Research, the first item.
    assert_eq!(
        fixture.bounds(1),
        Rect::new(CHART_X + 40, CHART_Y + 6, 140, 14)
    );
    assert_eq!(
        fixture.bounds(2),
        Rect::new(CHART_X + 40 + 7 * 28, CHART_Y + 26 + 6, 9 * 28, 14)
    );
    // Review, a milestone, is a diamond 13 pixels across, centered on November 30.
    assert_eq!(
        fixture.bounds(5),
        Rect::new(
            CHART_X + 40 + 28 * 28 - 6,
            CHART_Y + 4 * 26 + 13 - 6,
            13,
            13
        )
    );

    let text = drawn(fixture.timeline());

    for expected in [
        "Task",
        "Research",
        "Release",
        "November 2026",
        "9",
        "100%",
        "60%",
    ] {
        assert!(
            text.iter().any(|t| t == expected),
            "{expected:?} in {text:?}"
        );
    }
}

#[test]
fn bars_milestones_and_arrows_draw_correctly_at_every_zoom() {
    let mut fixture = Fixture::with(sample());
    let zooms = [
        (TimelineZoom::Hours, "12 AM"),
        (TimelineZoom::Days, "November 2026"),
        (TimelineZoom::Weeks, "November 2026"),
        (TimelineZoom::Months, "Nov"),
        (TimelineZoom::Years, "2026"),
    ];

    for (zoom, label) in zooms {
        fixture.change(|timeline| timeline.set_zoom(zoom));

        let scale = minutes_per_pixel(zoom);
        let research = fixture.bounds(1);
        let design = fixture.bounds(2);
        let review = fixture.bounds(5);
        let build = fixture.bounds(3);
        let timeline = fixture.timeline();

        // Research takes five days; a bar is 3 pixels at least.
        let days = |count: f64| ((count * 1440.0 / scale).round() as u32).max(3);

        assert!(
            research.w.abs_diff(days(5.0)) <= 1,
            "{zoom:?}: {research:?}"
        );
        // Design starts a week after Research, and the bars keep their rows.
        assert!(
            ((design.x - research.x) as u32).abs_diff(days(7.0)) <= 1,
            "{zoom:?}"
        );
        assert_eq!((research.y, design.y), (CHART_Y + 6, CHART_Y + 26 + 6));
        // A milestone is the same diamond at every zoom, on its day.
        assert_eq!((review.w, review.h), (13, 13));
        assert!(
            ((review.x + 6 - research.x) as u32).abs_diff(days(28.0)) <= 1,
            "{zoom:?}"
        );
        // The arrow into Review ends in a head at its left point, and the arrow into Build,
        // which starts before Design ends, too.
        assert!(
            fills(
                timeline,
                Rect::new(review.x - 1, review.y + 6, 1, 1),
                Color::BLACK
            ),
            "{zoom:?}"
        );
        assert!(
            fills(
                timeline,
                Rect::new(build.x - 1, build.y + 7, 1, 1),
                Color::BLACK
            ),
            "{zoom:?}"
        );
        assert!(
            drawn(timeline).iter().any(|text| text == label),
            "{zoom:?}: {label:?} in {:?}",
            drawn(timeline)
        );
    }
}

#[test]
fn an_arrow_runs_out_of_the_end_and_into_the_start() {
    let mut fixture = Fixture::with(sample());
    let research = fixture.bounds(1);
    let design = fixture.bounds(2);
    let timeline = fixture.timeline();
    let end = research.x + research.w as i32;
    let row = CHART_Y + 13;

    // Out of Research's end, 6 pixels, down to Design's row, and along to its start.
    assert!(fills(timeline, Rect::new(end, row, 7, 1), Color::BLACK));
    assert!(fills(
        timeline,
        Rect::new(end + 6, row, 1, 27),
        Color::BLACK
    ));
    assert!(fills(
        timeline,
        Rect::new(end + 6, row + 26, (design.x - end - 5) as u32, 1),
        Color::BLACK
    ));
}

#[test]
fn the_line_at_now_crosses_the_chart() {
    let mut fixture = Fixture::with(sample());
    let research = fixture.bounds(1);
    // 10:00 on the 13th is 11 days and 10 hours after Research starts.
    let now = research.x + ((11.0_f64 * 1440.0 + 600.0) / (1440.0 / 28.0)).round() as i32;
    let timeline = fixture.timeline();

    assert!(fills(
        timeline,
        Rect::new(now - 1, CHART_Y, 2, 300 - 16 - CHART_Y as u32),
        Color::BLACK
    ));
}

#[test]
fn clicking_a_bar_or_a_name_selects_its_row() {
    let mut fixture = Fixture::with(sample());
    let design = fixture.bounds(2);

    fixture.click(middle(design));

    assert_eq!(fixture.timeline().selected(), Some(2));
    assert_eq!(fixture.log, ["selection"]);

    // The name of the fourth row, in the list.
    fixture.click(point(40, CHART_Y + 3 * 26 + 10));

    assert_eq!(fixture.timeline().selected(), Some(4));
    // Dragging a timeline that isn't editable changes nothing.
    fixture.drag(
        middle(design),
        point(middle(design).x + 56, middle(design).y),
    );

    assert_eq!(
        fixture.item(2),
        "2 \"Design\" 2026-11-09 00:00 to 2026-11-18 00:00"
    );
    assert!(!fixture.log.iter().any(|line| line.starts_with("Moved")));
}

#[test]
fn dragging_a_bar_moves_it_by_whole_days() {
    let mut fixture = Fixture::editable();
    let research = fixture.bounds(1);
    let from = middle(research);

    // Two days and a little.
    fixture.drag(from, point(from.x + 60, from.y + 3));

    assert_eq!(
        fixture.item(1),
        "1 \"Research\" 2026-11-04 00:00 to 2026-11-09 00:00"
    );
    assert_eq!(fixture.bounds(1).x, research.x + 56);
    assert_eq!(
        fixture.log,
        [
            "selection",
            "Moved 1 \"Research\" 2026-11-04 00:00 to 2026-11-09 00:00"
        ]
    );
}

#[test]
fn dragging_either_edge_of_a_bar_resizes_it() {
    let mut fixture = Fixture::editable();
    let design = fixture.bounds(2);
    let right = point(design.x + design.w as i32 - 2, design.y + 7);

    fixture.drag(right, point(right.x + 28, right.y));

    assert_eq!(
        fixture.item(2),
        "2 \"Design\" 2026-11-09 00:00 to 2026-11-19 00:00"
    );

    let left = point(design.x + 1, design.y + 7);

    fixture.drag(left, point(left.x - 56, left.y));

    assert_eq!(
        fixture.item(2),
        "2 \"Design\" 2026-11-07 00:00 to 2026-11-19 00:00"
    );
    assert_eq!(
        fixture.log.last().unwrap(),
        "Resized 2 \"Design\" 2026-11-07 00:00 to 2026-11-19 00:00"
    );

    // A bar never ends before a day after it starts.
    let design = fixture.bounds(2);
    let right = point(design.x + design.w as i32 - 2, design.y + 7);

    fixture.drag(right, point(right.x - 400, right.y));

    assert_eq!(
        fixture.item(2),
        "2 \"Design\" 2026-11-07 00:00 to 2026-11-08 00:00"
    );
}

#[test]
fn dragging_a_milestone_moves_it() {
    let mut fixture = Fixture::editable();
    let review = fixture.bounds(5);
    let from = middle(review);

    fixture.drag(from, point(from.x - 28, from.y));

    assert_eq!(
        fixture.item(5),
        "5 \"Review\" 2026-11-29 00:00 to 2026-11-29 00:00"
    );
    assert!(fixture.log.last().unwrap().starts_with("Moved 5"));
}

#[test]
fn at_hours_a_drag_moves_by_quarter_hours() {
    let mut fixture = Fixture::with(
        sample()
            .editable(true)
            .items([TimelineItem::task(
                1,
                "Call",
                day(11, 2, 9, 0),
                day(11, 2, 11, 0),
            )])
            .zoom(TimelineZoom::Hours),
    );
    let call = fixture.bounds(1);
    let from = middle(call);

    assert_eq!(call.w, 96);

    // 24 pixels are 30 minutes.
    fixture.drag(from, point(from.x + 24, from.y));

    assert_eq!(
        fixture.item(1),
        "1 \"Call\" 2026-11-02 09:30 to 2026-11-02 11:30"
    );
}

#[test]
fn a_drag_shows_where_the_bar_would_land_and_escape_abandons_it() {
    let mut fixture = Fixture::editable();
    let research = fixture.bounds(1);
    let from = middle(research);

    fixture.press(from);
    fixture.hover(point(from.x + 28, from.y));

    // The bar where it would land is dithered, and the bar where it was is washed.
    let ghost = Rect::new(research.x + 28 + 1, research.y + 1, 138, 12);
    let marks = calls(fixture.timeline());

    assert!(
        marks
            .iter()
            .any(|call| matches!(call, PaintCall::Dither(area, _, _) if *area == ghost))
    );
    assert!(
        marks
            .iter()
            .any(|call| matches!(call, PaintCall::DitherOverlay(area, _) if *area == research))
    );

    fixture.key(Key::Escape);
    fixture.lift(point(from.x + 28, from.y));

    assert_eq!(
        fixture.item(1),
        "1 \"Research\" 2026-11-02 00:00 to 2026-11-07 00:00"
    );
}

#[test]
fn up_and_down_select_rows_and_plus_and_minus_zoom() {
    let mut fixture = Fixture::with(sample());

    fixture.key(Key::Down);
    fixture.key(Key::Down);

    assert_eq!(fixture.timeline().selected(), Some(2));

    fixture.key(Key::Up);

    assert_eq!(fixture.timeline().selected(), Some(1));

    fixture.key(Key::Char('+'));

    assert_eq!(fixture.timeline().get_zoom(), TimelineZoom::Hours);

    fixture.key(Key::Char('-'));
    fixture.key(Key::Char('-'));

    assert_eq!(fixture.timeline().get_zoom(), TimelineZoom::Weeks);
}

#[test]
fn ctrl_and_the_wheel_zoom_around_the_pointer() {
    let mut fixture = Fixture::with(sample());
    let design = fixture.bounds(2);
    let at = point(design.x, design.y + 7);

    fixture.wheel(at, point(0, 1), Modifiers::CTRL);

    assert_eq!(fixture.timeline().get_zoom(), TimelineZoom::Hours);
    // Design's start was under the pointer, and still is.
    assert!((fixture.bounds(2).x - design.x).abs() <= 1);

    fixture.wheel(at, point(0, -1), Modifiers::CTRL);

    assert_eq!(fixture.timeline().get_zoom(), TimelineZoom::Days);
    assert!((fixture.bounds(2).x - design.x).abs() <= 1);
}

#[test]
fn the_wheel_and_the_arrows_scroll_the_time() {
    let mut fixture = Fixture::with(sample());
    let research = fixture.bounds(1);

    fixture.wheel(middle(research), point(0, -1), Modifiers::SHIFT);

    assert!(fixture.bounds(1).x < research.x);

    let before = fixture.bounds(1).x;

    fixture.key(Key::Left);

    assert!(fixture.bounds(1).x > before);
}

#[test]
fn home_shows_the_time_now_in_the_middle() {
    let mut fixture = Fixture::with(
        sample()
            .items([TimelineItem::task(1, "Long", nov(1), day(12, 31, 0, 0))])
            .now(Date::new(2026, 12, 1).unwrap(), Time::default()),
    );

    fixture.key(Key::Home);

    let long = fixture.bounds(1);
    // December 1 is 30 days after the bar starts.
    let now = long.x + 30 * 28;
    let chart_width = CHART_RIGHT - CHART_X;

    assert!((now - (CHART_X + chart_width / 2)).abs() <= 1, "{now}");
}

#[test]
fn the_list_and_the_chart_scroll_together() {
    let items: Vec<TimelineItem> = (1..=20)
        .map(|n| TimelineItem::task(n, format!("Task {n}"), nov(2), nov(4)))
        .collect();
    let mut fixture = Fixture::with(sample().items(items));
    let first = fixture.bounds(1);

    fixture.wheel(middle(first), point(0, -2), Modifiers::empty());

    let scrolled = fixture.bounds(1);

    assert_eq!(scrolled.y, first.y - 52);

    // The name of the row is drawn beside its bar.
    let mut painter = RecordingPainter::default();

    fixture.timeline().paint(&mut painter);

    let row = painter.calls.iter().find_map(|call| match call {
        PaintCall::Text(area, text, _) if text == "Task 5" => Some(*area),
        _ => None,
    });

    assert_eq!(row.map(|area| area.y), Some(fixture.bounds(5).y - 6));

    // Selecting the last row scrolls it into view.
    fixture.change(|timeline| timeline.select(Some(20)));

    let last = fixture.bounds(20);

    assert!(last.y + last.h as i32 <= 300 - 16);
}

#[test]
fn replacing_the_items_keeps_a_selection_still_there() {
    let mut fixture = Fixture::with(sample());

    fixture.change(|timeline| timeline.select(Some(3)));
    fixture.change(|timeline| timeline.set_items(plan()));

    assert_eq!(fixture.timeline().selected(), Some(3));

    fixture.change(|timeline| timeline.set_items(plan().into_iter().take(2).collect()));

    assert_eq!(fixture.timeline().selected(), None);
}

#[test]
fn properties_set_the_zoom_editing_and_the_list() {
    let mut timeline = Timeline::new();

    assert!(
        timeline
            .set_property("zoom", &PropertyValue::Text("months".into()))
            .unwrap()
    );
    assert!(
        timeline
            .set_property("editable", &PropertyValue::Bool(true))
            .unwrap()
    );
    assert!(
        timeline
            .set_property("list_width", &PropertyValue::Int(200))
            .unwrap()
    );
    assert_eq!(timeline.get_zoom(), TimelineZoom::Months);
    assert!(timeline.is_editable());
    assert_eq!(timeline.get_list_width(), 200);
    assert!(
        timeline
            .set_property("zoom", &PropertyValue::Text("eons".into()))
            .is_err()
    );
    assert!(
        timeline
            .set_property("list_width", &PropertyValue::Int(10))
            .is_err()
    );
}

#[test]
fn the_scroll_bars_follow_the_rows_and_the_time() {
    let items: Vec<TimelineItem> = (1..=20)
        .map(|n| TimelineItem::task(n, format!("Task {n}"), nov(2), day(12, 20, 0, 0)))
        .collect();
    let mut fixture = Fixture::with(sample().items(items));
    let rows = fixture
        .engine
        .widgets()
        .part(fixture.timeline, "rows")
        .unwrap();
    let time = fixture
        .engine
        .widgets()
        .part(fixture.timeline, "time")
        .unwrap();
    let value = |fixture: &mut Fixture, id| {
        fixture
            .engine
            .widgets()
            .get_as::<ScrollBar>(id)
            .unwrap()
            .get_value()
    };

    assert_eq!(value(&mut fixture, rows), 0.0);
    assert_eq!(value(&mut fixture, time), 0.0);

    fixture.change(|timeline| timeline.select(Some(20)));
    fixture.key(Key::Right);

    assert!(value(&mut fixture, rows) > 0.99);
    assert!(value(&mut fixture, time) > 0.0);
}
