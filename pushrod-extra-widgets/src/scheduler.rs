// Scheduler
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

//! # Scheduler
//!
//! A [`Scheduler`] shows the events of a day, a week, or a month, for planning and calendar
//! applications, and lets the user create, move, and resize them by dragging.
//!
//! ```text
//!   [<][>] [Today]  11/22/2026 – 11/28/2026      [Day|Week|Month]
//!            Sun 22  Mon 23  Tue 24  Wed 25  Thu 26  Fri 27  Sat 28
//!   all-day          [Conference    ]
//!     9 AM           [Standup][Bud|Int]
//!    10 AM           [Design ][get|erv]
//! ```
//!
//! The [`Day`](ScheduleView::Day) and [`Week`](ScheduleView::Week) views draw each timed event
//! in the hours it takes, and events that overlap side by side; all-day events are bars above
//! the hours.  The [`Month`](ScheduleView::Month) view draws six weeks, with all-day events as
//! bars and timed events as chips, and `+2 more` where a day has more than fit; clicking that
//! opens the day.  Today is inverted, and a line marks the time now.
//!
//! # The model
//!
//! The scheduler holds no events of its own.  It shows a [`ScheduleSource`], a small trait the
//! application implements over its own data: the scheduler asks it for the events of the days
//! shown ([`ScheduleSource::events`]), and gives it each event the user made
//! ([`ScheduleSource::create`]) or changed ([`ScheduleSource::update`]).  The source may refuse
//! either.  When the data changes some other way, call [`Scheduler::refresh`].
//!
//! Events are in wall-clock time: the scheduler knows no time zones, since Pushrod's locale
//! support has none.  An application that shows another time zone converts its events to it,
//! and says what time it is there with [`Scheduler::now`].  The month and weekday names, the
//! way dates are written, and the first day of the week follow the [locale]; choose the clock
//! with [`Scheduler::time_format`].  Right to left, the days run from the right.
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click an event | selects it |
//! | Drag over empty hours | creates an event there |
//! | Drag over empty days of the all-day row or the month | creates an all-day event |
//! | Drag an event | moves it, to another day too |
//! | Drag the top or bottom edge of a timed event | changes when it starts or ends |
//! | Drag the left or right edge of an all-day bar (day and week) | changes its first or last day |
//! | Click `+2 more` | opens that day |
//! | Wheel, Up, Down | scrolls the hours |
//! | Left, Right | selects the event before or after (swapped right to left) |
//! | Page Up / Page Down | shows the day, week, or month before / after |
//! | Home | shows today |
//! | Escape | abandons a drag |
//!
//! Times snap to [`snap`](Scheduler::snap) minutes, 30 unless set, and an event is never
//! shorter than that.  A timed event stays within one day.
//!
//! The buttons are parts: `"previous"`, `"next"`, `"today"`, `"day"`, `"week"`, and `"month"`,
//! and the scroll bar is `"scroll"`.
//!
//! # Events
//!
//! When the source accepts what the user dragged, the scheduler posts [`ScheduleChanged`] with
//! the event as it now is.  When the user goes to other days or another view, it posts
//! [`ScheduleViewChanged`].  Selecting an event emits the core's `SelectionChanged { id }`.
//! Register for the first two with [`SchedulerCallbacks`].  Changing the scheduler from code
//! emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use std::cell::RefCell;
//! use std::rc::Rc;
//!
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::calendar::Date;
//! use pushrod_extra_widgets::scheduler::{
//!     ScheduleEvent, ScheduleSource, ScheduleView, Scheduler, SchedulerCallbacks,
//! };
//! use pushrod_extra_widgets::time_field::Time;
//!
//! /// The application's events.
//! struct Diary {
//!     events: Vec<ScheduleEvent>,
//! }
//!
//! impl ScheduleSource for Diary {
//!     fn events(&self, first: Date, last: Date) -> Vec<ScheduleEvent> {
//!         let shown = |event: &&ScheduleEvent| event.last_date() >= first && event.date() <= last;
//!
//!         self.events.iter().filter(shown).cloned().collect()
//!     }
//!
//!     fn create(&mut self, event: &ScheduleEvent) -> Option<u64> {
//!         let id = self.events.len() as u64 + 1;
//!
//!         self.events.push(event.clone().with_id(id).with_title("New event"));
//!         Some(id)
//!     }
//!
//!     fn update(&mut self, event: &ScheduleEvent) -> bool {
//!         match self.events.iter_mut().find(|held| held.id() == event.id()) {
//!             Some(held) => *held = event.clone(),
//!             None => return false,
//!         }
//!
//!         true
//!     }
//! }
//!
//! let day = Date::new(2026, 11, 24).unwrap();
//! let nine = Time::new(9, 0, 0).unwrap();
//! let diary = Rc::new(RefCell::new(Diary {
//!     events: vec![ScheduleEvent::new(1, "Standup", day, nine, 30)],
//! }));
//! let mut engine: Engine<u32> = Engine::new(size(600, 460), 30);
//! let scheduler = engine.add_widget(
//!     Scheduler::new(diary.clone())
//!         .view(ScheduleView::Week)
//!         .date(day)
//!         .at(10, 10),
//! );
//!
//! engine.on_schedule_change(scheduler, |changes, _ui, _id, _change, _event| *changes += 1);
//!
//! let scheduler = engine.widgets().get_as::<Scheduler>(scheduler).unwrap();
//! let (first, last) = scheduler.visible_range();
//!
//! assert_eq!((first.day(), last.day()), (22, 28));
//! ```

pub(crate) mod layout;

use std::cell::RefCell;
use std::rc::Rc;

use chrono::Timelike;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::locale::{self, Weekday};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::scroll_bar::{DEFAULT_THICKNESS, ScrollBar};

use crate::calendar::{Date, WEEKDAY_NAMES};
use crate::time_field::{Time, TimeFormat};
use layout::{date_of, day_number, weekday_of};

/// The width of a new scheduler, as in the mockup.
const WIDTH: u32 = 540;

/// The height of a new scheduler, as in the mockup.
const HEIGHT: u32 = 420;

/// The height of the toolbar; the line under it is the next row of pixels.
const TOOLBAR: i32 = 30;

/// Where the toolbar's buttons start, and how high they are.
const BUTTON_TOP: i32 = 4;

/// The width and height of the previous and next buttons, and the height of the others.
const BUTTON_SIZE: u32 = 22;

/// The width of the Today button.
const TODAY_WIDTH: u32 = 52;

/// The width of a view button; the three share their borders.
const VIEW_WIDTH: u32 = 48;

/// The space between the toolbar's ends and its first and last button.
const MARGIN: i32 = 6;

/// Where the title starts.
const TITLE_LEFT: i32 = 116;

/// The width of the column of hours at the start of the day and week views.
const GUTTER: i32 = 48;

/// The height of the day headings of the day and week views.
const HEAD: i32 = 22;

/// The height of the weekday headings of the month view.
const MONTH_HEAD: i32 = 20;

/// The height of an hour.
const HOUR: i32 = 40;

/// The minutes in a day.
const DAY: i32 = 1440;

/// The height of an all-day bar in the day and week views, and the distance to the next.
const BAR: (u32, i32) = (16, 17);

/// The height of a chip or bar in the month view, and the distance to the next.
const CHIP: (u32, i32) = (14, 15);

/// The height of the band of a month's day that holds its number.
const DAY_BAND: i32 = 16;

/// How near an event's edge, in pixels, a press resizes it instead of moving it.
const GRIP: i32 = 4;

/// How far the pointer moves, in pixels, before a press becomes a drag.
const SLACK: i32 = 3;

/// The font size of the title; the headings are 1 smaller, an event's title 2, and the hours,
/// chips, and an event's times 3.
const FONT_SIZE: u16 = 13;

/// The color of the grid's lines.
const RULE: Color = Color::RGBA(200, 200, 200, 255);

/// The color of the headings, the hours, and an event's times.
const SOFT: Color = Color::RGBA(90, 90, 90, 255);

/// The color of the days of another month.
const FAINT: Color = Color::RGBA(150, 150, 150, 255);

/// The fill of an event.
const PAPER: Color = Color::RGBA(236, 236, 236, 255);

/// The parts that are the view buttons, with their labels and views.
const VIEWS: [(&str, &str, ScheduleView); 3] = [
    ("day", "Day", ScheduleView::Day),
    ("week", "Week", ScheduleView::Week),
    ("month", "Month", ScheduleView::Month),
];

/// The scheduler's own properties, in the order a form sets them.
pub(crate) const PROPERTY_NAMES: [&str; 5] =
    ["view", "date", "snap", "time_format", "first_weekday"];

/// The events a scheduler emits, for the registry.
pub(crate) const SCHEDULER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ScheduleChanged",
        "The user created, moved, or resized an event by dragging, and the source accepted it.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("change", "ScheduleChange"),
            PayloadField::new("event", "ScheduleEvent"),
        ],
    )
    .default_event()
    .with_callback("on_schedule_change"),
    EventInfo::new(
        "ScheduleViewChanged",
        "The user went to other days or another view.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("view", "ScheduleView"),
            PayloadField::new("first", "Date"),
            PayloadField::new("last", "Date"),
        ],
    )
    .with_callback("on_schedule_view_change"),
    EventInfo::new(
        "SelectionChanged",
        "The user selected another event, or none.",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_selection_change"),
];

/// One event of a [`Scheduler`]: a title and when it is.  A timed event takes some minutes of
/// one day; an all-day event takes one or more whole days.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::calendar::Date;
/// use pushrod_extra_widgets::scheduler::ScheduleEvent;
/// use pushrod_extra_widgets::time_field::Time;
///
/// let day = |day| Date::new(2026, 11, day).unwrap();
/// let standup = ScheduleEvent::new(1, "Standup", day(24), Time::new(9, 0, 0).unwrap(), 30);
/// let conference = ScheduleEvent::all_day(2, "Conference", day(23), day(24));
///
/// assert_eq!((standup.start().hour(), standup.minutes()), (9, 30));
/// assert!(conference.is_all_day());
/// assert_eq!(conference.last_date(), day(24));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleEvent {
    /// The number the source knows the event by.
    id: u64,
    /// The text drawn on the event.
    title: String,
    /// The day of a timed event, or the first day of an all-day one.
    first: Date,
    /// The same day for a timed event, or the last day of an all-day one.
    last: Date,
    /// The minute of the day a timed event starts; `0` for an all-day one.
    start: i32,
    /// The minute of the day a timed event ends, up to 1440; `0` for an all-day one.
    end: i32,
    /// Whether the event takes whole days.
    all_day: bool,
}

