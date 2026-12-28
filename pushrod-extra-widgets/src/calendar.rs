// Calendar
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

//! # Calendar
//!
//! A [`Calendar`] shows one month and lets the user choose a day, or a range of days, for
//! scheduling and booking screens.
//!
//! ```text
//!   [<]   November 2026    [>]
//!    S   M   T   W   T   F   S
//!    1   2   3   4   5   6   7
//!    8   9  10  11  12  13  14
//!   15  16  17  18  19  20  21
//!   22  23 [24] 25  26  27  28
//!   29  30
//! ```
//!
//! Today is outlined, and the selection is inverted.  Days outside the [`min`](Calendar::min)
//! and [`max`](Calendar::max) are dithered and can't be chosen.  [`marks`](Calendar::marks) puts
//! a dot under days, such as those with appointments.  The month and weekday names, and the
//! first day of the week, follow the [locale].  Right to left, the week starts
//! at the right.
//!
//! The previous and next buttons are [`GlyphButton`] parts named `"previous"` and `"next"`.
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click a day | chooses it; in a range, the first click starts it and the second ends it |
//! | Shift+click | ends the range at that day |
//! | Previous / next button | shows another month, keeping the selection |
//! | Left, Right / Up, Down | chooses the day before, after / a week before, after |
//! | Page Up / Page Down | goes a month back / forward, taking the chosen day along |
//! | Shift with those keys | moves the end of the range |
//! | Space | does what a click on the focused day does |
//!
//! Once a click or Space has started a range, the arrow and page keys move its end, until
//! another click or Space ends it.
//!
//! # Events
//!
//! When the user changes the selection, the calendar posts [`DateSelected`] with the first and
//! last day, and emits the core's `SelectionChanged { id }`.  When the user goes to another
//! month, it posts [`MonthChanged`], before any `DateSelected`.  Register for them with
//! [`CalendarCallbacks`].  Changing the calendar from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::calendar::{Calendar, CalendarCallbacks, Date};
//!
//! let due = Date::new(2026, 11, 24).unwrap();
//! let mut engine: Engine<Option<Date>> = Engine::new(size(320, 240), 30);
//! let calendar = engine.add_widget(Calendar::new().date(due).at(10, 10));
//!
//! engine.on_date_select(calendar, |chosen, _ui, _id, start, _end| *chosen = Some(start));
//!
//! let calendar = engine.widgets().get_as::<Calendar>(calendar).unwrap();
//!
//! assert_eq!(calendar.get_selection(), Some((due, due)));
//! ```

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use chrono::Datelike;
use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::locale::{self, Weekday};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;

/// The width of a new calendar: seven columns of 26 pixels, as in the mockup.
const WIDTH: u32 = 182;

/// The height of a new calendar: the headings, and six rows of 22 pixels.
const HEIGHT: u32 = 174;

/// The width and height of the previous and next buttons, and the height of the title.
const BUTTON_SIZE: u32 = 18;

/// Where the weekday headings start.
const HEADINGS_TOP: i32 = 22;

/// Where the day grid starts.
const GRID_TOP: i32 = 42;

/// The days in a week, and so the columns of the grid.
const COLUMNS: i32 = 7;

/// The rows of the grid, enough for any month.
const ROWS: i32 = 6;

/// The font size of the title; the days are 1 smaller, and the weekday headings 2.
const FONT_SIZE: u16 = 13;

/// The color of the weekday headings, as in the mockup.
const HEADING: Color = Color::RGBA(90, 90, 90, 255);

/// The space between a day's edge and its focus outline.
const FOCUS_INSET: u32 = 2;

/// The first date a calendar can show.
const FIRST: Date = Date {
    year: 1,
    month: 1,
    day: 1,
};

/// The last date a calendar can show.
const LAST: Date = Date {
    year: 9999,
    month: 12,
    day: 31,
};

/// The parts that are the buttons, with how many months each one goes.
const BUTTONS: [(&str, i32); 2] = [("previous", -1), ("next", 1)];

/// The weekday names forms use, in the order of [`Weekday::ALL`].
pub(crate) const WEEKDAY_NAMES: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// The calendar's own properties, in the order a form sets them: the month comes after the
/// selection, which shows its own month.
pub(crate) const PROPERTY_NAMES: [&str; 8] = [
    "mode",
    "first_weekday",
    "min",
    "max",
    "start",
    "end",
    "month",
    "marks",
];

/// The events a calendar emits, for the registry.
pub(crate) const CALENDAR_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "DateSelected",
        "The user chose a day or changed the range.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("start", "Date"),
            PayloadField::new("end", "Date"),
        ],
    )
    .default_event()
    .with_callback("on_date_select"),
    EventInfo::new(
        "SelectionChanged",
        "The user chose a day or changed the range.",
        EventKind::SelectionChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_selection_change"),
    EventInfo::new(
        "MonthChanged",
        "The user went to another month.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("month", "Date"),
        ],
    )
    .with_callback("on_month_change"),
];

