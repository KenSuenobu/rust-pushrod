// Date Picker Widget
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

//! # Date picker
//!
//! A date field with a drop-down month calendar.
//!
//! ```text
//!   ┌────────────┬───┐
//!   │ 11/24/2026 │ ▼ │
//!   └────────────┴─▲─┘
//!        ┌─────────┴─┐
//!        │ calendar  │
//!        └───────────┘
//! ```
//!
//! [`DatePicker`] is a [`Composite`] of a masked [`TextField`] (the `field` part), a
//! [`GlyphButton`] (`button`), and a [`Popover`] (`popover`) holding a
//! [`Calendar`].  The date typed and the date chosen are always the same one.
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Type a date in the field | the value changes as soon as the text is a date within the limits |
//! | Return, or leave the field | a date outside the limits moves to the nearest one; text that is not a date is put back |
//! | Up, Down in the field | steps the day, month, or year under the caret, and selects it |
//! | Press the button, or Alt+Down in the field | opens the calendar (the button also closes it) |
//! | Click a day, or press Space or Return on it | fills the field and closes the calendar |
//! | Escape, or press outside | closes the calendar and keeps the value |
//!
//! Stepping changes only the part under the caret: the day goes round within its month, and the
//! month within its year.
//!
//! # Events
//!
//! When the user changes the value, the picker emits `ValueChanged`, for
//! `Engine::on_value_change`, and posts [`DateChanged`], whose callback
//! ([`DatePickerCallbacks::on_date_change`]) gets the date.  Changing the value from code emits
//! nothing.
//!
//! ```mermaid
//! stateDiagram-v2
//!     [*] --> Closed
//!     Closed --> Closed: type or step a date (ValueChanged)
//!     Closed --> Open: button or Alt+Down (PopoverOpened)
//!     Open --> Closed: choose a day (ValueChanged)
//!     Open --> Closed: Escape or outside press
//! ```
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::calendar::Date;
//! use pushrod_extra_widgets::date_picker::{DatePicker, DatePickerCallbacks};
//!
//! let mut engine: Engine<Option<Date>> = Engine::new(size(320, 260), 30);
//! let day = |day| Date::new(2026, 11, day).unwrap();
//! let due = engine.add_widget(DatePicker::new().value(day(24)).min(day(1)).at(52, 12));
//!
//! engine.on_date_change(due, |chosen, _ui, _id, date| *chosen = Some(date));
//!
//! let picker = engine.widgets().get_as::<DatePicker>(due).unwrap();
//!
//! assert_eq!(picker.get_value(), Some(day(24)));
//! ```

use std::ops::Range;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventTarget, Propagation,
};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::locale::{self, DateOrder};
use pushrod::paint::{self, Painter};
use pushrod::properties::{Property, core_properties, expect_text, set_core_property, track};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{ROOT_WIDGET_ID, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::panel::Panel;
use pushrod_widgets::text_field::TextField;

use crate::calendar::{Calendar, Date, DayClicked};
use crate::popover::{self, NOTCH, Popover, Side};

/// The name of the field part.
const FIELD_PART: &str = "field";

/// The name of the button part.
const BUTTON_PART: &str = "button";

/// The name of the popover part.
const POPOVER_PART: &str = "popover";

/// The size of a date picker made by [`DatePicker::new`], as in the mockup.
const PICKER_SIZE: Size = Size { w: 146, h: 26 };

/// The width of the button, as in the mockup.
const BUTTON_WIDTH: u32 = 22;

/// The room a text field keeps around its edit area for the focus ring.
const RING: u32 = 2;

/// The size of the popover, notch included.
const POPOVER_SIZE: Size = Size { w: 212, h: 192 };

/// The calendar's bounds inside the popover's content: seven columns of 27 pixels.
const CALENDAR_BOUNDS: Rect = Rect {
    x: 11,
    y: 8,
    w: 189,
    h: 174,
};

/// How far the popover reaches past the picker's leading edge, as in the mockup.
const POPOVER_OUTSET: i32 = 10;

/// The picker's own properties, in the order a form sets them: the value comes after the limits.
pub(crate) const PROPERTY_NAMES: [&str; 4] = ["format", "min", "max", "value"];

/// The events a date picker emits, for the registry.
pub(crate) const DATE_PICKER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user typed or chose another date.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_value_change"),
    EventInfo::new(
        "DateChanged",
        "The user typed or chose another date.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("date", "Date"),
        ],
    )
    .with_callback("on_date_change"),
];