impl ScheduleEvent {
    /// Creates a timed event.
    ///
    /// # Arguments
    ///
    /// * `id` - The number the source knows the event by.
    /// * `title` - The text drawn on the event.
    /// * `date` - The day.
    /// * `start` - When it starts; the seconds are dropped.
    /// * `minutes` - How long it takes, at least one minute.  An event that would run past
    ///   midnight ends at midnight.
    ///
    /// # Returns
    ///
    /// The event.
    pub fn new(id: u64, title: impl Into<String>, date: Date, start: Time, minutes: u32) -> Self {
        let start = i32::from(start.hour()) * 60 + i32::from(start.minute());
        let minutes = minutes.clamp(1, DAY as u32) as i32;

        Self {
            id,
            title: title.into(),
            first: date,
            last: date,
            start,
            end: (start + minutes).min(DAY),
            all_day: false,
        }
    }

    /// Creates an event that takes whole days.
    ///
    /// # Arguments
    ///
    /// * `id` - The number the source knows the event by.
    /// * `title` - The text drawn on the event.
    /// * `first` - The first day.
    /// * `last` - The last day, the same as `first` for one day.  Days given in the other order
    ///   are swapped.
    ///
    /// # Returns
    ///
    /// The event.
    pub fn all_day(id: u64, title: impl Into<String>, first: Date, last: Date) -> Self {
        Self {
            id,
            title: title.into(),
            first: first.min(last),
            last: first.max(last),
            start: 0,
            end: 0,
            all_day: true,
        }
    }

    /// Gives the event another number.  A source uses it to number the event the user made,
    /// which arrives as `0`.
    ///
    /// # Arguments
    ///
    /// * `id` - The number.
    ///
    /// # Returns
    ///
    /// The event, for chaining.
    #[must_use]
    pub fn with_id(mut self, id: u64) -> Self {
        self.id = id;
        self
    }

    /// Gives the event another title.  A source uses it to name the event the user made, which
    /// arrives without one.
    ///
    /// # Arguments
    ///
    /// * `title` - The title.
    ///
    /// # Returns
    ///
    /// The event, for chaining.
    #[must_use]
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Returns the number the source knows the event by.
    ///
    /// # Returns
    ///
    /// The number; `0` for an event the user just made, until the source numbers it.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the text drawn on the event.
    ///
    /// # Returns
    ///
    /// The title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the day of a timed event, or the first day of an all-day one.
    ///
    /// # Returns
    ///
    /// The day.
    pub fn date(&self) -> Date {
        self.first
    }

    /// Returns the last day of the event.
    ///
    /// # Returns
    ///
    /// The last day of an all-day event; for a timed one, the same as [`date`](Self::date).
    pub fn last_date(&self) -> Date {
        self.last
    }

    /// Returns when a timed event starts.
    ///
    /// # Returns
    ///
    /// The time, or midnight for an all-day event.
    pub fn start(&self) -> Time {
        Time::new((self.start / 60) as u8, (self.start % 60) as u8, 0).unwrap_or_default()
    }

    /// Returns how long a timed event takes.
    ///
    /// # Returns
    ///
    /// The minutes, or `0` for an all-day event.
    pub fn minutes(&self) -> u32 {
        (self.end - self.start).max(0) as u32
    }

    /// Returns whether the event takes whole days.
    ///
    /// # Returns
    ///
    /// `true` for an all-day event.
    pub fn is_all_day(&self) -> bool {
        self.all_day
    }

    /// Returns the event's first and last day as day numbers.
    fn days(&self) -> (i32, i32) {
        (day_number(self.first), day_number(self.last))
    }
}

/// The events a [`Scheduler`] shows: the application's own data.  See the
/// [module documentation](self).
pub trait ScheduleSource {
    /// Returns the events to show.
    ///
    /// # Arguments
    ///
    /// * `first` - The first day shown.
    /// * `last` - The last day shown.
    ///
    /// # Returns
    ///
    /// Every event with a day from `first` to `last`, in any order.  Others are ignored.
    fn events(&self, first: Date, last: Date) -> Vec<ScheduleEvent>;

    /// Adds the event the user made by dragging over empty days or hours.
    ///
    /// # Arguments
    ///
    /// * `event` - The event, with the number `0` and no title: the source gives it both.
    ///
    /// # Returns
    ///
    /// The new event's number, or `None` to refuse it.
    fn create(&mut self, event: &ScheduleEvent) -> Option<u64>;

    /// Changes an event the user moved or resized by dragging.
    ///
    /// # Arguments
    ///
    /// * `event` - The event as it should be now, with the number and title it had.
    ///
    /// # Returns
    ///
    /// `true` if the source changed it, `false` to refuse.
    fn update(&mut self, event: &ScheduleEvent) -> bool;
}

/// The source of a scheduler made by a form: it has no events and refuses every change.
struct Detached;

impl ScheduleSource for Detached {
    /// Returns no events.
    ///
    /// # Arguments
    ///
    /// * `_first` - Unused.
    /// * `_last` - Unused.
    ///
    /// # Returns
    ///
    /// An empty list.
    fn events(&self, _first: Date, _last: Date) -> Vec<ScheduleEvent> {
        Vec::new()
    }

    /// Refuses the event.
    ///
    /// # Arguments
    ///
    /// * `_event` - Unused.
    ///
    /// # Returns
    ///
    /// Always `None`.
    fn create(&mut self, _event: &ScheduleEvent) -> Option<u64> {
        None
    }

    /// Refuses the change.
    ///
    /// # Arguments
    ///
    /// * `_event` - Unused.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn update(&mut self, _event: &ScheduleEvent) -> bool {
        false
    }
}

/// How many days a [`Scheduler`] shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ScheduleView {
    /// One day, with its hours.
    Day,
    /// The seven days of a week, with their hours.
    #[default]
    Week,
    /// The six weeks around a month.
    Month,
}

impl ScheduleView {
    /// Returns the view's name, as forms write it.
    fn name(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }
}

/// What the user did to an event of a [`Scheduler`] by dragging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScheduleChange {
    /// Made a new event.
    Created,
    /// Moved an event to another time or day, as long as it was.
    Moved,
    /// Changed when an event starts or ends.
    Resized,
}

/// Payload of the custom event posted when the source accepted an event the user created,
/// moved, or resized.  Receive it with [`SchedulerCallbacks::on_schedule_change`], or with
/// `Engine::on_custom::<ScheduleChanged, _>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleChanged {
    /// The scheduler.
    pub id: WidgetId,
    /// What the user did.
    pub change: ScheduleChange,
    /// The event as it now is, with the number the source gave a new one.
    pub event: ScheduleEvent,
}

/// Payload of the custom event posted when the user goes to other days or another view.
/// Receive it with [`SchedulerCallbacks::on_schedule_view_change`], or with
/// `Engine::on_custom::<ScheduleViewChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduleViewChanged {
    /// The scheduler.
    pub id: WidgetId,
    /// The view now shown.
    pub view: ScheduleView,
    /// The first day now shown.
    pub first: Date,
    /// The last day now shown.
    pub last: Date,
}

/// Registers scheduler callbacks on an [`Engine`].
pub trait SchedulerCallbacks<S> {
    /// Registers a callback that runs each time the user created, moved, or resized an event
    /// and the source accepted it.  The source already holds the change.
    ///
    /// # Arguments
    ///
    /// * `id` - The scheduler.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the scheduler's ID,
    ///   what the user did, and the event as it now is.
    fn on_schedule_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, ScheduleChange, &ScheduleEvent) + 'static;

    /// Registers a callback that runs each time the user goes to other days or another view.
    ///
    /// # Arguments
    ///
    /// * `id` - The scheduler.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the scheduler's ID,
    ///   the view, and the first and last day now shown.
    fn on_schedule_view_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, ScheduleView, Date, Date) + 'static;
}

impl<S: 'static> SchedulerCallbacks<S> for Engine<S> {
    /// See [`SchedulerCallbacks::on_schedule_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The scheduler.
    /// * `callback` - The callback.
    fn on_schedule_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, ScheduleChange, &ScheduleEvent) + 'static,
    {
        self.on_custom::<ScheduleChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.change, &changed.event);
            }
        });
    }

    /// See [`SchedulerCallbacks::on_schedule_view_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The scheduler.
    /// * `callback` - The callback.
    fn on_schedule_view_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, ScheduleView, Date, Date) + 'static,
    {
        self.on_custom::<ScheduleViewChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.view, changed.first, changed.last);
            }
        });
    }
}

/// How an event is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A box in the hours of the day and week views.
    Timed,
    /// An all-day bar.
    Bar,
    /// A line of the month view: a square, the time, and the title.
    Chip,
}

/// Where one event is drawn.  An all-day event may be drawn more than once in the month view,
/// once for each week it is in.
#[derive(Debug, Clone, Copy)]
struct Placed {
    /// The event's place in the scheduler's list.
    index: usize,
    /// Its rectangle, before mirroring.
    area: Rect,
    /// How it is drawn.
    shape: Shape,
}

/// The `+2 more` line of a day of the month view.
#[derive(Debug, Clone, Copy)]
struct More {
    /// The day, as a day number.
    day: i32,
    /// Its rectangle, before mirroring.
    area: Rect,
    /// How many events are not shown.
    count: usize,
}

/// A place the pointer is over: a day, and in the hours a minute of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spot {
    /// The day, as a day number.
    day: i32,
    /// The minute of the day, or `None` in the all-day row and in the month view.
    minute: Option<i32>,
}

/// Which part of an event a drag holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grip {
    /// The whole event: the drag moves it.
    Body,
    /// Its start: the top edge of a timed event, or the first day of a bar.
    Start,
    /// Its end: the bottom edge of a timed event, or the last day of a bar.
    End,
}