/// A day of the Gregorian calendar, from year 1 to 9999.  Dates compare in order of time, and
/// are written and read as `2026-11-24`; use [`Locale::format_date`](pushrod::locale::Locale::format_date)
/// to show one to the user.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::calendar::Date;
///
/// let due: Date = "2026-11-24".parse().unwrap();
///
/// assert_eq!((due.year(), due.month(), due.day()), (2026, 11, 24));
/// assert_eq!(due.to_string(), "2026-11-24");
/// assert_eq!(Date::new(2026, 2, 30), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    /// The year.
    year: i32,
    /// The month, from 1.
    month: u8,
    /// The day of the month, from 1.
    day: u8,
}

impl Date {
    /// Creates a date.
    ///
    /// # Arguments
    ///
    /// * `year` - The year, `1` to `9999`.
    /// * `month` - The month, `1` to `12`.
    /// * `day` - The day of the month, from `1`.
    ///
    /// # Returns
    ///
    /// The date, or `None` if there is no such day.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let exists = (FIRST.year..=LAST.year).contains(&year)
            && (1..=12).contains(&month)
            && (1..=Self::days_in(year, month)).contains(&day);

        exists.then_some(Self { year, month, day })
    }

    /// Returns today's date in the computer's time zone.
    ///
    /// # Returns
    ///
    /// The date.
    pub fn today() -> Self {
        let now = chrono::Local::now();

        // A clock set outside the supported years counts as the nearest end.
        Self::new(now.year(), now.month() as u8, now.day() as u8)
            .unwrap_or(if now.year() < FIRST.year { FIRST } else { LAST })
    }

    /// Returns the year.
    ///
    /// # Returns
    ///
    /// `1` to `9999`.
    pub fn year(self) -> i32 {
        self.year
    }

    /// Returns the month.
    ///
    /// # Returns
    ///
    /// `1` for January up to `12` for December.
    pub fn month(self) -> u8 {
        self.month
    }

    /// Returns the day of the month.
    ///
    /// # Returns
    ///
    /// `1` to `31`.
    pub fn day(self) -> u8 {
        self.day
    }

    /// Returns the number of days in a month from 1 to 12.
    ///
    /// # Arguments
    ///
    /// * `year` - The year, which decides February's length.
    /// * `month` - The month, `1` to `12`.
    ///
    /// # Returns
    ///
    /// `28` to `31`.
    pub(crate) fn days_in(year: i32, month: u8) -> u8 {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;

        match month {
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => 31,
        }
    }

    /// Returns the first day of the date's month.
    fn first_of_month(self) -> Self {
        Self { day: 1, ..self }
    }

    /// Returns a day of the date's month, or its last day if the month is shorter.
    fn with_day(self, day: u8) -> Self {
        Self {
            day: day.min(Self::days_in(self.year, self.month)),
            ..self
        }
    }

    /// Returns the date some months away, on the same day or the last one of a shorter month.
    /// It stops at the first and last supported month.
    fn plus_months(self, months: i32) -> Self {
        let last = LAST.year * 12 + 11;
        let index = (self.year * 12 + i32::from(self.month) - 1 + months).clamp(12, last);

        Self {
            year: index / 12,
            month: (index % 12) as u8 + 1,
            day: 1,
        }
        .with_day(self.day)
    }

    /// Returns the date at most a month's length of days away.  It stops at the first and last
    /// supported date.
    fn plus_days(self, days: i32) -> Self {
        let day = i32::from(self.day) + days;
        let length = i32::from(Self::days_in(self.year, self.month));

        if day < 1 {
            let before = self.first_of_month().plus_months(-1);

            if before == self.first_of_month() {
                return FIRST;
            }

            let length = i32::from(Self::days_in(before.year, before.month));

            before.with_day((length + day).max(1) as u8)
        } else if day > length {
            let after = self.first_of_month().plus_months(1);

            if after == self.first_of_month() {
                return LAST;
            }

            after.with_day((day - length) as u8)
        } else {
            self.with_day(day as u8)
        }
    }

    /// Returns the date's day of the week, counted from Monday.
    fn weekday_index(self) -> usize {
        // January and February count as months 13 and 14 of the year before, so that a leap day
        // is the last day of its year (Zeller's congruence, shifted to start on Monday).
        let (year, month) = if self.month < 3 {
            (self.year - 1, i32::from(self.month) + 12)
        } else {
            (self.year, i32::from(self.month))
        };
        let days =
            i32::from(self.day) + 13 * (month + 1) / 5 + year + year / 4 - year / 100 + year / 400;

        (days + 5).rem_euclid(7) as usize
    }
}

impl fmt::Display for Date {
    /// Writes the date as `2026-11-24`.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The result of writing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = Error;

    /// Reads a date written as `2026-11-24`.
    ///
    /// # Arguments
    ///
    /// * `text` - The text; spaces around it are ignored.
    ///
    /// # Returns
    ///
    /// The date.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if the text isn't a date in that form, or there is no such
    /// day.
    fn from_str(text: &str) -> Result<Self> {
        let read = || {
            let mut parts = text.trim().splitn(3, '-');
            let year = parts.next()?.parse().ok()?;
            let month = parts.next()?.parse().ok()?;
            let day = parts.next()?.parse().ok()?;

            Self::new(year, month, day)
        };

        read().ok_or_else(|| Error::property("date", "must be a day such as 2026-11-24"))
    }
}