/// Payload of the custom event posted when the user changes a date picker's value.  Receive it
/// with [`DatePickerCallbacks::on_date_change`], or with `Engine::on_custom::<DateChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateChanged {
    /// The date picker.
    pub id: WidgetId,
    /// The date typed or chosen.
    pub date: Date,
}

/// Registers date picker callbacks, which get the date, on an [`Engine`].
pub trait DatePickerCallbacks<S> {
    /// Registers a callback that runs each time the user types, steps, or chooses another date.
    ///
    /// # Arguments
    ///
    /// * `id` - The date picker.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the picker's ID, and
    ///   the date.
    fn on_date_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Date) + 'static;
}

impl<S: 'static> DatePickerCallbacks<S> for Engine<S> {
    /// See [`DatePickerCallbacks::on_date_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The date picker.
    /// * `callback` - The callback.
    fn on_date_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, Date) + 'static,
    {
        self.on_custom::<DateChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.date);
            }
        });
    }
}

/// One of the three parts of a written date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DatePart {
    /// The year, four digits.
    Year,
    /// The month, two digits.
    Month,
    /// The day, two digits.
    Day,
}

/// How the field writes a date: the order of its parts and the character between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DateFormat {
    /// The order of the parts.
    order: DateOrder,
    /// The character between two parts.
    separator: char,
}

impl DateFormat {
    /// Creates a format.  A letter, digit, or control character would be read as part of the
    /// date or of the mask, so `/` takes its place.
    fn new(order: DateOrder, separator: char) -> Self {
        let separator = if separator.is_alphanumeric() || separator.is_control() {
            '/'
        } else {
            separator
        };

        Self { order, separator }
    }

    /// Returns the current locale's format, with two digits for the month and the day.
    fn of_locale() -> Self {
        let locale = locale::current();
        let separator = locale.date_separator().trim().chars().next();

        Self::new(locale.date_order(), separator.unwrap_or('/'))
    }

    /// Returns the parts in the order written.
    fn parts(self) -> [DatePart; 3] {
        use DatePart::{Day, Month, Year};

        match self.order {
            DateOrder::DayMonthYear => [Day, Month, Year],
            DateOrder::YearMonthDay => [Year, Month, Day],
            _ => [Month, Day, Year],
        }
    }

    /// Returns where each part is in the text, in `char`s.
    fn ranges(self) -> [(DatePart, Range<usize>); 3] {
        let mut start = 0;

        self.parts().map(|part| {
            let length = if part == DatePart::Year { 4 } else { 2 };
            let range = start..start + length;

            start = range.end + 1;
            (part, range)
        })
    }

    /// Returns the part the caret is in, or just after.
    fn part_at(self, caret: usize) -> (DatePart, Range<usize>) {
        let [first, second, third] = self.ranges();

        if caret >= third.1.start {
            third
        } else if caret >= second.1.start {
            second
        } else {
            first
        }
    }

    /// Builds the text with each part written by `part`, and the separators between them.
    fn join(self, part: impl Fn(DatePart) -> String) -> String {
        self.parts().map(part).join(&self.separator.to_string())
    }

    /// Returns the field's mask, such as `99/99/9999`.
    fn mask(self) -> String {
        self.join(|part| "9".repeat(if part == DatePart::Year { 4 } else { 2 }))
    }

    /// Returns the format as forms write it, such as `mm/dd/yyyy`.
    fn name(self) -> String {
        self.join(|part| match part {
            DatePart::Year => "yyyy".to_string(),
            DatePart::Month => "mm".to_string(),
            DatePart::Day => "dd".to_string(),
        })
    }

    /// Reads a format written as [`DateFormat::name`] writes it, in any letter case.
    fn from_name(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase();
        let separator = name.chars().find(|c| !matches!(c, 'y' | 'm' | 'd'))?;

        [
            DateOrder::MonthDayYear,
            DateOrder::DayMonthYear,
            DateOrder::YearMonthDay,
        ]
        .into_iter()
        .map(|order| Self::new(order, separator))
        .find(|format| format.name() == name)
    }