/// A press that may become, or is, a drag.
#[derive(Debug, Clone)]
struct Drag {
    /// The event as it was when pressed, or `None` over empty days or hours.
    origin: Option<ScheduleEvent>,
    /// The part of the event held.
    grip: Grip,
    /// Where the button went down.
    anchor: Spot,
    /// The point the button went down at, before mirroring.
    pressed: Point,
    /// Whether the pointer has moved far enough to drag.
    moved: bool,
    /// The event as it would be if the button went up now.
    preview: Option<ScheduleEvent>,
}

/// A day, week, or month of events that the user edits by dragging.  See the
/// [module documentation](self).
pub struct Scheduler {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The buttons and the scroll bar.
    parts: PartList,
    /// The application's events.
    source: Rc<RefCell<dyn ScheduleSource>>,
    /// The events of the days shown, as last read from the source, in order of time.
    events: Vec<ScheduleEvent>,
    /// How many days are shown.
    view: ScheduleView,
    /// The day the view is around.
    date: Date,
    /// The number of the selected event.
    selected: Option<u64>,
    /// The minutes a dragged time snaps to.
    snap: i32,
    /// The clock the times are written on.
    format: TimeFormat,
    /// The first day of the week; `None` for the locale's.
    first_weekday: Option<Weekday>,
    /// The date and time marked as now; `None` for the computer's.
    now: Option<(Date, Time)>,
    /// How far the hours are scrolled, in pixels from midnight; kept within range when read.
    scroll: i32,
    /// Whether the user moved the scroll bar since the parts were last synchronized.
    scroll_moved: bool,
    /// The part of a wheel step not yet scrolled.
    wheel: f32,
    /// The press or drag in progress.
    drag: Option<Drag>,
}

impl std::fmt::Debug for Scheduler {
    /// Writes the scheduler's state; the source is not shown.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// Whether writing succeeded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scheduler")
            .field("view", &self.view)
            .field("date", &self.date)
            .field("events", &self.events)
            .field("selected", &self.selected)
            .field("snap", &self.snap)
            .finish_non_exhaustive()
    }
}