/// What the user can choose in a [`Calendar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarMode {
    /// One day.
    #[default]
    Single,
    /// The days from a first to a last one.
    Range,
}

impl CalendarMode {
    /// Returns the mode's name, as forms write it.
    fn name(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Range => "range",
        }
    }
}

/// Payload of the custom event posted when the user changes a calendar's selection.  Receive it
/// with [`CalendarCallbacks::on_date_select`], or with `Engine::on_custom::<DateSelected, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateSelected {
    /// The calendar.
    pub id: WidgetId,
    /// The chosen day, or the first day of the range.
    pub start: Date,
    /// The last day of the range; the same as `start` when one day is chosen.
    pub end: Date,
}

/// Payload of the custom event posted when the user goes to another month.  Receive it with
/// [`CalendarCallbacks::on_month_change`], or with `Engine::on_custom::<MonthChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthChanged {
    /// The calendar.
    pub id: WidgetId,
    /// The first day of the month now shown.
    pub month: Date,
}

/// The private message a calendar inside a date picker posts to it when the user clicks a day.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DayClicked(pub(crate) Date);

/// Registers calendar callbacks, which get the dates, on an [`Engine`].
pub trait CalendarCallbacks<S> {
    /// Registers a callback that runs each time the user chooses a day or changes the range.
    /// The first click of a range reports that one day.
    ///
    /// # Arguments
    ///
    /// * `id` - The calendar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the calendar's ID, and
    ///   the first and last day, which are the same when one day is chosen.
    fn on_date_select<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Date, Date) + 'static;

    /// Registers a callback that runs each time the user goes to another month, for example to
    /// load that month's [marks](Calendar::set_marks).
    ///
    /// # Arguments
    ///
    /// * `id` - The calendar.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the calendar's ID, and
    ///   the first day of the month now shown.
    fn on_month_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Date) + 'static;
}

impl<S: 'static> CalendarCallbacks<S> for Engine<S> {
    /// See [`CalendarCallbacks::on_date_select`].
    ///
    /// # Arguments
    ///
    /// * `id` - The calendar.
    /// * `callback` - The callback.
    fn on_date_select<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Date, Date) + 'static,
    {
        self.on_custom::<DateSelected, _>(move |state, ui, _source, selected| {
            if selected.id == id {
                callback(state, ui, id, selected.start, selected.end);
            }
        });
    }

    /// See [`CalendarCallbacks::on_month_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The calendar.
    /// * `callback` - The callback.
    fn on_month_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Date) + 'static,
    {
        self.on_custom::<MonthChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.month);
            }
        });
    }
}

/// A month grid for choosing a day or a range of days.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::calendar::{Calendar, Date};
///
/// let day = |day| Date::new(2026, 11, day).unwrap();
/// let stay = Calendar::new().range(day(9), day(13)).min(day(5));
///
/// assert_eq!(stay.get_selection(), Some((day(9), day(13))));
/// assert_eq!(stay.get_month(), day(1));
/// ```
#[derive(Debug)]
pub struct Calendar {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The previous and next buttons.
    parts: PartList,
    /// The first day of the month shown.
    month: Date,
    /// The day the selection started from, and the day the user moves; in either order.
    selection: Option<(Date, Date)>,
    /// Whether a range is started: the next click ends it, and until then the keys move its end.
    open: bool,
    /// What the user can choose.
    mode: CalendarMode,
    /// The first day of the week; `None` for the locale's.
    first_weekday: Option<Weekday>,
    /// The first day that can be chosen.
    min: Option<Date>,
    /// The last day that can be chosen.
    max: Option<Date>,
    /// The days with a dot.
    marks: BTreeSet<Date>,
    /// The day outlined as today; `None` for the computer's date.
    today: Option<Date>,
    /// The date picker this calendar is inside, told of each click and Space.
    pub(crate) picker: Option<WidgetId>,
}

impl Default for Calendar {
    /// The same as [`Calendar::new`].
    ///
    /// # Returns
    ///
    /// The new calendar.
    fn default() -> Self {
        Self::new()
    }
}

impl Calendar {
    /// Creates a calendar that shows the current month with nothing selected, 182 by 174 pixels
    /// at the upper left-hand corner of its parent.  It takes keyboard focus, and one day can be
    /// chosen, without limits.
    ///
    /// # Returns
    ///
    /// The new calendar.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::KEYBOARD);

        let mut calendar = Self {
            core,
            parts: PartList::new(),
            month: Date::today().first_of_month(),
            selection: None,
            open: false,
            mode: CalendarMode::Single,
            first_weekday: None,
            min: None,
            max: None,
            marks: BTreeSet::new(),
            today: None,
            picker: None,
        };