    /// Writes a date.
    fn write(self, date: Date) -> String {
        self.join(|part| match part {
            DatePart::Year => format!("{:04}", date.year()),
            DatePart::Month => format!("{:02}", date.month()),
            DatePart::Day => format!("{:02}", date.day()),
        })
    }

    /// Reads a complete date, or `None` if the text is unfinished or there is no such day.
    fn read(self, text: &str) -> Option<Date> {
        let chars: Vec<char> = text.chars().collect();
        let [mut year, mut month, mut day] = [0, 0, 0];

        if chars.len() != self.mask().chars().count() {
            return None;
        }

        for (part, range) in self.ranges() {
            let digits: String = chars.get(range)?.iter().collect();
            let number: i32 = digits.parse().ok()?;

            match part {
                DatePart::Year => year = number,
                DatePart::Month => month = number,
                DatePart::Day => day = number,
            }
        }

        Date::new(year, u8::try_from(month).ok()?, u8::try_from(day).ok()?)
    }
}

/// Returns a date with one part moved, the others kept.  The day goes round within its month and
/// the month within its year; the year stops at 1 and 9999.
fn step(date: Date, part: DatePart, by: i32) -> Date {
    let (mut year, mut month) = (date.year(), date.month());
    let mut day = date.day();
    let round = |value: u8, count: u8| (i32::from(value) - 1 + by).rem_euclid(i32::from(count)) + 1;

    match part {
        DatePart::Year => year = (year + by).clamp(1, 9999),
        DatePart::Month => month = round(month, 12) as u8,
        DatePart::Day => day = round(day, Date::days_in(year, month)) as u8,
    }

    Date::new(year, month, day.min(Date::days_in(year, month))).unwrap_or(date)
}

/// What a date picker has to do the next time its parts are synced (when it can reach them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    /// Open the calendar.
    Open,
    /// Open the calendar, or close it if it is open.
    Toggle,
    /// Take a day clicked in the calendar, and close it.
    Choose(Date),
    /// Take the calendar's selected day, and close it.
    ChooseSelected,
    /// Read the field while the user types.
    Typed,
    /// Read the field as finished, and rewrite it.
    Commit,
    /// Step the part under the caret.
    Step(i32),
}

/// A date field with a drop-down month calendar.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod::locale::DateOrder;
/// use pushrod_extra_widgets::calendar::Date;
/// use pushrod_extra_widgets::date_picker::DatePicker;
///
/// let day = |day| Date::new(2026, 11, day).unwrap();
/// let due = DatePicker::new()
///     .format(DateOrder::DayMonthYear, '.')
///     .max(day(20))
///     .value(day(24));
///
/// assert_eq!(due.get_value(), Some(day(20)));
/// ```
#[derive(Debug)]
pub struct DatePicker {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The field, the button, and the popover.
    parts: PartList,
    /// The calendar, inside the popover's content.
    calendar: Option<WidgetId>,
    /// The date.
    value: Option<Date>,
    /// The format the application chose; `None` for the locale's.
    format: Option<DateFormat>,
    /// The format the field was last written in.
    shown: Option<DateFormat>,
    /// The first date allowed.
    min: Option<Date>,
    /// The last date allowed.
    max: Option<Date>,
    /// The day outlined as today; `None` for the computer's date.
    today: Option<Date>,
    /// What to do at the next sync.
    requests: Vec<Request>,
    /// Whether the field must be written again from the value.
    stale: bool,
}

impl Default for DatePicker {
    /// The same as [`DatePicker::new`].
    ///
    /// # Returns
    ///
    /// The new date picker.
    fn default() -> Self {
        Self::new()
    }
}

impl DatePicker {
    /// Creates an empty date picker without limits, 146 by 26 pixels at the upper left-hand
    /// corner of its parent, that writes dates as the locale does.
    ///
    /// # Returns
    ///
    /// The new date picker.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), PICKER_SIZE);

        // Keys on their way to the field, messages from the calendar, and the popover closing.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::CUSTOM | EventMask::ENGINE);