impl Scheduler {
    /// Creates a scheduler that shows the current week, 540 by 420 pixels at the upper
    /// left-hand corner of its parent, as in the mockup.  It takes keyboard focus, snaps to 30
    /// minutes, writes times on the 12-hour clock, and starts scrolled to 8 in the morning.
    ///
    /// # Arguments
    ///
    /// * `source` - The application's events.  The application keeps its own clone of the `Rc`
    ///   to change them, and calls [`refresh`](Self::refresh) when it does.
    ///
    /// # Returns
    ///
    /// The new scheduler.
    pub fn new<S: ScheduleSource + 'static>(source: Rc<RefCell<S>>) -> Self {
        Self::shared(source)
    }

    /// Creates a scheduler with no events that refuses every change.  Forms build schedulers
    /// this way; the application gives one its events with [`set_source`](Self::set_source).
    ///
    /// # Returns
    ///
    /// The new scheduler.
    pub(crate) fn detached() -> Self {
        Self::shared(Rc::new(RefCell::new(Detached)))
    }

    /// Builds the scheduler over a shared source.
    fn shared(source: Rc<RefCell<dyn ScheduleSource>>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::KEYBOARD
                | EventMask::SCROLL,
        );

        let mut scheduler = Self {
            core,
            parts: PartList::new(),
            source,
            events: Vec::new(),
            view: ScheduleView::Week,
            date: Date::today(),
            selected: None,
            snap: 30,
            format: TimeFormat::Hour12,
            first_weekday: None,
            now: None,
            scroll: 8 * HOUR,
            scroll_moved: false,
            wheel: 0.0,
            drag: None,
        };

        scheduler.set_color(Color::WHITE);
        scheduler.set_behavior(Behavior::FOCUSABLE);
        scheduler.refresh();
        scheduler
    }

    /// Sets the upper left-hand corner, relative to the parent.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The days share the width, and the weeks of a month the
    /// height; the hours scroll.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Starts in a view.
    ///
    /// # Arguments
    ///
    /// * `view` - The view; see [`Scheduler::set_view`].
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn view(mut self, view: ScheduleView) -> Self {
        self.set_view(view);
        self
    }

    /// Starts on the day, week, or month a date is in.
    ///
    /// # Arguments
    ///
    /// * `date` - The day; see [`Scheduler::set_date`].
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn date(mut self, date: Date) -> Self {
        self.set_date(date);
        self
    }

    /// Sets the minutes a dragged time snaps to.
    ///
    /// # Arguments
    ///
    /// * `minutes` - The step; see [`Scheduler::set_snap`].
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn snap(mut self, minutes: u32) -> Self {
        self.set_snap(minutes);
        self
    }

    /// Sets the clock the times are written on: 12 hours with AM and PM, or 24 hours.
    ///
    /// # Arguments
    ///
    /// * `format` - The clock.
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn time_format(mut self, format: TimeFormat) -> Self {
        self.set_time_format(format);
        self
    }

    /// Sets the day of the week in the first column, instead of the locale's.
    ///
    /// # Arguments
    ///
    /// * `day` - The day.
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn first_weekday(mut self, day: Weekday) -> Self {
        self.set_first_weekday(Some(day));
        self
    }

    /// Marks this date and time as now, for an application that shows another time zone or a
    /// fixed time.  Without it the scheduler uses the computer's clock each time it is drawn.
    ///
    /// # Arguments
    ///
    /// * `date` - The day inverted as today.
    /// * `time` - The time the line across today is drawn at.
    ///
    /// # Returns
    ///
    /// The scheduler, for chaining.
    #[must_use]
    pub fn now(mut self, date: Date, time: Time) -> Self {
        self.now = Some((date, time));
        self.set_invalidated(true);
        self
    }

    /// Shows the events of another source, read at once.
    ///
    /// # Arguments
    ///
    /// * `source` - The application's events.
    pub fn set_source<S: ScheduleSource + 'static>(&mut self, source: Rc<RefCell<S>>) {
        self.source = source;
        self.drag = None;
        self.refresh();
    }

    /// Reads the events of the days shown from the source again, and redraws.  Call it when the
    /// source changed other than by a drag in this scheduler.
    pub fn refresh(&mut self) {
        let (first, last) = self.visible_range();
        let mut events = self.source.borrow().events(first, last);

        events.retain(|event| event.last >= first && event.first <= last);
        events.sort_by_key(|event| (event.first, event.start, event.id));
        self.events = events;
        self.changed();
    }

    /// Returns the view shown.
    ///
    /// # Returns
    ///
    /// The view.
    pub fn get_view(&self) -> ScheduleView {
        self.view
    }

    /// Shows a day, a week, or a month around the same date, and reads its events.  Emits no
    /// event.
    ///
    /// # Arguments
    ///
    /// * `view` - The view.
    pub fn set_view(&mut self, view: ScheduleView) {
        self.view = view;
        self.drag = None;
        self.refresh();
    }

    /// Returns the date the view is around.
    ///
    /// # Returns
    ///
    /// The day shown, or a day of the week or month shown.
    pub fn get_date(&self) -> Date {
        self.date
    }

    /// Shows the day, week, or month a date is in, and reads its events.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `date` - The day.
    pub fn set_date(&mut self, date: Date) {
        self.date = date;
        self.drag = None;
        self.refresh();
    }

    /// Returns the days shown.
    ///
    /// # Returns
    ///
    /// The first and last day: the same in the day view, a week apart in the week view, and
    /// six weeks apart in the month view, which starts with the week the month's first day is
    /// in.
    pub fn visible_range(&self) -> (Date, Date) {
        let (first, last) = self.span();

        (date_of(first), date_of(last))
    }

    /// Returns the minutes a dragged time snaps to.
    ///
    /// # Returns
    ///
    /// The step, from 1 to 720.
    pub fn get_snap(&self) -> u32 {
        self.snap as u32
    }

    /// Sets the minutes a dragged time snaps to, which is also the shortest event a drag makes.
    ///
    /// # Arguments
    ///
    /// * `minutes` - The step, kept from 1 to 720.
    pub fn set_snap(&mut self, minutes: u32) {
        self.snap = minutes.clamp(1, 720) as i32;
    }

    /// Returns the clock the times are written on.
    ///
    /// # Returns
    ///
    /// The clock.
    pub fn get_time_format(&self) -> TimeFormat {
        self.format
    }

    /// Sets the clock the times are written on.
    ///
    /// # Arguments
    ///
    /// * `format` - 12 hours with AM and PM, or 24 hours.
    pub fn set_time_format(&mut self, format: TimeFormat) {
        self.format = format;
        self.set_invalidated(true);
    }

    /// Returns the day of the week in the first column.
    ///
    /// # Returns
    ///
    /// The day that was set, or else the locale's.
    pub fn get_first_weekday(&self) -> Weekday {
        self.first_weekday
            .unwrap_or_else(|| locale::current().first_weekday())
    }

    /// Sets the day of the week in the first column, and reads the events of the days now
    /// shown.
    ///
    /// # Arguments
    ///
    /// * `day` - The day, or `None` to follow the locale.
    pub fn set_first_weekday(&mut self, day: Option<Weekday>) {
        self.first_weekday = day;
        self.refresh();
    }

    /// Returns the selected event.
    ///
    /// # Returns
    ///
    /// Its number, or `None` when no event is selected.
    pub fn selected(&self) -> Option<u64> {
        self.selected
    }

    /// Selects an event, or none.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `event` - The event's number, or `None`.
    pub fn select(&mut self, event: Option<u64>) {
        self.selected = event;
        self.set_invalidated(true);
    }

    /// Scrolls the hours of the day and week views so that a time is at the top, or as near to
    /// it as the hours go.
    ///
    /// # Arguments
    ///
    /// * `time` - The time.
    pub fn scroll_to(&mut self, time: Time) {
        self.scroll = (i32::from(time.hour()) * 60 + i32::from(time.minute())) * HOUR / 60;
        self.changed();
    }

    /// Returns where an event is drawn, for example to open a popover or an editor beside it.
    ///
    /// # Arguments
    ///
    /// * `event` - The event's number.
    ///
    /// # Returns
    ///
    /// Its rectangle in the scheduler's own coordinates, or `None` if the event is not among
    /// the days shown, or is under `+2 more`.  An all-day event drawn in several weeks of the
    /// month gives the first.
    pub fn event_bounds(&self, event: u64) -> Option<Rect> {
        let (placed, _) = self.arrange();

        placed
            .iter()
            .find(|placed| self.events[placed.index].id == event)
            .map(|placed| self.mirrored(placed.area))
    }

    /// Returns the event drawn at a point, for example to open a context menu for it.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, in the scheduler's own coordinates.
    ///
    /// # Returns
    ///
    /// The event's number, or `None` where there is none.
    pub fn event_at(&self, at: Point) -> Option<u64> {
        let (placed, _) = self.arrange();

        self.hit(&placed, self.unmirrored(at))
            .map(|placed| self.events[placed.index].id)
    }

    /// Repaints, and brings the buttons and the scroll bar up to date before the next frame.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the width and height as signed numbers.
    fn extent(&self) -> (i32, i32) {
        let extent = self.get_size();
        let most = i32::from(u16::MAX) as u32;

        (extent.w.min(most) as i32, extent.h.min(most) as i32)
    }

    /// Returns a rectangle as it is drawn: mirrored right to left.
    fn mirrored(&self, area: Rect) -> Rect {
        if self.is_rtl() {
            Rect::new(
                self.extent().0 - area.x - area.w as i32,
                area.y,
                area.w,
                area.h,
            )
        } else {
            area
        }
    }

    /// Returns a point of the scheduler as the layout counts it: mirrored back right to left.
    fn unmirrored(&self, at: Point) -> Point {
        if self.is_rtl() {
            point(self.extent().0 - 1 - at.x, at.y)
        } else {
            at
        }
    }

    /// Returns the first and last day shown, as day numbers.
    fn span(&self) -> (i32, i32) {
        let week_start = |day: i32| {
            let first = self.get_first_weekday().index() as i32;

            day - (weekday_of(day) as i32 - first).rem_euclid(7)
        };
        let day = day_number(self.date);

        match self.view {
            ScheduleView::Day => (day, day),
            ScheduleView::Week => (week_start(day), week_start(day) + 6),
            ScheduleView::Month => {
                let first = week_start(day - i32::from(self.date.day()) + 1);

                (first, first + 41)
            }
        }
    }

    /// Returns the date a number of days, weeks, or months away, as the view counts.
    fn stepped(&self, steps: i32) -> Date {
        match self.view {
            ScheduleView::Day => date_of(day_number(self.date) + steps),
            ScheduleView::Week => date_of(day_number(self.date) + 7 * steps),
            ScheduleView::Month => {
                let index = (self.date.year() * 12 + i32::from(self.date.month()) - 1 + steps)
                    .clamp(12, 9999 * 12 + 11);
                let (year, month) = (index / 12, (index % 12) as u8 + 1);
                let day = self.date.day().min(Date::days_in(year, month));

                Date::new(year, month, day).unwrap_or(self.date)
            }
        }
    }

    /// Returns the date and the minute marked as now.
    fn current(&self) -> (Date, i32) {
        match self.now {
            Some((date, time)) => (date, i32::from(time.hour()) * 60 + i32::from(time.minute())),
            None => {
                let now = chrono::Local::now();

                (Date::today(), (now.hour() * 60 + now.minute()) as i32)
            }
        }
    }

    /// Returns the columns of days: one in the day view, seven otherwise.
    fn columns(&self) -> i32 {
        match self.view {
            ScheduleView::Day => 1,
            _ => 7,
        }
    }

    /// Returns the left edge of a column of days, before mirroring; the column after the last
    /// gives the right edge of the days.
    fn edge(&self, column: i32) -> i32 {
        let (width, _) = self.extent();

        match self.view {
            ScheduleView::Month => column * width / 7,
            _ => {
                let days = (width - GUTTER - DEFAULT_THICKNESS as i32).max(0);

                GUTTER + column * days / self.columns()
            }
        }
    }

    /// Returns the all-day events of the day or week shown: each one's place in the list, its
    /// first and last column, and its row.
    fn bars(&self) -> Vec<(usize, i32, i32, usize)> {
        let (first, last) = self.span();
        let found: Vec<(usize, i32, i32)> = self
            .events
            .iter()
            .enumerate()
            .filter(|(_, event)| event.all_day)
            .map(|(index, event)| {
                let (from, to) = event.days();

                (index, from.max(first) - first, to.min(last) - first)
            })
            .collect();
        let spans: Vec<(i32, i32)> = found.iter().map(|&(_, from, to)| (from, to)).collect();

        found
            .into_iter()
            .zip(layout::rows(&spans))
            .map(|((index, from, to), row)| (index, from, to, row))
            .collect()
    }

    /// Returns the rows of the all-day area: as many as its bars need, at least one, and no
    /// more than leave two hours in view.
    fn bar_rows(&self, bars: &[(usize, i32, i32, usize)]) -> i32 {
        let (_, height) = self.extent();
        let most = ((height - self.all_day_top() - 5 - 2 * HOUR) / BAR.1).max(1);
        let used = bars.iter().map(|bar| bar.3 as i32 + 1).max().unwrap_or(1);

        used.clamp(1, most)
    }

    /// Returns where the all-day area starts, under the day headings.
    fn all_day_top(&self) -> i32 {
        TOOLBAR + 1 + HEAD
    }

    /// Returns where the hours start, under the all-day area and its line.
    fn grid_top(&self) -> i32 {
        self.all_day_top() + 5 + self.bar_rows(&self.bars()) * BAR.1
    }

    /// Returns the height of the hours in view.
    fn grid_height(&self) -> i32 {
        (self.extent().1 - 1 - self.grid_top()).max(0)
    }

    /// Returns how far the hours can scroll.
    fn max_offset(&self) -> i32 {
        (24 * HOUR - self.grid_height()).max(0)
    }

    /// Returns how far the hours are scrolled, in pixels from midnight.
    fn offset(&self) -> i32 {
        self.scroll.clamp(0, self.max_offset())
    }

    /// Returns where a minute of the day is drawn.
    fn y_of(&self, minute: i32) -> i32 {
        self.grid_top() + minute * HOUR / 60 - self.offset()
    }

    /// Returns where a week of the month view starts; the week after the last gives the bottom.
    fn week_top(&self, week: i32) -> i32 {
        let top = TOOLBAR + 1 + MONTH_HEAD;

        top + week * (self.extent().1 - 1 - top).max(0) / 6
    }

    /// Returns the rectangle of a timed event, before mirroring.
    ///
    /// # Arguments
    ///
    /// * `column` - The day's column.
    /// * `start` - The minute it starts.
    /// * `end` - The minute it ends.
    /// * `slot` - Its column among overlapping events, and how many there are.
    fn timed_area(&self, column: i32, start: i32, end: i32, slot: (usize, usize)) -> Rect {
        let room = self.edge(column + 1) - self.edge(column) - 3;
        let (at, of) = (slot.0 as i32, slot.1.max(1) as i32);
        let left = at * room / of;
        let top = self.y_of(start);

        Rect::new(
            self.edge(column) + 2 + left,
            top,
            ((at + 1) * room / of - left - 1).max(0) as u32,
            (self.y_of(end) - top).max(6) as u32,
        )
    }

    /// Returns the rectangle of an all-day bar of the day or week view, before mirroring.
    fn bar_area(&self, from: i32, to: i32, row: i32) -> Rect {
        Rect::new(
            self.edge(from) + 2,
            self.all_day_top() + 3 + row * BAR.1,
            (self.edge(to + 1) - self.edge(from) - 3).max(0) as u32,
            BAR.0,
        )
    }

    /// Returns the rectangle of a chip or bar of the month view, before mirroring.
    fn chip_area(&self, week: i32, from: i32, to: i32, row: i32) -> Rect {
        Rect::new(
            self.edge(from) + 2,
            self.week_top(week) + DAY_BAND + row * CHIP.1,
            (self.edge(to + 1) - self.edge(from) - 3).max(0) as u32,
            CHIP.0,
        )
    }

    /// Returns where every event of the days shown is drawn, and the `+2 more` lines.
    fn arrange(&self) -> (Vec<Placed>, Vec<More>) {
        match self.view {
            ScheduleView::Month => self.arrange_month(),
            _ => (self.arrange_hours(), Vec::new()),
        }
    }

    /// Lays out the day or week view: the bars, then each day's events side by side.
    fn arrange_hours(&self) -> Vec<Placed> {
        let (first, _) = self.span();
        let bars = self.bars();
        let rows = self.bar_rows(&bars);
        let mut placed: Vec<Placed> = bars
            .into_iter()
            .filter(|bar| (bar.3 as i32) < rows)
            .map(|(index, from, to, row)| Placed {
                index,
                area: self.bar_area(from, to, row as i32),
                shape: Shape::Bar,
            })
            .collect();

        for column in 0..self.columns() {
            let day = date_of(first + column);
            let mine: Vec<usize> = (0..self.events.len())
                .filter(|&index| !self.events[index].all_day && self.events[index].first == day)
                .collect();
            let spans: Vec<(i32, i32)> = mine
                .iter()
                .map(|&index| (self.events[index].start, self.events[index].end))
                .collect();

            for (index, slot) in mine.into_iter().zip(layout::columns(&spans)) {
                let event = &self.events[index];

                placed.push(Placed {
                    index,
                    area: self.timed_area(column, event.start, event.end, slot),
                    shape: Shape::Timed,
                });
            }
        }

        placed
    }

    /// Lays out the month view, a week at a time: the bars in rows, each day's timed events in
    /// the rows left, and a count where a day has more than fit.
    fn arrange_month(&self) -> (Vec<Placed>, Vec<More>) {
        let (first, _) = self.span();
        let mut placed = Vec::new();
        let mut more = Vec::new();

        for week in 0..6 {
            let start = first + week * 7;
            let fit = ((self.week_top(week + 1) - self.week_top(week) - DAY_BAND) / CHIP.1).max(0);
            // Each day's events: the event, its row, and whether it is a bar.
            let mut days: [Vec<(usize, i32, bool)>; 7] = Default::default();
            let bars: Vec<(usize, i32, i32)> = (0..self.events.len())
                .filter(|&index| self.events[index].all_day)
                .filter_map(|index| {
                    let (from, to) = self.events[index].days();

                    (to >= start && from <= start + 6)
                        .then(|| (index, from.max(start) - start, to.min(start + 6) - start))
                })
                .collect();
            let spans: Vec<(i32, i32)> = bars.iter().map(|&(_, from, to)| (from, to)).collect();

            for (&(index, from, to), row) in bars.iter().zip(layout::rows(&spans)) {
                for column in from..=to {
                    days[column as usize].push((index, row as i32, true));
                }
            }

            for (column, day) in days.iter_mut().enumerate() {
                let date = date_of(start + column as i32);
                let mut row = 0;

                for (index, event) in self.events.iter().enumerate() {
                    if event.all_day || event.first != date {
                        continue;
                    }

                    while day.iter().any(|&(_, taken, _)| taken == row) {
                        row += 1;
                    }

                    day.push((index, row, false));
                }
            }

            // A day with more than fit gives its last row to the count.
            let room: Vec<i32> = days
                .iter()
                .map(|day| {
                    if day.iter().all(|&(_, row, _)| row < fit) {
                        fit
                    } else {
                        (fit - 1).max(0)
                    }
                })
                .collect();

            for &(index, from, to) in &bars {
                let row = days[from as usize]
                    .iter()
                    .find(|&&(held, _, bar)| bar && held == index)
                    .map_or(0, |&(_, row, _)| row);
                let mut column = from;

                // One bar for each run of days that show it.
                while column <= to {
                    if row >= room[column as usize] {
                        column += 1;
                        continue;
                    }

                    let mut end = column;

                    while end < to && row < room[end as usize + 1] {
                        end += 1;
                    }

                    placed.push(Placed {
                        index,
                        area: self.chip_area(week, column, end, row),
                        shape: Shape::Bar,
                    });
                    column = end + 1;
                }
            }

            for (column, day) in days.iter().enumerate() {
                let at = column as i32;
                let room = room[column];

                for &(index, row, bar) in day {
                    if !bar && row < room {
                        placed.push(Placed {
                            index,
                            area: self.chip_area(week, at, at, row),
                            shape: Shape::Chip,
                        });
                    }
                }

                let hidden = day.iter().filter(|&&(_, row, _)| row >= room).count();

                if hidden > 0 {
                    more.push(More {
                        day: start + at,
                        area: self.chip_area(week, at, at, room),
                        count: hidden,
                    });
                }
            }
        }

        (placed, more)
    }

    /// Returns the event drawn at a point, the one drawn last first.  Timed events count only
    /// where the hours are in view.
    fn hit<'a>(&self, placed: &'a [Placed], at: Point) -> Option<&'a Placed> {
        let hours = self.view != ScheduleView::Month && at.y >= self.grid_top();

        placed.iter().rev().find(|placed| {
            placed.area.contains(at.x, at.y) && (placed.shape == Shape::Timed) == hours
        })
    }

    /// Returns the day, and in the hours the minute, at a point.
    ///
    /// # Arguments
    ///
    /// * `at` - The point, before mirroring.
    /// * `nearest` - `true` to give the nearest place for a point outside the days, as a drag
    ///   needs; `false` to give `None` there.
    fn spot_at(&self, at: Point, nearest: bool) -> Option<Spot> {
        let (width, height) = self.extent();
        let (first, _) = self.span();
        let bottom = height - 1;

        if self.view == ScheduleView::Month {
            let top = self.week_top(0);
            let inside = (0..width).contains(&at.x) && (top..bottom).contains(&at.y);

            if !nearest && !inside {
                return None;
            }

            let column = (at.x * 7 / width.max(1)).clamp(0, 6);
            let week = ((at.y - top) * 6 / (bottom - top).max(1)).clamp(0, 5);

            return Some(Spot {
                day: first + week * 7 + column,
                minute: None,
            });
        }

        let columns = self.columns();
        let (left, right) = (self.edge(0), self.edge(columns));
        let inside = (left..right).contains(&at.x) && (self.all_day_top()..bottom).contains(&at.y);

        if !nearest && !inside {
            return None;
        }

        let column = ((at.x - left) * columns / (right - left).max(1)).clamp(0, columns - 1);
        let top = self.grid_top();
        let minute =
            (at.y >= top).then(|| ((at.y - top + self.offset()) * 60 / HOUR).clamp(0, DAY));

        Some(Spot {
            day: first + column,
            minute,
        })
    }

    /// Returns the event a drag would leave if the button went up over a spot, snapped.
    fn dragged(&self, drag: &Drag, spot: Spot) -> ScheduleEvent {
        let snap = self.snap;
        let floor = |minute: i32| minute.div_euclid(snap) * snap;
        let round = |minute: i32| (minute + snap / 2).div_euclid(snap) * snap;
        let days = spot.day - drag.anchor.day;
        // Over the all-day row, a time being dragged is the first one in view.
        let above = self.offset() * 60 / HOUR;

        let Some(origin) = &drag.origin else {
            return match drag.anchor.minute {
                Some(from) => {
                    let to = spot.minute.unwrap_or(above);
                    let start = floor(from.min(to)).min(DAY - snap).max(0);

                    ScheduleEvent {
                        id: 0,
                        title: String::new(),
                        first: date_of(drag.anchor.day),
                        last: date_of(drag.anchor.day),
                        start,
                        end: (floor(from.max(to)) + snap).clamp(start + 1, DAY),
                        all_day: false,
                    }
                }
                None => ScheduleEvent::all_day(0, "", date_of(drag.anchor.day), date_of(spot.day)),
            };
        };
        let mut event = origin.clone();
        let (first, last) = origin.days();
        let length = origin.end - origin.start;
        let least = snap.min(length);

        match (drag.grip, drag.anchor.minute.filter(|_| !origin.all_day)) {
            // In the all-day row and in the month, only the days change.
            (Grip::Body, None) => {
                event.first = date_of(first + days);
                event.last = date_of(last + days);
            }
            (Grip::Start, None) => event.first = date_of((first + days).min(last)),
            (Grip::End, None) => event.last = date_of((last + days).max(first)),
            (Grip::Body, Some(from)) => {
                let moved = spot.minute.unwrap_or(above) - from;

                event.start = round(origin.start + moved).clamp(0, DAY - length);
                event.end = event.start + length;
                event.first = date_of(first + days);
                event.last = event.first;
            }
            (Grip::Start, Some(_)) => {
                let minute = spot.minute.unwrap_or(above);

                event.start = round(minute).clamp(0, origin.end - least);
            }
            (Grip::End, Some(_)) => {
                let minute = spot.minute.unwrap_or(above);

                event.end = round(minute).clamp(origin.start + least, DAY);
            }
        }

        event
    }

    /// Selects an event for the user, or none, and announces a change.
    fn choose(&mut self, event: Option<u64>, ctx: &mut EventCtx) {
        if self.selected != event {
            self.selected = event;
            self.set_invalidated(true);
            ctx.emit(Event::SelectionChanged { id: self.get_id() });
        }
    }

    /// Shows a view and a date for the user and, if the days or the view changed, announces it.
    fn show(&mut self, view: ScheduleView, date: Date, ctx: &mut EventCtx) {
        let before = (self.view, self.span());

        self.view = view;
        self.date = date;
        self.drag = None;

        if before == (self.view, self.span()) {
            self.changed();
            return;
        }

        self.refresh();

        let (first, last) = self.visible_range();

        ctx.post(
            EventTarget::ApplicationOnly,
            ScheduleViewChanged {
                id: self.get_id(),
                view,
                first,
                last,
            },
        );
    }

    /// Handles the left button going down: opens a day, holds an event, or starts a new one.
    fn press(&mut self, at: Point, ctx: &mut EventCtx) -> Propagation {
        let (placed, more) = self.arrange();

        if let Some(more) = more.iter().find(|more| more.area.contains(at.x, at.y)) {
            self.show(ScheduleView::Day, date_of(more.day), ctx);
            return Propagation::Stop;
        }

        let held = self.hit(&placed, at).copied();
        let Some(anchor) = self.spot_at(at, held.is_some()) else {
            return Propagation::Continue;
        };
        let origin = held.map(|held| self.events[held.index].clone());
        let grip = match held {
            Some(held) => self.grip(&held, at),
            None => Grip::Body,
        };

        self.choose(origin.as_ref().map(|event| event.id), ctx);
        self.drag = Some(Drag {
            origin,
            grip,
            anchor,
            pressed: at,
            moved: false,
            preview: None,
        });

        Propagation::Stop
    }

    /// Returns the part of an event a press at a point holds.
    fn grip(&self, held: &Placed, at: Point) -> Grip {
        let area = held.area;
        let (first, last) = self.span();
        let (from, to) = self.events[held.index].days();

        match (held.shape, self.view) {
            (Shape::Timed, _) => {
                let edge = GRIP.min(area.h as i32 / 3);

                if at.y < area.y + edge {
                    Grip::Start
                } else if at.y >= area.y + area.h as i32 - edge {
                    Grip::End
                } else {
                    Grip::Body
                }
            }
            (Shape::Bar, ScheduleView::Day | ScheduleView::Week) if area.w as i32 > 3 * GRIP => {
                // An end that is on another day than those shown can't be dragged.
                if at.x < area.x + GRIP && from >= first {
                    Grip::Start
                } else if at.x >= area.x + area.w as i32 - GRIP && to <= last {
                    Grip::End
                } else {
                    Grip::Body
                }
            }
            _ => Grip::Body,
        }
    }

    /// Follows the pointer while the button is down.
    fn follow(&mut self, at: Point) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };

        drag.moved |=
            (at.x - drag.pressed.x).abs() >= SLACK || (at.y - drag.pressed.y).abs() >= SLACK;

        if drag.moved
            && let Some(spot) = self.spot_at(at, true)
        {
            let preview = Some(self.dragged(&drag, spot));

            if preview != drag.preview {
                drag.preview = preview;
                self.set_invalidated(true);
            }
        }

        self.drag = Some(drag);
    }

    /// Ends a drag: gives the source what was dragged and, if it accepts, announces it.
    fn release(&mut self, ctx: &mut EventCtx) {
        let Some(drag) = self.drag.take() else {
            return;
        };

        self.set_invalidated(true);

        let Some(event) = drag.preview else {
            return;
        };
        let (change, number) = match &drag.origin {
            None => match self.source.borrow_mut().create(&event) {
                Some(number) => (ScheduleChange::Created, number),
                None => return,
            },
            Some(origin) => {
                if *origin == event || !self.source.borrow_mut().update(&event) {
                    return;
                }

                let change = match drag.grip {
                    Grip::Body => ScheduleChange::Moved,
                    _ => ScheduleChange::Resized,
                };

                (change, event.id)
            }
        };

        self.refresh();
        self.choose(Some(number), ctx);

        // The event as the source now holds it, with the title it gave a new one.
        let event = self
            .events
            .iter()
            .find(|held| held.id == number)
            .cloned()
            .unwrap_or_else(|| event.with_id(number));

        ctx.post(
            EventTarget::ApplicationOnly,
            ScheduleChanged {
                id: self.get_id(),
                change,
                event,
            },
        );
    }

    /// Scrolls the hours by some pixels.  Returns whether they moved.
    fn scroll_by(&mut self, pixels: i32) -> bool {
        let before = self.offset();

        self.scroll = (before + pixels).clamp(0, self.max_offset());

        if self.scroll == before {
            return false;
        }

        self.changed();
        true
    }

    /// Handles a key press: the keys that scroll, select, and go to other days.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let hours = self.view != ScheduleView::Month;
        // Right to left, the next event is to the left.
        let forward = if self.is_rtl() { Key::Left } else { Key::Right };

        match key {
            Key::Escape if self.drag.is_some() => {
                self.drag = None;
                self.set_invalidated(true);
            }
            Key::PageUp => self.show(self.view, self.stepped(-1), ctx),
            Key::PageDown => self.show(self.view, self.stepped(1), ctx),
            Key::Home => self.show(self.view, self.current().0, ctx),
            Key::Up if hours => {
                self.scroll_by(-HOUR);
            }
            Key::Down if hours => {
                self.scroll_by(HOUR);
            }
            Key::Left | Key::Right if !self.events.is_empty() => {
                let last = self.events.len() - 1;
                let at = self
                    .events
                    .iter()
                    .position(|event| Some(event.id) == self.selected);
                let next = match at {
                    Some(at) if key == forward => (at + 1).min(last),
                    Some(at) => at.saturating_sub(1),
                    None if key == forward => 0,
                    None => last,
                };

                self.choose(Some(self.events[next].id), ctx);
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Returns what is written over the days: the day, the week's first and last day, or the
    /// month.
    fn title(&self) -> String {
        let locale = locale::current();
        let written = |date: Date| locale.format_date(date.year(), date.month(), date.day());
        let (first, last) = self.visible_range();

        match self.view {
            ScheduleView::Day => {
                let weekday = Weekday::ALL[weekday_of(day_number(self.date))];

                format!("{}, {}", locale.weekday_name(weekday), written(self.date))
            }
            ScheduleView::Week => format!("{} \u{2013} {}", written(first), written(last)),
            ScheduleView::Month => {
                let name = locale.month_name(self.date.month()).unwrap_or_default();

                format!("{name} {}", self.date.year())
            }
        }
    }

    /// Returns the font the scheduler's sizes and bold face are made from.
    fn font(&self) -> Font {
        self.style().font.as_ref().map_or_else(
            || Font::default().with_size(FONT_SIZE),
            |style| style.font.clone(),
        )
    }

    /// Draws the day or week view under the toolbar.
    fn paint_hours(&self, pen: &mut Pen<'_>) {
        let (width, height) = self.extent();
        let (first, _) = self.span();
        let (today, minute) = self.current();
        let today = day_number(today);
        let columns = self.columns();
        let top = self.all_day_top();
        let grid = self.grid_top();
        let (left, right) = (self.edge(0), self.edge(columns));
        let locale = locale::current();

        for column in 0..columns {
            let day = first + column;
            let name: String = locale
                .weekday_name(Weekday::ALL[weekday_of(day)])
                .chars()
                .take(3)
                .collect();
            let (x, across) = (self.edge(column), self.edge(column + 1) - self.edge(column));
            let color = if day == today {
                pen.fill(x + 1, TOOLBAR + 2, across - 1, HEAD - 3, pen.ink);
                pen.paper
            } else {
                SOFT
            };

            pen.text(
                Rect::new(x, TOOLBAR + 1, across.max(0) as u32, (HEAD - 1) as u32),
                1,
                false,
                color,
                TextJustify::Center,
                &format!("{name} {}", date_of(day).day()),
            );
        }

        pen.fill(1, top - 1, width - 2, 1, RULE);
        pen.text(
            Rect::new(0, top, (GUTTER - 6) as u32, 22),
            3,
            false,
            SOFT,
            TextJustify::Right,
            "all-day",
        );

        for column in 0..columns {
            pen.fill(self.edge(column), top, 1, height - 1 - top, RULE);
        }

        pen.fill(0, grid - 1, width, 1, pen.ink);

        let (placed, _) = self.arrange();
        let held = self.drag.as_ref().and_then(|drag| drag.origin.as_ref());
        let preview = self.drag.as_ref().and_then(|drag| drag.preview.as_ref());

        for placed in placed.iter().filter(|placed| placed.shape == Shape::Bar) {
            self.paint_event(pen, placed, held.filter(|_| preview.is_some()));
        }

        if let Some(event) = preview.filter(|event| event.all_day) {
            let (from, to) = event.days();
            let (from, to) = (from.max(first) - first, to.min(first + columns - 1) - first);

            if from <= to {
                pen.block(self.bar_area(from, to, 0), &event.title, None, Tone::Ghost);
            }
        }

        // The hours scroll, so nothing of them is drawn above their top.
        pen.clip(Some(Rect::new(
            0,
            grid,
            width.max(0) as u32,
            self.grid_height() as u32,
        )));

        for hour in 0..24 {
            let y = self.y_of(hour * 60);

            if y > grid {
                pen.fill(left, y, right - left, 1, RULE);
                pen.text(
                    Rect::new(0, y - 8, (GUTTER - 6) as u32, 16),
                    3,
                    false,
                    SOFT,
                    TextJustify::Right,
                    &clock(hour * 60, self.format, true),
                );
            }
        }

        for placed in placed.iter().filter(|placed| placed.shape == Shape::Timed) {
            self.paint_event(pen, placed, held.filter(|_| preview.is_some()));
        }

        if let Some(event) = preview.filter(|event| !event.all_day) {
            let column = day_number(event.first) - first;

            if (0..columns).contains(&column) {
                let times = span_text(event.start, event.end, self.format);
                let area = self.timed_area(column, event.start, event.end, (0, 1));

                if event.title.is_empty() {
                    pen.block(area, &times, None, Tone::Ghost);
                } else {
                    pen.block(area, &event.title, Some(&times), Tone::Ghost);
                }
            }
        }

        if (first..first + columns).contains(&today) {
            let column = today - first;
            let (x, across) = (self.edge(column), self.edge(column + 1) - self.edge(column));
            let y = self.y_of(minute);

            pen.fill(x + 1, y - 1, across - 1, 2, pen.ink);
            pen.fill(x + 1, y - 3, 5, 6, pen.ink);
        }

        pen.clip(None);
    }

    /// Draws the month view under the toolbar.
    fn paint_month(&self, pen: &mut Pen<'_>) {
        let (width, _) = self.extent();
        let (first, _) = self.span();
        let today = day_number(self.current().0);
        let locale = locale::current();

        for column in 0..7 {
            let name: String = locale
                .weekday_name(Weekday::ALL[weekday_of(first + column)])
                .chars()
                .take(3)
                .collect();
            let across = self.edge(column + 1) - self.edge(column);

            pen.text(
                Rect::new(
                    self.edge(column),
                    TOOLBAR + 1,
                    across.max(0) as u32,
                    (MONTH_HEAD - 1) as u32,
                ),
                1,
                false,
                SOFT,
                TextJustify::Center,
                &name,
            );
        }

        pen.fill(1, self.week_top(0) - 1, width - 2, 1, RULE);

        for week in 0..6 {
            let (top, bottom) = (self.week_top(week), self.week_top(week + 1));

            if week > 0 {
                pen.fill(1, top - 1, width - 2, 1, RULE);
            }

            for column in 0..7 {
                let day = first + week * 7 + column;
                let date = date_of(day);
                let x = self.edge(column);

                if column > 0 {
                    pen.fill(x, top, 1, bottom - top - 1, RULE);
                }

                let color = if day == today {
                    pen.fill(x + 3, top + 1, 20, DAY_BAND - 1, pen.ink);
                    pen.paper
                } else if date.month() == self.date.month() {
                    pen.ink
                } else {
                    FAINT
                };

                pen.text(
                    Rect::new(x + 3, top + 1, 20, (DAY_BAND - 1) as u32),
                    2,
                    false,
                    color,
                    TextJustify::Center,
                    &date.day().to_string(),
                );
            }
        }

        let (placed, more) = self.arrange();
        let held = self.drag.as_ref().and_then(|drag| drag.origin.as_ref());
        let preview = self.drag.as_ref().and_then(|drag| drag.preview.as_ref());

        for placed in &placed {
            self.paint_event(pen, placed, held.filter(|_| preview.is_some()));
        }

        for more in &more {
            pen.text(
                Rect::new(
                    more.area.x + 3,
                    more.area.y,
                    more.area.w.saturating_sub(3),
                    more.area.h,
                ),
                3,
                false,
                SOFT,
                TextJustify::Left,
                &format!("+{} more", more.count),
            );
        }

        // The days a drag would leave the event on are outlined.
        if let Some(event) = preview {
            let (from, to) = event.days();

            for day in from.max(first)..=to.min(first + 41) {
                let (week, column) = ((day - first) / 7, (day - first) % 7);
                let (x, top) = (self.edge(column), self.week_top(week));
                let area = Rect::new(
                    x + 1,
                    top,
                    (self.edge(column + 1) - x - 1).max(0) as u32,
                    (self.week_top(week + 1) - top - 1).max(0) as u32,
                );

                pen.outline(area, pen.ink);
                pen.outline(
                    Rect::new(
                        area.x + 1,
                        area.y + 1,
                        area.w.saturating_sub(2),
                        area.h.saturating_sub(2),
                    ),
                    pen.ink,
                );
            }
        }
    }

    /// Draws one event where it was placed: inverted when selected, and washed out while it is
    /// the one being dragged.
    fn paint_event(&self, pen: &mut Pen<'_>, placed: &Placed, held: Option<&ScheduleEvent>) {
        let event = &self.events[placed.index];
        let tone = if Some(event.id) == self.selected {
            Tone::Selected
        } else {
            Tone::Plain
        };

        match placed.shape {
            Shape::Timed => {
                let times = span_text(event.start, event.end, self.format);

                pen.block(placed.area, &event.title, Some(&times), tone);
            }
            Shape::Bar => pen.block(placed.area, &event.title, None, tone),
            Shape::Chip => {
                let area = placed.area;
                let color = if tone == Tone::Selected {
                    pen.fill(area.x, area.y, area.w as i32, area.h as i32, pen.ink);
                    pen.paper
                } else {
                    pen.ink
                };

                pen.fill(area.x + 3, area.y + 5, 5, 5, color);
                pen.text(
                    Rect::new(area.x + 11, area.y, area.w.saturating_sub(11), area.h),
                    3,
                    false,
                    color,
                    TextJustify::Left,
                    &format!("{} {}", clock(event.start, self.format, true), event.title),
                );
            }
        }

        if held.is_some_and(|held| held.id == event.id) {
            pen.wash(placed.area);
        }
    }
}

/// How an event's box is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    /// Gray, with a black bar at its start.
    Plain,
    /// Inverted.
    Selected,
    /// Dithered: where a drag would leave the event.
    Ghost,
}