        calendar.set_behavior(Behavior::FOCUSABLE);
        calendar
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
    /// The calendar, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The days share the space under the headings.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Starts with one day chosen, and shows its month.
    ///
    /// # Arguments
    ///
    /// * `date` - The day; see [`Calendar::set_selection`].
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn date(mut self, date: Date) -> Self {
        self.set_selection(Some((date, date)));
        self
    }

    /// Lets the user choose a range ([`CalendarMode::Range`]), starting with this one, and shows
    /// the month of its last day.
    ///
    /// # Arguments
    ///
    /// * `start` - The first day; see [`Calendar::set_selection`].
    /// * `end` - The last day.
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn range(mut self, start: Date, end: Date) -> Self {
        self.set_mode(CalendarMode::Range);
        self.set_selection(Some((start, end)));
        self
    }

    /// Sets whether the user chooses one day or a range.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn mode(mut self, mode: CalendarMode) -> Self {
        self.set_mode(mode);
        self
    }

    /// Starts on the month a date is in.
    ///
    /// # Arguments
    ///
    /// * `month` - Any day of the month; see [`Calendar::set_month`].
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn month(mut self, month: Date) -> Self {
        self.set_month(month);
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
    /// The calendar, for chaining.
    #[must_use]
    pub fn first_weekday(mut self, day: Weekday) -> Self {
        self.set_first_weekday(Some(day));
        self
    }

    /// Sets the first day that can be chosen.
    ///
    /// # Arguments
    ///
    /// * `date` - The day; see [`Calendar::set_limits`].
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn min(mut self, date: Date) -> Self {
        self.set_limits(Some(date), self.max);
        self
    }

    /// Sets the last day that can be chosen.
    ///
    /// # Arguments
    ///
    /// * `date` - The day; see [`Calendar::set_limits`].
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn max(mut self, date: Date) -> Self {
        self.set_limits(self.min, Some(date));
        self
    }

    /// Puts a dot under some days.
    ///
    /// # Arguments
    ///
    /// * `days` - The days, in any month and order.
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn marks(mut self, days: impl IntoIterator<Item = Date>) -> Self {
        self.set_marks(days);
        self
    }

    /// Outlines this day as today, for an application that keeps another time zone or a fixed
    /// date.  Without it the calendar uses the computer's date each time it is drawn.
    ///
    /// # Arguments
    ///
    /// * `date` - The day.
    ///
    /// # Returns
    ///
    /// The calendar, for chaining.
    #[must_use]
    pub fn today(mut self, date: Date) -> Self {
        self.today = Some(date);
        self
    }

    /// Returns the selection.
    ///
    /// # Returns
    ///
    /// The first and last day, the same when one day is chosen, or `None` when nothing is.
    pub fn get_selection(&self) -> Option<(Date, Date)> {
        self.selection
            .map(|(anchor, end)| (anchor.min(end), anchor.max(end)))
    }

    /// Sets the selection, and shows the month of its last day.  Emits no event.  The days are
    /// put in order and moved within the limits; in [`CalendarMode::Single`] only the first is
    /// kept.
    ///
    /// # Arguments
    ///
    /// * `selection` - The first and last day, or `None` to choose nothing.
    pub fn set_selection(&mut self, selection: Option<(Date, Date)>) {
        self.selection = selection.map(|(start, end)| {
            let first = self.limited(start.min(end));

            match self.mode {
                CalendarMode::Single => (first, first),
                CalendarMode::Range => (first, self.limited(start.max(end))),
            }
        });
        self.open = false;

        if let Some((_, end)) = self.selection {
            self.month = end.first_of_month();
        }

        self.changed();
    }

    /// Returns the month shown.
    ///
    /// # Returns
    ///
    /// Its first day.
    pub fn get_month(&self) -> Date {
        self.month
    }

    /// Shows the month a date is in, or the nearest one with a day within the limits.  Keeps the
    /// selection, and emits no event.
    ///
    /// # Arguments
    ///
    /// * `month` - Any day of the month.
    pub fn set_month(&mut self, month: Date) {
        self.month = self.nearest_month(month);
        self.changed();
    }

    /// Returns what the user can choose.
    ///
    /// # Returns
    ///
    /// The mode.
    pub fn get_mode(&self) -> CalendarMode {
        self.mode
    }

    /// Sets whether the user chooses one day or a range.  Going to [`CalendarMode::Single`]
    /// keeps the first day of a range.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `mode` - The mode.
    pub fn set_mode(&mut self, mode: CalendarMode) {
        self.mode = mode;
        self.open = false;

        if mode == CalendarMode::Single {
            self.selection = self.get_selection().map(|(start, _)| (start, start));
        }

        self.changed();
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

    /// Sets the day of the week in the first column.
    ///
    /// # Arguments
    ///
    /// * `day` - The day, or `None` to follow the locale.
    pub fn set_first_weekday(&mut self, day: Option<Weekday>) {
        self.first_weekday = day;
        self.changed();
    }

    /// Returns the first and last day that can be chosen.
    ///
    /// # Returns
    ///
    /// Each limit, or `None` where there is none.
    pub fn limits(&self) -> (Option<Date>, Option<Date>) {
        (self.min, self.max)
    }

    /// Sets the first and last day that can be chosen, and moves the selection and the month
    /// shown within them.  Reversed limits are swapped.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The first day, or `None` for no limit.
    /// * `max` - The last day, or `None` for no limit.
    pub fn set_limits(&mut self, min: Option<Date>, max: Option<Date>) {
        (self.min, self.max) = match (min, max) {
            (Some(min), Some(max)) => (Some(min.min(max)), Some(min.max(max))),
            limits => limits,
        };
        self.selection = self
            .selection
            .map(|(anchor, end)| (self.limited(anchor), self.limited(end)));
        self.set_month(self.month);
    }

    /// Returns the days with a dot.
    ///
    /// # Returns
    ///
    /// The days, in order.
    pub fn get_marks(&self) -> Vec<Date> {
        self.marks.iter().copied().collect()
    }

    /// Puts a dot under these days, and removes the dots there were.
    ///
    /// # Arguments
    ///
    /// * `days` - The days, in any month and order.
    pub fn set_marks(&mut self, days: impl IntoIterator<Item = Date>) {
        self.marks = days.into_iter().collect();
        self.changed();
    }

    /// Repaints, and brings the buttons up to date before the next frame.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Returns the first and last day that can be chosen, with the supported dates as the
    /// limits when none are set.
    fn bounds(&self) -> (Date, Date) {
        (self.min.unwrap_or(FIRST), self.max.unwrap_or(LAST))
    }

    /// Returns the nearest day within the limits.
    fn limited(&self, date: Date) -> Date {
        let (min, max) = self.bounds();

        date.clamp(min, max)
    }

    /// Returns the first day of a date's month, or of the nearest month within the limits.
    fn nearest_month(&self, date: Date) -> Date {
        let (min, max) = self.bounds();

        date.first_of_month()
            .clamp(min.first_of_month(), max.first_of_month())
    }

    /// Returns the month shown as written over the grid, such as `November 2026`.
    fn title(&self) -> String {
        let locale = locale::current();
        let name = locale.month_name(self.month.month).unwrap_or_default();

        format!("{name} {}", self.month.year)
    }

    /// Returns the date outlined as today.
    fn current_day(&self) -> Date {
        self.today.unwrap_or_else(Date::today)
    }

    /// Returns the day the keyboard moves from, always in the month shown: the end of the
    /// selection, or else today, or the same day of this month when that is in another one.
    ///
    /// # Returns
    ///
    /// The day, in the month shown.
    pub(crate) fn focused_day(&self) -> Date {
        let day = self
            .selection
            .map_or_else(|| self.current_day(), |(_, end)| end);

        self.limited(self.month.with_day(day.day))
    }

    /// Returns whether a day is part of the selection.
    fn is_selected(&self, date: Date) -> bool {
        self.get_selection()
            .is_some_and(|(start, end)| (start..=end).contains(&date))
    }

    /// Returns the left edge of a column of the grid, counted in reading order, and its width.
    fn column(&self, index: i32) -> (i32, i32) {
        let width = self.get_size().w.min(i32::from(u16::MAX) as u32) as i32;
        let index = if self.is_rtl() {
            COLUMNS - 1 - index
        } else {
            index
        };
        let left = index * width / COLUMNS;

        (left, (index + 1) * width / COLUMNS - left)
    }

    /// Returns the whole cell of a day of the month shown, including the gaps to its neighbors.
    fn cell(&self, day: u8) -> Rect {
        let first = self.month.weekday_index() as i32;
        let offset = (first - self.get_first_weekday().index() as i32).rem_euclid(COLUMNS);
        let slot = offset + i32::from(day) - 1;
        let (left, width) = self.column(slot % COLUMNS);
        let height = self.get_size().h.min(i32::from(u16::MAX) as u32) as i32;
        let height = (height - GRID_TOP).max(0);
        let row = slot / COLUMNS;
        let top = row * height / ROWS;

        Rect::new(
            left,
            GRID_TOP + top,
            width as u32,
            ((row + 1) * height / ROWS - top) as u32,
        )
    }

    /// Returns the part of a day's cell that is filled or outlined.
    fn day_box(&self, day: u8) -> Rect {
        let cell = self.cell(day);

        Rect::new(
            cell.x + 1,
            cell.y,
            cell.w.saturating_sub(2),
            cell.h.saturating_sub(1),
        )
    }

    /// Returns every day of the month shown.
    fn days(&self) -> impl Iterator<Item = Date> + use<> {
        let month = self.month;

        (1..=Date::days_in(month.year, month.month)).map(move |day| month.with_day(day))
    }

    /// Returns the day at a point in the calendar's own coordinates.
    fn day_at(&self, at: Point) -> Option<Date> {
        self.days().find(|date| {
            let r = self.cell(date.day);

            at.x >= r.x && at.x < r.x + r.w as i32 && at.y >= r.y && at.y < r.y + r.h as i32
        })
    }

    /// Goes to the month of a date for the user and, if it is another one, announces it.
    fn go_to(&mut self, date: Date, ctx: &mut EventCtx) {
        let month = self.nearest_month(date);

        if month == self.month {
            return;
        }

        self.month = month;
        self.changed();
        ctx.post(
            EventTarget::ApplicationOnly,
            MonthChanged {
                id: self.get_id(),
                month,
            },
        );
    }

    /// Chooses a day for the user, shows its month, and announces what changed.
    ///
    /// # Arguments
    ///
    /// * `date` - The day, moved within the limits.
    /// * `extend` - `true` to end the range there, `false` to start again with one day.
    /// * `ctx` - Posts the events.
    fn choose(&mut self, date: Date, extend: bool, ctx: &mut EventCtx) {
        let date = self.limited(date);
        let before = self.get_selection();
        let anchor = match self.selection {
            Some((anchor, _)) if extend => anchor,
            _ => date,
        };

        self.selection = Some((anchor, date));
        self.set_invalidated(true);
        self.go_to(date, ctx);

        if let Some((start, end)) = self.get_selection()
            && before != Some((start, end))
        {
            let id = self.get_id();

            ctx.post(
                EventTarget::ApplicationOnly,
                DateSelected { id, start, end },
            );
            ctx.emit(Event::SelectionChanged { id });
        }
    }

    /// Does what a click on a day does: chooses it, or starts or ends a range.
    fn click(&mut self, date: Date, shift: bool, ctx: &mut EventCtx) {
        let range = self.mode == CalendarMode::Range;
        let extend = range && self.selection.is_some() && (shift || self.open);

        self.choose(date, extend, ctx);
        self.open = range && !extend;

        // Told even when the day was already chosen, so the picker closes.
        if let Some(picker) = self.picker {
            let day = self.limited(date);

            ctx.post(EventTarget::Widget(picker), DayClicked(day));
        }
    }

    /// Handles a key press: the keys that move by day and month, and Space.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let from = self.focused_day();
        let shift = modifiers.intersects(Modifiers::SHIFT);
        // Right to left, the days go leftward.
        let right = if self.is_rtl() { -1 } else { 1 };
        let target = match key {
            Key::Right => from.plus_days(right),
            Key::Left => from.plus_days(-right),
            Key::Up => from.plus_days(-COLUMNS),
            Key::Down => from.plus_days(COLUMNS),
            Key::PageUp => from.plus_months(-1),
            Key::PageDown => from.plus_months(1),
            Key::Char(' ') => {
                self.click(from, shift, ctx);
                return Propagation::Stop;
            }
            _ => return Propagation::Continue,
        };

        if self.selection.is_none() && matches!(key, Key::PageUp | Key::PageDown) {
            self.go_to(target, ctx);
        } else {
            let extend = self.mode == CalendarMode::Range && (shift || self.open);

            self.choose(target, extend, ctx);
            // A plain key keeps a started range open; Shift finishes it.
            self.open &= !shift;
        }

        Propagation::Stop
    }

    /// Draws one day: filled when selected, outlined when it is today, with its dot, and
    /// dithered outside the limits.
    fn paint_day(&self, p: &mut dyn Painter, date: Date, today: Date, style: &TextStyle) {
        let appearance = self.style();
        let ink = style.font_color;
        let bounds = self.day_box(date.day);
        let selected = self.is_selected(date);
        let color = if selected {
            p.fill_rect(bounds, ink);
            appearance.background.unwrap_or(Color::WHITE)
        } else {
            ink
        };

        paint::text(
            p,
            bounds,
            style,
            color,
            &date.day.to_string(),
            Truncate::None,
        );

        if date == today && !selected {
            p.rect(bounds, appearance.border_color.unwrap_or(ink));
        }

        if self.marks.contains(&date) {
            let dot = Rect::new(
                bounds.x + bounds.w as i32 / 2 - 1,
                bounds.y + bounds.h as i32 - 3,
                3,
                2,
            );

            p.fill_rect(dot, color);
        }

        if self.limited(date) != date {
            p.wash(bounds, Color::WHITE);
        }
    }
}