        Self {
            core,
            parts: PartList::new(),
            calendar: None,
            value: None,
            format: None,
            shown: None,
            min: None,
            max: None,
            today: None,
            requests: Vec::new(),
            stale: true,
        }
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
    /// The date picker, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, with the button and the room for the field's focus ring.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The date picker, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the date to start with, moved within the limits.
    ///
    /// # Arguments
    ///
    /// * `date` - The date.
    ///
    /// # Returns
    ///
    /// The date picker, for chaining.
    #[must_use]
    pub fn value(mut self, date: Date) -> Self {
        self.set_value(Some(date));
        self
    }

    /// Writes dates in this order, whatever the locale, with two digits for the month and the
    /// day and four for the year.
    ///
    /// # Arguments
    ///
    /// * `order` - The order of the month, day, and year.
    /// * `separator` - The character between them, such as `/`, `.`, or `-`.  A letter or a
    ///   digit is replaced by `/`.
    ///
    /// # Returns
    ///
    /// The date picker, for chaining.
    #[must_use]
    pub fn format(mut self, order: DateOrder, separator: char) -> Self {
        self.format = Some(DateFormat::new(order, separator));
        self.changed();
        self
    }

    /// Sets the first date allowed.
    ///
    /// # Arguments
    ///
    /// * `date` - The date.
    ///
    /// # Returns
    ///
    /// The date picker, for chaining.
    #[must_use]
    pub fn min(mut self, date: Date) -> Self {
        self.set_limits(Some(date), self.max);
        self
    }

    /// Sets the last date allowed.
    ///
    /// # Arguments
    ///
    /// * `date` - The date.
    ///
    /// # Returns
    ///
    /// The date picker, for chaining.
    #[must_use]
    pub fn max(mut self, date: Date) -> Self {
        self.set_limits(self.min, Some(date));
        self
    }

    /// Uses this day as today, for an application that keeps another time zone or a fixed date:
    /// the calendar outlines it, and an empty field starts from it.
    ///
    /// # Arguments
    ///
    /// * `date` - The day.
    ///
    /// # Returns
    ///
    /// The date picker, for chaining.
    #[must_use]
    pub fn today(mut self, date: Date) -> Self {
        self.today = Some(date);
        self
    }

    /// Returns the date.
    ///
    /// # Returns
    ///
    /// The date, or `None` while none was set, typed, or chosen.
    pub fn get_value(&self) -> Option<Date> {
        self.value
    }

    /// Sets the date, moved within the limits, and writes it in the field.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `date` - The date, or `None` to empty the field.
    pub fn set_value(&mut self, date: Option<Date>) {
        self.value = date.map(|date| self.limited(date));
        // What was typed or stepped before this no longer counts.
        self.requests.clear();
        self.changed();
    }

    /// Returns the first and last date allowed.
    ///
    /// # Returns
    ///
    /// Each limit, or `None` where there is none.
    pub fn limits(&self) -> (Option<Date>, Option<Date>) {
        (self.min, self.max)
    }

    /// Sets the first and last date allowed, and moves the date within them.  Reversed limits
    /// are swapped.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The first date, or `None` for no limit.
    /// * `max` - The last date, or `None` for no limit.
    pub fn set_limits(&mut self, min: Option<Date>, max: Option<Date>) {
        (self.min, self.max) = match (min, max) {
            (Some(min), Some(max)) => (Some(min.min(max)), Some(min.max(max))),
            limits => limits,
        };
        self.value = self.value.map(|date| self.limited(date));
        self.changed();
    }

    /// Returns the calendar in the popover, to set its marks or first weekday.
    ///
    /// # Returns
    ///
    /// The [`Calendar`]'s ID, or `None` before the picker is added to a window.
    pub fn calendar(&self) -> Option<WidgetId> {
        self.calendar
    }

    /// Returns the nearest date within the limits.
    fn limited(&self, date: Date) -> Date {
        let date = self.min.map_or(date, |min| date.max(min));

        self.max.map_or(date, |max| date.min(max))
    }

    /// Returns the format to write dates in now.
    fn current_format(&self) -> DateFormat {
        self.format.unwrap_or_else(DateFormat::of_locale)
    }