/// Draws the scheduler's shapes, mirrored right to left.
struct Pen<'a> {
    /// The painter, targeting the scheduler.
    p: &'a mut dyn Painter,
    /// The scheduler's width, when it is drawn right to left.
    mirror: Option<i32>,
    /// The color of text, borders, and what is inverted.
    ink: Color,
    /// The background.
    paper: Color,
    /// The title's font; the other sizes are made from it.
    font: Font,
}

impl Pen<'_> {
    /// Returns a rectangle as it is drawn.
    fn place(&self, area: Rect) -> Rect {
        match self.mirror {
            Some(width) => Rect::new(width - area.x - area.w as i32, area.y, area.w, area.h),
            None => area,
        }
    }

    /// Fills a rectangle; one with no width or height draws nothing.
    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, color: Color) {
        if width > 0 && height > 0 {
            let area = self.place(Rect::new(x, y, width as u32, height as u32));

            self.p.fill_rect(area, color);
        }
    }

    /// Draws a rectangle's one-pixel outline.
    fn outline(&mut self, area: Rect, color: Color) {
        if area.w > 0 && area.h > 0 {
            let area = self.place(area);

            self.p.rect(area, color);
        }
    }

    /// Draws white over every other pixel of a rectangle.
    fn wash(&mut self, area: Rect) {
        let area = self.place(area);

        self.p.wash(area, self.paper);
    }

    /// Limits drawing to a rectangle, or to the whole scheduler again.
    fn clip(&mut self, area: Option<Rect>) {
        let area = area.map(|area| self.place(area));

        self.p.clip(area);
    }

    /// Draws one line of text, cut with an ellipsis where it doesn't fit.
    ///
    /// # Arguments
    ///
    /// * `area` - Where to draw it.
    /// * `smaller` - How many sizes smaller than the title it is.
    /// * `bold` - Whether it is bold.
    /// * `color` - Its color.
    /// * `justify` - Where in the area it goes; left and right swap right to left.
    /// * `text` - The text.
    fn text(
        &mut self,
        area: Rect,
        smaller: u16,
        bold: bool,
        color: Color,
        justify: TextJustify,
        text: &str,
    ) {
        if area.w == 0 || area.h == 0 {
            return;
        }

        let size = self.font.size().saturating_sub(smaller).max(1);
        let font = if bold {
            self.font.with_size(size).with_style(FontStyle::BOLD)
        } else {
            self.font.with_size(size)
        };
        let area = self.place(area);

        paint::text(
            self.p,
            area,
            &TextStyle::new(font, color, justify),
            color,
            text,
            Truncate::End,
        );
    }

    /// Draws an event's box: its fill and border, the bar at its start, its title in bold and,
    /// where it is high enough, a second line under it.
    fn block(&mut self, area: Rect, title: &str, second: Option<&str>, tone: Tone) {
        let (x, y, width, height) = (area.x, area.y, area.w as i32, area.h as i32);
        let (fill, color, soft) = match tone {
            Tone::Selected => (self.ink, self.paper, RULE),
            Tone::Plain => (PAPER, self.ink, SOFT),
            Tone::Ghost => (self.paper, self.ink, SOFT),
        };

        self.fill(x, y, width, height, fill);

        if tone == Tone::Ghost && width > 2 && height > 2 {
            let inside = self.place(Rect::new(x + 1, y + 1, area.w - 2, area.h - 2));

            self.p.dither(inside, self.paper, RULE);
        }

        self.outline(area, self.ink);

        if tone == Tone::Plain {
            self.fill(x + 1, y + 1, 3, height - 2, self.ink);
        }

        if width <= 14 {
            return;
        }

        let across = (width - 10) as u32;
        let line = area.h.min(BAR.0);

        self.text(
            Rect::new(x + 7, y, across, line),
            2,
            true,
            color,
            TextJustify::Left,
            title,
        );

        if let Some(second) = second.filter(|_| height >= 30) {
            self.text(
                Rect::new(x + 7, y + 14, across, 14),
                3,
                false,
                soft,
                TextJustify::Left,
                second,
            );
        }
    }
}