/// Reads an optional date property.
///
/// # Arguments
///
/// * `name` - The property name, for the error.
/// * `text` - The date as `2026-11-24`, or nothing for none.
///
/// # Returns
///
/// The date, or `None` for empty text.
///
/// # Errors
///
/// Returns [`Error::Property`] if the text is not a date.
fn read_date(name: &str, text: &str) -> Result<Option<Date>> {
    if text.trim().is_empty() {
        return Ok(None);
    }

    text.parse()
        .map(Some)
        .map_err(|_| Error::property(name, "must be empty or a day such as 2026-11-24"))
}

/// Writes an optional date property, empty for none.
fn write_date(date: Option<Date>) -> String {
    date.map(|date| date.to_string()).unwrap_or_default()
}

impl Widget for Calendar {
    /// Returns the calendar's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the calendar's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the calendar and, before the next frame, its buttons.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the calendar, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Returns the area inside the day the keyboard moves from.
    ///
    /// # Returns
    ///
    /// The rectangle to outline, or `None` when the days are too small for one.
    fn focus_rect(&self) -> Option<Rect> {
        let day = self.day_box(self.focused_day().day);
        let inside = paint::inset_rect(size(day.w, day.h), FOCUS_INSET)?;

        Some(Rect::new(
            day.x + inside.x,
            day.y + inside.y,
            inside.w,
            inside.h,
        ))
    }