    /// Asks for the field to be written again.
    fn changed(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Records a request and asks for a sync.
    fn push(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
    }

    /// Takes a date the user typed, stepped, or chose, and announces it if it is another one.
    fn user_value(&mut self, date: Date, ctx: &mut EventCtx) {
        let date = self.limited(date);

        if self.value == Some(date) {
            return;
        }

        self.value = Some(date);

        let id = self.get_id();

        ctx.emit(Event::ValueChanged { id });
        ctx.post(EventTarget::ApplicationOnly, DateChanged { id, date });
    }

    /// Writes the value in the field, in the current format.
    fn write_field(&mut self, cache: &mut WidgetCache, field: WidgetId) {
        let format = self.current_format();
        let Some(widget) = cache.get_as_mut::<TextField>(field) else {
            return;
        };

        // A field takes its mask when built, so a new format rebuilds it in place.
        if self.shown != Some(format) {
            self.shown = Some(format);
            *widget = std::mem::take(widget).with_mask(&format.mask());
        }

        widget.set_text(&self.value.map_or_else(String::new, |d| format.write(d)));
        widget.set_invalidated(true);
        self.stale = false;
    }

    /// Returns the date the field holds, when it holds a complete one.
    fn typed(&self, cache: &WidgetCache, field: WidgetId) -> Option<Date> {
        let text = cache.get_as::<TextField>(field)?.text();

        self.shown?.read(&text)
    }

    /// Does one request.
    fn apply(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, request: Request) {
        let (Some(field), Some(popover)) =
            (self.parts.get(FIELD_PART), self.parts.get(POPOVER_PART))
        else {
            return;
        };
        let open = cache.is_popup_open(popover);

        match request {
            Request::Toggle if open => {
                Popover::close(cache, popover);
            }
            Request::Open | Request::Toggle if !open => self.open_calendar(cache, popover),
            Request::Choose(date) if open => self.choose(cache, ctx, date),
            Request::ChooseSelected if open => {
                // The day the calendar outlines, as Space chooses, even with nothing selected.
                let focused = self
                    .calendar
                    .and_then(|id| cache.get_as::<Calendar>(id))
                    .map(Calendar::focused_day);

                if let Some(date) = focused {
                    self.choose(cache, ctx, date);
                }
            }
            Request::Typed => {
                if let Some(date) = self.typed(cache, field)
                    && self.limited(date) == date
                {
                    self.user_value(date, ctx);
                }
            }
            Request::Commit => {
                if let Some(date) = self.typed(cache, field) {
                    self.user_value(date, ctx);
                }

                // Either way the field shows the value: clamped, or put back.
                self.write_field(cache, field);
            }
            Request::Step(by) => self.step_field(cache, ctx, field, by),
            _ => {}
        }
    }

    /// Steps the part of the date under the caret, and selects it.  An empty or unfinished
    /// field takes the value, or today.
    fn step_field(
        &mut self,
        cache: &mut WidgetCache,
        ctx: &mut EventCtx,
        field: WidgetId,
        by: i32,
    ) {
        let (Some(format), Some(caret)) = (
            self.shown,
            cache.get_as::<TextField>(field).map(TextField::caret),
        ) else {
            return;
        };
        let (part, range) = format.part_at(caret);
        let date = match self.typed(cache, field) {
            Some(date) => step(date, part, by),
            None => self
                .value
                .unwrap_or_else(|| self.today.unwrap_or_else(Date::today)),
        };

        self.user_value(date, ctx);
        self.write_field(cache, field);

        if let Some(widget) = cache.get_as_mut::<TextField>(field) {
            widget.select(range);
        }
    }

    /// Fills the field with a day chosen in the calendar, closes it, and goes back to the field.
    fn choose(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx, date: Date) {
        let (Some(field), Some(popover)) =
            (self.parts.get(FIELD_PART), self.parts.get(POPOVER_PART))
        else {
            return;
        };

        self.user_value(date, ctx);
        self.write_field(cache, field);
        Popover::close(cache, popover);
        cache.set_focus(field);
    }

    /// Shows the value in the calendar and opens the popover, lined up with the picker as in the
    /// mockup, with the notch at the button.
    fn open_calendar(&mut self, cache: &mut WidgetCache, popover: WidgetId) {
        if let Some(calendar) = self
            .calendar
            .and_then(|id| cache.get_as_mut::<Calendar>(id))
        {
            let today = self.today.unwrap_or_else(Date::today);

            calendar.set_limits(self.min, self.max);
            calendar.set_selection(self.value.map(|date| (date, date)));
            calendar.set_month(self.value.unwrap_or(today));
        }

        if !self.is_enabled() || Popover::open(cache, popover).is_err() {
            return;
        }

        // The picker is out of the cache while it syncs, so its place is worked out from itself.
        let parent = self.get_parent();
        let around = cache.absolute_origin(parent);
        let (scrolled, backdrop) = cache.get(parent).map_or((point(0, 0), Color::WHITE), |p| {
            (p.child_offset(), p.get_color())
        });
        let origin = point(
            around.x + self.get_origin().x - scrolled.x,
            around.y + self.get_origin().y - scrolled.y,
        );
        let width = self.get_size().w as i32;
        let Some(button) = self
            .parts
            .get(BUTTON_PART)
            .and_then(|id| cache.get(id))
            .map(|b| {
                Rect::new(
                    origin.x + b.get_origin().x,
                    origin.y + b.get_origin().y,
                    b.get_size().w,
                    b.get_size().h,
                )
            })
        else {
            return;
        };
        let window = cache
            .get(ROOT_WIDGET_ID)
            .map_or(POPOVER_SIZE, |root| root.get_size());
        let mut placement = popover::place(button, POPOVER_SIZE, window);

        if matches!(placement.side, Side::Below | Side::Above) {
            let own = POPOVER_SIZE.w as i32;
            let center = button.x + button.w as i32 / 2;
            let margin = NOTCH as i32 + 2;
            let lined_up = if self.is_rtl() {
                origin.x + width + POPOVER_OUTSET - own
            } else {
                origin.x - POPOVER_OUTSET
            };
            // The notch must reach the button, and the popover stays in the window.
            let x = lined_up
                .clamp(center + margin - own, center - margin)
                .min(window.w as i32 - own)
                .max(0);

            placement.bounds.x = x;
            placement.notch = (center - x).clamp(margin, own - margin);
        }

        // The popover's parent is the picker.
        Popover::move_to(cache, popover, placement, origin, backdrop);
    }

    /// Passes the enabled state on to the parts, and closes the calendar of a disabled picker.
    fn sync_enabled(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();

        for name in [FIELD_PART, BUTTON_PART] {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id))
                && part.is_enabled() != enabled
            {
                part.set_enabled(enabled);
                part.set_invalidated(true);
            }
        }