/// Writes a minute of the day as the hours and events show it: `9 AM`, `9:30 AM`, or `09:30`.
///
/// # Arguments
///
/// * `minute` - The minute of the day; 1440 is midnight again.
/// * `format` - The clock.
/// * `period` - Whether to write AM or PM on the 12-hour clock.
fn clock(minute: i32, format: TimeFormat, period: bool) -> String {
    let minute = minute.rem_euclid(DAY);
    let (hour, minute) = (minute / 60, minute % 60);

    match format {
        TimeFormat::Hour24 => format!("{hour:02}:{minute:02}"),
        TimeFormat::Hour12 => {
            let shown = if hour % 12 == 0 { 12 } else { hour % 12 };
            let mut text = if minute == 0 {
                shown.to_string()
            } else {
                format!("{shown}:{minute:02}")
            };

            if period {
                text.push_str(if hour < 12 { " AM" } else { " PM" });
            }

            text
        }
    }
}

/// Writes when an event starts and ends: `9 – 9:30 AM`, `11 AM – 1 PM`, or `09:00 – 09:30`.
fn span_text(start: i32, end: i32, format: TimeFormat) -> String {
    let apart = (start < DAY / 2) != (end.rem_euclid(DAY) < DAY / 2);

    format!(
        "{} \u{2013} {}",
        clock(start, format, apart),
        clock(end, format, true)
    )
}