    /// Returns whether the focus outline is on a selected, and so inverted, day.
    ///
    /// # Returns
    ///
    /// `true` for a white outline.
    fn focus_on_dark(&self) -> bool {
        self.is_selected(self.focused_day())
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let (start, end) = self.get_selection().unzip();
        let first_weekday = self
            .first_weekday
            .map_or("", |day| WEEKDAY_NAMES[day.index()]);
        let marks: Vec<String> = self.marks.iter().map(Date::to_string).collect();

        for name in PROPERTY_NAMES {
            let text = match name {
                "mode" => self.mode.name().to_string(),
                "first_weekday" => first_weekday.to_string(),
                "min" => write_date(self.min),
                "max" => write_date(self.max),
                "start" => write_date(start),
                "end" => write_date(end),
                "month" => self.month.to_string(),
                _ => marks.join("\n"),
            };

            list.push(Property::text(name, text));
        }

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  Dates are text such
    /// as `2026-11-24`.  Setting `start` after the end, or `end` before the start, moves the
    /// other one along, and empty text for either clears the selection.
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
    /// is the wrong kind, not a date, or not one of the names allowed.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        if !PROPERTY_NAMES.contains(&name) {
            return set_core_property(self, name, value);
        }

        let text = expect_text(name, value)?;

        match name {
            "mode" => {
                let mode = [CalendarMode::Single, CalendarMode::Range]
                    .into_iter()
                    .find(|mode| mode.name().eq_ignore_ascii_case(text))
                    .ok_or_else(|| Error::property(name, "must be single or range"))?;

                track(self, |w| w.set_mode(mode))
            }
            "first_weekday" => {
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
            "marks" => {
                let marks = text
                    .lines()
                    .map(|line| read_date(name, line))
                    .collect::<Result<Vec<_>>>()?;

                track(self, |w| w.set_marks(marks.into_iter().flatten()))
            }
            _ => {
                let date = read_date(name, text)?;

                track(self, |w| match (name, date) {
                    ("min", _) => w.set_limits(date, w.max),
                    ("max", _) => w.set_limits(w.min, date),
                    ("month", _) => w.set_month(date.unwrap_or_else(|| w.current_day())),
                    ("start", Some(start)) => {
                        let end = w.get_selection().map_or(start, |(_, end)| end.max(start));

                        w.set_selection(Some((start, end)));
                    }
                    (_, Some(end)) => {
                        let start = match w.get_selection() {
                            Some((start, _)) if w.mode == CalendarMode::Range => start.min(end),
                            _ => end,
                        };

                        w.set_selection(Some((start, end)));
                    }
                    (_, None) => w.set_selection(None),
                })
            }
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the chosen day or range, or the month shown when there is none.
    fn accessibility(&self) -> AccessInfo {
        let locale = locale::current();
        let written = |date: Date| locale.format_date(date.year, date.month, date.day);
        let value = match self.get_selection() {
            Some((start, end)) if start == end => written(start),
            Some((start, end)) => format!("{} to {}", written(start), written(end)),
            None => self.title(),
        };

        AccessInfo::of(self, Role::Group)
            .with_value(value)
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the title, the weekday headings, and the days; the buttons draw themselves.  Colors
    /// set with [`Widget::set_style`] override the background, the text and selection
    /// (`foreground`), today's outline (`border_color`), and the font.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the calendar.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let font = appearance.font.as_ref().map_or_else(
            || Font::default().with_size(FONT_SIZE),
            |style| style.font.clone(),
        );
        let style = |smaller: u16, color| {
            let points = font.size().saturating_sub(smaller).max(1);

            TextStyle::new(font.with_size(points), color, TextJustify::Center)
        };

        paint::fill(p, appearance.background.unwrap_or(self.get_color()));
        paint::text(
            p,
            Rect::new(
                BUTTON_SIZE as i32,
                0,
                self.get_size().w.saturating_sub(BUTTON_SIZE * 2),
                BUTTON_SIZE,
            ),
            &style(0, ink),
            ink,
            &self.title(),
            Truncate::End,
        );

        let locale = locale::current();
        let first = self.get_first_weekday().index();
        let color = appearance.foreground.unwrap_or(HEADING);
        let headings = style(2, color);

        for index in 0..COLUMNS {
            let (left, width) = self.column(index);
            let weekday = Weekday::ALL[(first + index as usize) % Weekday::ALL.len()];

            paint::text(
                p,
                Rect::new(left, HEADINGS_TOP, width as u32, BUTTON_SIZE),
                &headings,
                color,
                &locale.weekday_initial(weekday),
                Truncate::None,
            );
        }

        let today = self.current_day();
        let days = style(1, ink);

        for date in self.days() {
            self.paint_day(p, date, today, &days);
        }
    }

    /// Chooses the day pressed, and moves by day and month with the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the calendar.
    /// * `ctx` - Posts and emits the events, and gives the modifier keys and the position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses and keys it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let origin = ctx.origin();
                let at = point(position.x - origin.x, position.y - origin.y);

                match self.day_at(at) {
                    Some(date) if self.limited(date) == date => {
                        let shift = ctx.modifiers().intersects(Modifiers::SHIFT);

                        self.click(date, shift, ctx);
                        Propagation::Stop
                    }
                    _ => Propagation::Continue,
                }
            }
            Event::KeyPressed { key, modifiers, .. } => self.on_key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the calendar as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the calendar as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Calendar {
    /// Creates the previous and next buttons, which repeat while held.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for (name, months) in BUTTONS {
            parts.add(
                name,
                GlyphButton::new(arrow(months > 0)).activate_on_press(),
            );
        }
    }

    /// Returns the calendar's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the calendar's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Puts the buttons at the two ends of the title.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let right = self.get_size().w.saturating_sub(BUTTON_SIZE) as i32;

        BUTTONS
            .into_iter()
            .zip([0, right])
            .filter_map(|((name, _), x)| {
                let area = Rect::new(x, 0, BUTTON_SIZE, BUTTON_SIZE);

                self.parts.get(name).map(|id| (id, area))
            })
            .collect()
    }

    /// Right to left, the previous button is at the right.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Goes a month back or forward for each `Clicked` from a button: the first press and every
    /// repeat.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `ctx` - Posts `MonthChanged`.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, ctx: &mut EventCtx) {
        if !self.is_enabled() || !matches!(event, Event::Clicked { .. }) {
            return;
        }

        let name = self.parts.name_of(part);

        if let Some(&(_, months)) = BUTTONS.iter().find(|(button, _)| name == Some(button)) {
            self.go_to(self.month.plus_months(months), ctx);
        }
    }

    /// Points the buttons the way the text reads, and disables one with no month to go to.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `_ctx` - Unused: the month is announced as soon as it changes.
    fn sync_parts(&mut self, cache: &mut WidgetCache, _ctx: &mut EventCtx) {
        for (name, months) in BUTTONS {
            let target = self.nearest_month(self.month.plus_months(months));
            let enabled = self.is_enabled() && target != self.month;
            let glyph = arrow((months > 0) != self.is_rtl());

            let Some(button) = self
                .parts
                .get(name)
                .and_then(|id| cache.get_as_mut::<GlyphButton>(id))
            else {
                continue;
            };

            if button.get_glyph() != glyph {
                button.set_glyph(glyph);
            }

            if button.is_enabled() != enabled {
                button.set_enabled(enabled);

                // A button held until the last month would otherwise stay inverted.
                if !enabled {
                    let mut state = button.state();

                    state.remove(VisualState::PRESSED);
                    button.set_state(state);
                }

                button.set_invalidated(true);
            }
        }
    }
}