        if !enabled && let Some(popover) = self.parts.get(POPOVER_PART) {
            Popover::close(cache, popover);
        }
    }

    /// Adds the calendar to the popover's content and anchors the popover to the button, the
    /// first time the parts are synced.
    fn finish_parts(&mut self, cache: &mut WidgetCache) {
        if self.calendar.is_some() {
            return;
        }

        let (Some(button), Some(popover)) =
            (self.parts.get(BUTTON_PART), self.parts.get(POPOVER_PART))
        else {
            return;
        };
        let Some(content) = cache.get_as_mut::<Popover>(popover).and_then(|p| {
            p.set_anchor(button);
            p.content()
        }) else {
            return;
        };
        let Rect { x, y, w, h } = CALENDAR_BOUNDS;
        let mut calendar = Calendar::new().at(x, y).size(w, h);

        if let Some(today) = self.today {
            calendar = calendar.today(today);
        }

        calendar.picker = Some(self.get_id());
        self.calendar = Some(cache.add_child(content, Box::new(calendar)));
    }
}

impl Widget for DatePicker {
    /// Returns the picker's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the picker's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the picker and, before the next frame, its parts.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
        self.request_arrange_parts();
    }

    /// Writes the date again in the new locale's format.
    ///
    /// # Arguments
    ///
    /// * `_old` - Unused: the value does not depend on the locale.
    fn locale_changed(&mut self, _old: &locale::Locale) {
        self.changed();
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let written = |date: Option<Date>| date.map(|d| d.to_string()).unwrap_or_default();

        for name in PROPERTY_NAMES {
            let text = match name {
                "format" => self.format.map(DateFormat::name).unwrap_or_default(),
                "min" => written(self.min),
                "max" => written(self.max),
                _ => written(self.value),
            };

            list.push(Property::text(name, text));
        }

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  Dates are text such
    /// as `2026-11-24`, and empty text means none.  `format` is text such as `dd.mm.yyyy`, or
    /// empty for the locale's.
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
    /// is the wrong kind, not a date, or not a format.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        if !PROPERTY_NAMES.contains(&name) {
            return set_core_property(self, name, value);
        }

        let text = expect_text(name, value)?.trim();

        if name == "format" {
            let format = if text.is_empty() {
                None
            } else {
                Some(DateFormat::from_name(text).ok_or_else(|| {
                    Error::property(name, "must be empty or a format such as mm/dd/yyyy")
                })?)
            };

            return track(self, |w| {
                w.format = format;
                w.changed();
            });
        }

        let date =
            if text.is_empty() {
                None
            } else {
                Some(text.parse::<Date>().map_err(|_| {
                    Error::property(name, "must be empty or a day such as 2026-11-24")
                })?)
            };

        track(self, |w| match name {
            "min" => w.set_limits(date, w.max),
            "max" => w.set_limits(w.min, date),
            _ => w.set_value(date),
        })
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the date as the locale writes it; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        let value = self.value.map_or_else(String::new, |d| {
            locale::current().format_date(d.year(), d.month(), d.day())
        });

        AccessInfo::of(self, Role::Group).with_value(value)
    }

    /// Fills the background, which shows only around the parts.  It is transparent until set
    /// with `set_color`.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the picker.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }
    }

    /// Asks for keys before the field gets them.
    ///
    /// # Returns
    ///
    /// `true`.
    fn handles_capture(&self) -> bool {
        true
    }

    /// Takes Up, Down, and Alt+Down on their way to the field, Return from the open calendar,
    /// and the day clicked in it.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `_ctx` - Unused: the work is done when the parts are synced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys the picker uses; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        let field = self.parts.get(FIELD_PART);

        match event {
            Event::Custom(custom) => {
                if let Some(&DayClicked(date)) = custom.payload::<DayClicked>() {
                    self.push(Request::Choose(date));
                    return Propagation::Stop;
                }
            }
            // The field's own `EditingFinished` for a lost focus does not reach its composite.
            Event::Engine(EngineEvent::FocusChanged { old: Some(old), .. })
                if Some(*old) == field =>
            {
                self.push(Request::Commit);
            }
            Event::Engine(EngineEvent::MenuClosed { id })
                if Some(*id) == self.parts.get(POPOVER_PART) =>
            {
                self.request_arrange_parts();
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if self.is_enabled() && !modifiers.intersects(Modifiers::CTRL | Modifiers::GUI) => {
                let alt = modifiers.intersects(Modifiers::ALT);
                let plain = !alt && !modifiers.intersects(Modifiers::SHIFT);
                let request = match key {
                    Key::Down if alt && Some(*id) == field => Request::Open,
                    Key::Up if plain && Some(*id) == field => Request::Step(1),
                    Key::Down if plain && Some(*id) == field => Request::Step(-1),
                    // Only the calendar's keys bubble this far from the popover.
                    Key::Return | Key::KpEnter if plain && Some(*id) == self.calendar => {
                        Request::ChooseSelected
                    }
                    _ => return Propagation::Continue,
                };

                self.push(request);
                return Propagation::Stop;
            }
            _ => {}
        }

        Propagation::Continue
    }

    /// Returns the picker as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the picker as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for DatePicker {
    /// Creates the field, the button, and the closed popover.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut content = Panel::new();

        content.set_color(Color::WHITE);
        parts.add(FIELD_PART, TextField::new());
        parts.add(BUTTON_PART, GlyphButton::new('▼'));
        parts.add(
            POPOVER_PART,
            Popover::new(Box::new(content)).size(POPOVER_SIZE.w, POPOVER_SIZE.h),
        );
    }

    /// Returns the picker's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the picker's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the field at the left and the button against the right edge of its edit area.
    /// The popover is placed when it opens.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let field_width = bounds.w.saturating_sub(BUTTON_WIDTH);
        let placements = [
            (FIELD_PART, Rect::new(0, 0, field_width, bounds.h)),
            (
                BUTTON_PART,
                Rect::new(
                    field_width.saturating_sub(RING) as i32,
                    RING as i32,
                    BUTTON_WIDTH,
                    bounds.h.saturating_sub(2 * RING),
                ),
            ),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the button is at the left.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Notes that the user typed in the field, pressed Return there, or clicked the button.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the value is announced when the parts are synced.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !self.is_enabled() {
            return;
        }

        let request = match (self.parts.name_of(part), event) {
            (Some(FIELD_PART), Event::TextChanged { .. }) => Request::Typed,
            (Some(FIELD_PART), Event::EditingFinished { .. }) => Request::Commit,
            (
                Some(BUTTON_PART),
                Event::Clicked {
                    button: MouseButton::Left,
                    ..
                },
            ) => Request::Toggle,
            _ => return,
        };

        self.push(request);
    }

    /// Does what was asked since the last time, writes the value into the field when it is out
    /// of date, and keeps the button inverted while the calendar is open.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged` and posts [`DateChanged`].
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.finish_parts(cache);
        self.sync_enabled(cache);

        let Some(field) = self.parts.get(FIELD_PART) else {
            return;
        };

        if self.stale || self.shown != Some(self.current_format()) {
            self.write_field(cache, field);
        }

        for request in std::mem::take(&mut self.requests) {
            self.apply(cache, ctx, request);
        }

        let open = self
            .parts
            .get(POPOVER_PART)
            .is_some_and(|popover| cache.is_popup_open(popover));

        if let Some(button) = self.parts.get(BUTTON_PART).and_then(|id| cache.get_mut(id))
            && button.state().contains(VisualState::PRESSED) != open
        {
            let mut state = button.state();

            state.set(VisualState::PRESSED, open);
            button.set_state(state);
            button.set_invalidated(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        text.parse().unwrap()
    }

    #[test]
    fn formats_write_read_and_name_dates_in_each_order() {
        for (name, written) in [
            ("mm/dd/yyyy", "11/24/2026"),
            ("dd.mm.yyyy", "24.11.2026"),
            ("yyyy-mm-dd", "2026-11-24"),
        ] {
            let format = DateFormat::from_name(name).unwrap();

            assert_eq!(format.name(), name);
            assert_eq!(format.write(date("2026-11-24")), written);
            assert_eq!(format.read(written), Some(date("2026-11-24")));
        }

        assert_eq!(DateFormat::from_name("mm/yyyy"), None);
        assert_eq!(DateFormat::from_name("mmddyyyy"), None);
        assert_eq!(DateFormat::new(DateOrder::MonthDayYear, '9').separator, '/');
    }

    #[test]
    fn only_a_complete_date_that_exists_is_read() {
        let format = DateFormat::new(DateOrder::MonthDayYear, '/');

        assert_eq!(format.read("11/24/202"), None);
        assert_eq!(format.read("02/30/2026"), None);
        assert_eq!(format.read(""), None);
    }

    #[test]
    fn the_part_is_the_one_the_caret_is_in_or_after() {
        let format = DateFormat::new(DateOrder::MonthDayYear, '/');

        for (caret, part) in [
            (0, DatePart::Month),
            (2, DatePart::Month),
            (3, DatePart::Day),
            (5, DatePart::Day),
            (6, DatePart::Year),
            (10, DatePart::Year),
        ] {
            assert_eq!(format.part_at(caret).0, part, "caret {caret}");
        }
    }

    #[test]
    fn a_step_changes_one_part_and_keeps_the_others() {
        for (from, part, by, to) in [
            ("2026-11-30", DatePart::Day, 1, "2026-11-01"),
            ("2026-11-01", DatePart::Day, -1, "2026-11-30"),
            ("2026-12-15", DatePart::Month, 1, "2026-01-15"),
            ("2026-01-31", DatePart::Month, 1, "2026-02-28"),
            ("2024-02-29", DatePart::Year, 1, "2025-02-28"),
            ("9999-06-01", DatePart::Year, 1, "9999-06-01"),
        ] {
            assert_eq!(step(date(from), part, by), date(to), "{from} {part:?} {by}");
        }
    }
}