/// Returns the arrow character that points right, or left.
fn arrow(right: bool) -> char {
    if right { '\u{25B6}' } else { '\u{25C0}' }
}

impl Widget for Scheduler {
    /// Returns the scheduler's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the scheduler's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the scheduler and, before the next frame, its buttons.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the scheduler, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.drag = None;
        self.request_arrange_parts();
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let first_weekday = self
            .first_weekday
            .map_or("", |day| WEEKDAY_NAMES[day.index()]);
        let format = match self.format {
            TimeFormat::Hour12 => "12",
            TimeFormat::Hour24 => "24",
        };

        list.push(Property::text("view", self.view.name()));
        list.push(Property::text("date", self.date.to_string()));
        list.push(Property::int("snap", i64::from(self.snap)));
        list.push(Property::text("time_format", format));
        list.push(Property::text("first_weekday", first_weekday));
        list
    }

    /// Sets a property by name; the widget's own, or else a core property.
    ///
    /// # Arguments
    ///
    /// * `name` - The property name.
    /// * `value` - The new value.
    ///
    /// # Returns
    ///
    /// `true` if the value changed, `false` if the widget already had it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the value
    /// is the wrong kind, not a date, out of range, or not one of the names allowed.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "view" => {
                let text = expect_text(name, value)?;
                let view = VIEWS
                    .iter()
                    .map(|&(_, _, view)| view)
                    .find(|view| view.name().eq_ignore_ascii_case(text.trim()))
                    .ok_or_else(|| Error::property(name, "must be day, week, or month"))?;

                track(self, |w| w.set_view(view))
            }
            "date" => {
                let text = expect_text(name, value)?;
                let date = if text.trim().is_empty() {
                    Date::today()
                } else {
                    text.parse().map_err(|_| {
                        Error::property(name, "must be empty or a day such as 2026-11-24")
                    })?
                };

                track(self, |w| w.set_date(date))
            }
            "snap" => {
                let minutes = u32::try_from(expect_int(name, value)?)
                    .ok()
                    .filter(|minutes| (1..=720).contains(minutes))
                    .ok_or_else(|| Error::property(name, "must be from 1 to 720"))?;

                track(self, |w| w.set_snap(minutes))
            }
            "time_format" => {
                let format = match expect_text(name, value)?.trim() {
                    "12" => TimeFormat::Hour12,
                    "24" => TimeFormat::Hour24,
                    _ => return Err(Error::property(name, "must be 12 or 24")),
                };

                track(self, |w| w.set_time_format(format))
            }
            "first_weekday" => {
                let text = expect_text(name, value)?.trim();
                let index = WEEKDAY_NAMES
                    .iter()
                    .position(|day| day.eq_ignore_ascii_case(text));

                if index.is_none() && !text.is_empty() {
                    return Err(Error::property(
                        name,
                        "must be empty or a day such as monday",
                    ));
                }

                track(self, |w| {
                    w.set_first_weekday(index.map(|index| Weekday::ALL[index]));
                })
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the days shown and how many events they have.
    fn accessibility(&self) -> AccessInfo {
        let events = match self.events.len() {
            1 => "1 event".to_string(),
            count => format!("{count} events"),
        };

        AccessInfo::of(self, Role::Group)
            .with_value(format!("{}, {events}", self.title()))
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the frame, the title, and the view; the buttons and the scroll bar draw
    /// themselves.  Colors set with [`Widget::set_style`] override the background, the text,
    /// borders and what is inverted (`foreground`), and the font.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the scheduler.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let (width, _) = self.extent();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or(self.get_color());

        paint::fill(p, paper);

        let mut pen = Pen {
            p,
            mirror: self.is_rtl().then_some(width),
            ink,
            paper,
            font: self.font(),
        };
        let views = VIEWS.len() as i32 * (VIEW_WIDTH as i32 - 1) + 1;
        let room = width - MARGIN - views - 8 - TITLE_LEFT;

        pen.text(
            Rect::new(TITLE_LEFT, BUTTON_TOP, room.max(0) as u32, BUTTON_SIZE),
            0,
            true,
            ink,
            TextJustify::Left,
            &self.title(),
        );
        pen.fill(0, TOOLBAR, width, 1, ink);

        match self.view {
            ScheduleView::Month => self.paint_month(&mut pen),
            _ => self.paint_hours(&mut pen),
        }

        paint::border(p, self.get_size(), ink, 1);
    }

    /// Selects, drags, scrolls, and moves with the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the scheduler.
    /// * `ctx` - Posts and emits the events, and gives the scheduler's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses, drags, wheel steps, and keys it handles;
    /// otherwise [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            self.drag = None;
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: &Point| self.unmirrored(point(at.x - origin.x, at.y - origin.y));

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let at = local(position);

                self.press(at, ctx)
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                let at = local(position);

                self.follow(at);
                Propagation::Stop
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                position,
                ..
            } if self.drag.is_some() => {
                let at = local(position);

                self.follow(at);
                self.release(ctx);
                Propagation::Stop
            }
            Event::Scrolled { precise, .. } if self.view != ScheduleView::Month => {
                self.wheel += -precise.y * HOUR as f32;

                let whole = self.wheel.trunc();

                self.wheel -= whole;

                if whole != 0.0 && self.scroll_by(whole as i32) {
                    Propagation::Stop
                } else {
                    Propagation::Continue
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the scheduler as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the scheduler as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Scheduler {
    /// Creates the previous and next buttons, which repeat while held, Today, the three view
    /// buttons, and the scroll bar of the hours.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let font = Font::default().with_size(FONT_SIZE - 1);

        parts.add(
            "previous",
            GlyphButton::new(arrow(false)).activate_on_press(),
        );
        parts.add("next", GlyphButton::new(arrow(true)).activate_on_press());
        parts.add(
            "today",
            Button::new("Today").without_mnemonic().font(font.clone()),
        );

        for (name, label, _) in VIEWS {
            parts.add(
                name,
                Button::new(label)
                    .without_mnemonic()
                    .toggle()
                    .font(font.clone()),
            );
        }

        parts.add("scroll", ScrollBar::vertical());
    }

    /// Returns the scheduler's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the scheduler's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Puts previous, next, and Today at the start of the toolbar, the view buttons at its
    /// end, and the scroll bar beside the hours.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let (width, height) = self.extent();
        let step = VIEW_WIDTH as i32 - 1;
        let views = width - MARGIN - (VIEWS.len() as i32 * step + 1);
        let top = self.grid_top() - 1;
        let bar = DEFAULT_THICKNESS;
        let mut places = vec![
            (
                "previous",
                Rect::new(MARGIN, BUTTON_TOP, BUTTON_SIZE, BUTTON_SIZE),
            ),
            (
                "next",
                Rect::new(
                    MARGIN + BUTTON_SIZE as i32 - 1,
                    BUTTON_TOP,
                    BUTTON_SIZE,
                    BUTTON_SIZE,
                ),
            ),
            (
                "today",
                Rect::new(
                    MARGIN + 2 * BUTTON_SIZE as i32 + 5,
                    BUTTON_TOP,
                    TODAY_WIDTH,
                    BUTTON_SIZE,
                ),
            ),
            (
                "scroll",
                Rect::new(width - bar as i32, top, bar, (height - top).max(0) as u32),
            ),
        ];

        for (index, (name, _, _)) in VIEWS.into_iter().enumerate() {
            places.push((
                name,
                Rect::new(
                    views + index as i32 * step,
                    BUTTON_TOP,
                    VIEW_WIDTH,
                    BUTTON_SIZE,
                ),
            ));
        }

        places
            .into_iter()
            .filter_map(|(name, area)| self.parts.get(name).map(|id| (id, area)))
            .collect()
    }

    /// Right to left, the previous button is at the right and the view buttons at the left.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Goes to other days, to today, or to another view when a button is clicked, and notes
    /// that the user moved the scroll bar.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Posts `ScheduleViewChanged`.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if !self.is_enabled() {
            return;
        }

        let name = self.parts.name_of(part);

        if matches!(event, Event::ValueChanged { .. }) && name == Some("scroll") {
            self.scroll_moved = true;
            self.request_arrange_parts();
            return;
        }

        // Today and the arrows are clicked; a view button, which stays down, is toggled.
        if !matches!(event, Event::Clicked { .. } | Event::Toggled { .. }) {
            return;
        }

        match name {
            Some("previous") => self.show(self.view, self.stepped(-1), ctx),
            Some("next") => self.show(self.view, self.stepped(1), ctx),
            Some("today") => self.show(self.view, self.current().0, ctx),
            Some(name) => {
                if let Some(&(_, _, view)) = VIEWS.iter().find(|(button, _, _)| *button == name) {
                    self.show(view, self.date, ctx);
                }

                // A click on the view already shown would otherwise leave its button up.
                self.request_arrange_parts();
            }
            None => {}
        }
    }

    /// Follows the scroll bar if the user moved it, then brings the parts up to date: the view
    /// shown is the button held down, the arrows point the way the text reads, and the scroll
    /// bar shows the hours in view, and is hidden in the month.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused: changes are announced as soon as they happen.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        let enabled = self.is_enabled();

        for (name, right) in [("previous", false), ("next", true)] {
            let glyph = arrow(right != self.is_rtl());

            if let Some(button) = self
                .parts
                .get(name)
                .and_then(|id| cache.get_as_mut::<GlyphButton>(id))
            {
                if button.get_glyph() != glyph {
                    button.set_glyph(glyph);
                }

                if button.is_enabled() != enabled {
                    button.set_enabled(enabled);
                    button.set_invalidated(true);
                }
            }
        }

        let buttons = VIEWS
            .iter()
            .map(|&(name, _, view)| (name, self.view == view))
            .chain([("today", false)]);

        for (name, checked) in buttons {
            if let Some(button) = self
                .parts
                .get(name)
                .and_then(|id| cache.get_as_mut::<Button>(id))
            {
                if button.is_checked() != checked {
                    button.set_checked(checked);
                    button.set_invalidated(true);
                }

                if button.is_enabled() != enabled {
                    button.set_enabled(enabled);
                    button.set_invalidated(true);
                }
            }
        }

        let Some(id) = self.parts.get("scroll") else {
            return;
        };
        let most = self.max_offset();

        if std::mem::take(&mut self.scroll_moved)
            && let Some(bar) = cache.get_as::<ScrollBar>(id)
        {
            self.scroll = (bar.get_value() * f64::from(most)).round() as i32;
            self.set_invalidated(true);
        }

        let offset = self.offset();
        let hidden = self.view == ScheduleView::Month;

        if let Some(bar) = cache.get_as_mut::<ScrollBar>(id) {
            if bar.is_hidden() != hidden {
                bar.set_hidden(hidden);
            }

            if bar.is_enabled() != enabled {
                bar.set_enabled(enabled);
            }

            bar.set_proportion(f64::from(self.grid_height()), f64::from(24 * HOUR));

            if most == 0 {
                bar.set_step(0.0);
                bar.set_value(0.0);
            } else {
                bar.set_step(f64::from(HOUR) / f64::from(most));

                if (bar.get_value() * f64::from(most)).round() as i32 != offset {
                    bar.set_value(f64::from(offset) / f64::from(most));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_on_either_clock() {
        use TimeFormat::{Hour12, Hour24};

        assert_eq!(clock(0, Hour12, true), "12 AM");
        assert_eq!(clock(540, Hour12, true), "9 AM");
        assert_eq!(clock(570, Hour12, true), "9:30 AM");
        assert_eq!(clock(720, Hour12, true), "12 PM");
        assert_eq!(clock(810, Hour12, false), "1:30");
        assert_eq!(clock(1440, Hour12, true), "12 AM");
        assert_eq!(clock(570, Hour24, true), "09:30");
        assert_eq!(clock(1380, Hour24, false), "23:00");
    }

    #[test]
    fn a_span_names_the_period_once_unless_it_crosses_noon() {
        use TimeFormat::{Hour12, Hour24};

        assert_eq!(span_text(540, 570, Hour12), "9 \u{2013} 9:30 AM");
        assert_eq!(span_text(660, 780, Hour12), "11 AM \u{2013} 1 PM");
        assert_eq!(span_text(780, 900, Hour12), "1 \u{2013} 3 PM");
        assert_eq!(span_text(540, 570, Hour24), "09:00 \u{2013} 09:30");
    }

    #[test]
    fn a_timed_event_ends_by_midnight_and_lasts_a_minute_at_least() {
        let day = Date::new(2026, 11, 24).unwrap();
        let late = ScheduleEvent::new(1, "Late", day, Time::new(23, 30, 59).unwrap(), 90);
        let short = ScheduleEvent::new(2, "Short", day, Time::new(9, 0, 0).unwrap(), 0);

        assert_eq!((late.start().hour(), late.start().minute()), (23, 30));
        assert_eq!(late.start().second(), 0);
        assert_eq!(late.minutes(), 30);
        assert_eq!(late.last_date(), day);
        assert_eq!(short.minutes(), 1);
    }

    #[test]
    fn an_all_day_event_puts_its_days_in_order() {
        let day = |day| Date::new(2026, 11, day).unwrap();
        let event = ScheduleEvent::all_day(3, "Conference", day(24), day(23));

        assert_eq!((event.date(), event.last_date()), (day(23), day(24)));
        assert!(event.is_all_day());
        assert_eq!(event.minutes(), 0);
    }
}