/// Returns the arrow character that points right, or left.
fn arrow(right: bool) -> char {
    if right { '\u{25B6}' } else { '\u{25C0}' }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a date that exists.
    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn weekdays_are_right_across_leap_years_and_centuries() {
        for (text, weekday) in [
            ("1900-03-01", Weekday::Thursday),
            ("1970-01-01", Weekday::Thursday),
            ("2000-02-29", Weekday::Tuesday),
            ("2024-02-29", Weekday::Thursday),
            ("2026-11-24", Weekday::Tuesday),
            ("2027-01-01", Weekday::Friday),
        ] {
            assert_eq!(date(text).weekday_index(), weekday.index(), "{text}");
        }
    }

    #[test]
    fn every_day_follows_the_one_before() {
        let mut day = date("1999-12-01");

        while day < date("2004-03-31") {
            let next = day.plus_days(1);

            assert!(next > day);
            assert_eq!(next.plus_days(-1), day);
            assert_eq!(next.weekday_index(), (day.weekday_index() + 1) % 7);
            assert_eq!(day.plus_days(7).plus_days(-7), day);

            day = next;
        }
    }

    #[test]
    fn months_keep_the_day_or_stop_at_the_last_one() {
        assert_eq!(date("2026-11-24").plus_months(1), date("2026-12-24"));
        assert_eq!(date("2026-12-31").plus_months(2), date("2027-02-28"));
        assert_eq!(date("2024-01-31").plus_months(1), date("2024-02-29"));
        assert_eq!(date("2026-01-15").plus_months(-1), date("2025-12-15"));
    }

    #[test]
    fn arithmetic_stops_at_the_supported_dates() {
        assert_eq!(FIRST.plus_days(-1), FIRST);
        assert_eq!(date("0001-01-05").plus_days(-7), FIRST);
        assert_eq!(LAST.plus_days(7), LAST);
        assert_eq!(FIRST.plus_months(-1), FIRST);
        assert_eq!(LAST.plus_months(1), LAST);
    }
}
