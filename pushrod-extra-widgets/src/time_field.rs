// Time Field and Date-Time Field Widgets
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

//! # Time field and date-time field
//!
//! A time entered part by part, and a date and a time in one row.
//!
//! ```text
//!   ┌──────────┐ ┌─┐      ┌────────────┬───┐ ┌──────────┐ ┌─┐
//!   │ 09:30 AM │ │▲│      │ 11/24/2026 │ ▼ │ │ 09:45 AM │ │▲│
//!   └──────────┘ │▼│      └────────────┴───┘ └──────────┘ │▼│
//!                └─┘                                     └─┘
//! ```
//!
//! [`TimeField`] is a [`Composite`] that draws the time and has a [`Stepper`] part (`stepper`).
//! [`DateTimeField`] is a [`Composite`] of a [`DatePicker`] (the `date` part) and a
//! [`TimeField`] (`time`) with one value.
//!
//! The time is written `hh:mm`, with `:ss` if [`TimeField::seconds`] asks for it, and `AM` or
//! `PM` in the [12-hour format](TimeFormat::Hour12).
//!
//! # Mouse and keyboard
//!
//! | Input | What happens |
//! |---|---|
//! | Click a part | selects it |
//! | Up, Down, or the stepper | changes the selected part: the minute by the [step](TimeField::step), the others by one |
//! | Digits | type the selected hour, minute, or second; the next part is selected when it is complete |
//! | `A`, `P` | set AM or PM |
//! | Tab, Shift+Tab | go to the next or previous part, then on to the next control |
//! | Right, Left, `:`, Space | go to the next part (Left: the previous one) |
//! | Home, End | go to the first or last part |
//!
//! A part goes round within itself, without carrying into the next one: a minute after 59 is
//! 00 of the same hour, and in the 12-hour format an hour after 11 AM is 12 AM.
//!
//! # Events
//!
//! When the user changes the value, either widget emits `ValueChanged`, for
//! `Engine::on_value_change`; read it with `get_value`.  Changing the value from code emits
//! nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::time_field::{Time, TimeField};
//!
//! let mut engine: Engine<Option<Time>> = Engine::new(size(320, 100), 30);
//! let nine = Time::new(9, 30, 0).unwrap();
//! let start = engine.add_widget(TimeField::new().value(nine).step(15).at(62, 12));
//!
//! engine.on_value_change(start, move |chosen, ui| {
//!     *chosen = ui.get::<TimeField>(start).map(TimeField::get_value);
//! });
//!
//! let field = engine.widgets().get_as::<TimeField>(start).unwrap();
//!
//! assert_eq!(field.get_value(), nine);
//! ```

use std::cell::RefCell;
use std::fmt;
use std::str::FromStr;

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, Size, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::locale::DateOrder;
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_int, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

use crate::calendar::Date;
use crate::date_picker::DatePicker;
use crate::stepper::Stepper;

/// The name of a time field's stepper part.
const STEPPER_PART: &str = "stepper";

/// The name of a date-time field's date picker part.
const DATE_PART: &str = "date";

/// The name of a date-time field's time field part.
const TIME_PART: &str = "time";

/// The size of a time field made by [`TimeField::new`]: the mockup's box, the room for its focus
/// outline, and the stepper.
const FIELD_SIZE: Size = Size { w: 118, h: 28 };

/// The room around the box for the focus outline.
const RING: u32 = 2;

/// The space between the box and the stepper.
const GAP: u32 = 2;

/// The size of the stepper, as in the mockup.
const STEPPER_SIZE: Size = Size { w: 14, h: 27 };

/// The space between the box's edge and the text.
const PADDING: i32 = 4;

/// How far the inverted selection stays inside the box, above and below.
const SELECTION_INSET: i32 = 3;

/// The width of a date-time field's time part: the mockup's narrower box.
const TIME_WIDTH: u32 = 98;

/// The extra width a date-time field's time part needs for seconds.
const SECONDS_WIDTH: u32 = 20;

/// The width of a date-time field's date part, as in the mockup.
const DATE_WIDTH: u32 = 126;

/// The space between a date-time field's date picker and its time field's focus outline.
const PARTS_GAP: u32 = 6;

/// The height of a date-time field's date picker.
const DATE_HEIGHT: u32 = 26;

/// A time field's own properties, in the order a form sets them: the value comes last.
pub(crate) const TIME_PROPERTY_NAMES: [&str; 4] = ["format", "seconds", "step", "value"];

/// The events a time field or a date-time field emits, for the registry.
pub(crate) const TIME_FIELD_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ValueChanged",
    "The user changed a part of the value.",
    pushrod::event::EventKind::ValueChanged,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_value_change")];

/// A time of day, to the second.  It is written `09:30`, or `09:30:15` with seconds.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::time_field::Time;
///
/// let time: Time = "21:05".parse().unwrap();
///
/// assert_eq!((time.hour(), time.minute(), time.second()), (21, 5, 0));
/// assert_eq!(time.to_string(), "21:05");
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time {
    /// From 0 to 23.
    hour: u8,
    /// From 0 to 59.
    minute: u8,
    /// From 0 to 59.
    second: u8,
}

impl Time {
    /// Creates a time on the 24-hour clock.
    ///
    /// # Arguments
    ///
    /// * `hour` - From 0 to 23.
    /// * `minute` - From 0 to 59.
    /// * `second` - From 0 to 59.
    ///
    /// # Returns
    ///
    /// The time, or `None` if a number is out of range.
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second < 60).then_some(Self {
            hour,
            minute,
            second,
        })
    }

    /// Returns the hour.
    ///
    /// # Returns
    ///
    /// From 0 to 23.
    pub fn hour(self) -> u8 {
        self.hour
    }

    /// Returns the minute.
    ///
    /// # Returns
    ///
    /// From 0 to 59.
    pub fn minute(self) -> u8 {
        self.minute
    }

    /// Returns the second.
    ///
    /// # Returns
    ///
    /// From 0 to 59.
    pub fn second(self) -> u8 {
        self.second
    }
}

impl fmt::Display for Time {
    /// Writes the time as `09:30`, adding the seconds when there are any.
    ///
    /// # Arguments
    ///
    /// * `f` - Where to write.
    ///
    /// # Returns
    ///
    /// The result of writing.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)?;

        if self.second > 0 {
            write!(f, ":{:02}", self.second)?;
        }

        Ok(())
    }
}

impl FromStr for Time {
    type Err = Error;

    /// Reads a time written as `21:05` or `21:05:30`, on the 24-hour clock.
    ///
    /// # Arguments
    ///
    /// * `text` - The text; spaces around it are ignored.
    ///
    /// # Returns
    ///
    /// The time.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if the text isn't a time in that form.
    fn from_str(text: &str) -> Result<Self> {
        let read = || {
            let mut numbers = text.trim().split(':').map(|n| n.parse::<u8>().ok());
            let hour = numbers.next()??;
            let minute = numbers.next()??;
            let second = match numbers.next() {
                Some(second) => second?,
                None => 0,
            };

            if numbers.next().is_some() {
                return None;
            }

            Self::new(hour, minute, second)
        };

        read().ok_or_else(|| Error::property("time", "must be a time such as 21:05"))
    }
}

/// Which clock a time field writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TimeFormat {
    /// Hours from 1 to 12, followed by `AM` or `PM`.
    #[default]
    Hour12,
    /// Hours from 0 to 23.
    Hour24,
}

impl TimeFormat {
    /// Returns the name a property uses: `12` or `24`.
    fn name(self) -> &'static str {
        match self {
            Self::Hour12 => "12",
            Self::Hour24 => "24",
        }
    }

    /// Reads a name written as [`TimeFormat::name`] writes it.
    fn from_name(name: &str) -> Result<Self> {
        match name.trim() {
            "12" => Ok(Self::Hour12),
            "24" => Ok(Self::Hour24),
            _ => Err(Error::property("format", "must be 12 or 24")),
        }
    }
}

/// One part of a written time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimePart {
    /// The hour.
    Hour,
    /// The minute.
    Minute,
    /// The second.
    Second,
    /// AM or PM.
    Period,
}

impl TimePart {
    /// Returns a time with this part moved, the others kept.  Each part goes round within
    /// itself; on the 12-hour clock the hour keeps AM or PM.
    fn step(self, time: Time, by: i32, format: TimeFormat) -> Time {
        let round = |value: u8, count: i32| (i32::from(value) + by).rem_euclid(count) as u8;
        let mut time = time;

        match self {
            Self::Hour if format == TimeFormat::Hour12 => {
                time.hour = time.hour / 12 * 12 + round(time.hour % 12, 12);
            }
            Self::Hour => time.hour = round(time.hour, 24),
            Self::Minute => time.minute = round(time.minute, 60),
            Self::Second => time.second = round(time.second, 60),
            Self::Period if by % 2 != 0 => time.hour = (time.hour + 12) % 24,
            Self::Period => {}
        }

        time
    }

    /// Returns the largest number that can be typed in the part.
    fn largest(self, format: TimeFormat) -> u8 {
        match (self, format) {
            (Self::Hour, TimeFormat::Hour12) => 12,
            (Self::Hour, TimeFormat::Hour24) => 23,
            _ => 59,
        }
    }

    /// Returns a time with the typed number in this part, or `None` if the number can't be it
    /// (a 12-hour clock has no hour 0).
    fn with(self, time: Time, number: u8, format: TimeFormat) -> Option<Time> {
        let mut time = time;

        match self {
            Self::Hour if format == TimeFormat::Hour12 => {
                if number == 0 {
                    return None;
                }

                time.hour = time.hour / 12 * 12 + number % 12;
            }
            Self::Hour => time.hour = number,
            Self::Minute => time.minute = number,
            Self::Second => time.second = number,
            Self::Period => return None,
        }

        Some(time)
    }

    /// Writes this part of a time.
    fn write(self, time: Time, format: TimeFormat) -> String {
        match self {
            Self::Hour if format == TimeFormat::Hour12 => {
                format!("{:02}", (time.hour + 11) % 12 + 1)
            }
            Self::Hour => format!("{:02}", time.hour),
            Self::Minute => format!("{:02}", time.minute),
            Self::Second => format!("{:02}", time.second),
            Self::Period if time.hour < 12 => "AM".to_string(),
            Self::Period => "PM".to_string(),
        }
    }
}

/// A time shown as `hh:mm[:ss] [AM/PM]` and changed part by part, with a stepper.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::time_field::{Time, TimeField, TimeFormat};
///
/// let alarm = TimeField::new()
///     .format(TimeFormat::Hour24)
///     .seconds(true)
///     .value(Time::new(18, 45, 30).unwrap());
///
/// assert_eq!(alarm.get_value().hour(), 18);
/// ```
#[derive(Debug)]
pub struct TimeField {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The stepper.
    parts: PartList,
    /// The time.
    value: Time,
    /// The clock written.
    format: TimeFormat,
    /// Whether the seconds are shown.
    seconds: bool,
    /// How many minutes one step goes.
    step: u8,
    /// The part that keys and the stepper change.
    selected: TimePart,
    /// The first digit typed in the selected part, while a second one may follow.
    typed: Option<u8>,
    /// Where each part was last drawn: its left edge and width.
    drawn: RefCell<Vec<(TimePart, i32, i32)>>,
}

impl Default for TimeField {
    /// The same as [`TimeField::new`].
    ///
    /// # Returns
    ///
    /// The new time field.
    fn default() -> Self {
        Self::new()
    }
}

impl TimeField {
    /// Creates a time field at midnight, 118 by 28 pixels at the upper left-hand corner of its
    /// parent, on the 12-hour clock without seconds, stepping one minute at a time.
    ///
    /// # Returns
    ///
    /// The new time field.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), FIELD_SIZE);

        core.set_event_mask(
            EventMask::KEYBOARD | EventMask::TEXT | EventMask::POINTER_BUTTONS | EventMask::FOCUS,
        );

        let mut field = Self {
            core,
            parts: PartList::new(),
            value: Time::default(),
            format: TimeFormat::default(),
            seconds: false,
            step: 1,
            selected: TimePart::Hour,
            typed: None,
            drawn: RefCell::new(Vec::new()),
        };

        field.set_behavior(Behavior::FOCUSABLE);
        field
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
    /// The time field, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, with the stepper and the room for the focus outline.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The time field, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets the time to start with.
    ///
    /// # Arguments
    ///
    /// * `time` - The time.
    ///
    /// # Returns
    ///
    /// The time field, for chaining.
    #[must_use]
    pub fn value(mut self, time: Time) -> Self {
        self.set_value(time);
        self
    }

    /// Sets the clock written: 12 hours with AM and PM, or 24 hours.
    ///
    /// # Arguments
    ///
    /// * `format` - The clock.
    ///
    /// # Returns
    ///
    /// The time field, for chaining.
    #[must_use]
    pub fn format(mut self, format: TimeFormat) -> Self {
        self.set_format(format);
        self
    }

    /// Sets whether the seconds are shown and can be changed.  Hidden seconds are kept in the
    /// value.
    ///
    /// # Arguments
    ///
    /// * `seconds` - `true` to show them.
    ///
    /// # Returns
    ///
    /// The time field, for chaining.
    #[must_use]
    pub fn seconds(mut self, seconds: bool) -> Self {
        self.set_seconds(seconds);
        self
    }

    /// Sets how many minutes one Up, Down, or press of the stepper moves the minute.  Hours and
    /// seconds always move by one.
    ///
    /// # Arguments
    ///
    /// * `minutes` - From 1 to 59; a number outside moves to the nearest of the two.
    ///
    /// # Returns
    ///
    /// The time field, for chaining.
    #[must_use]
    pub fn step(mut self, minutes: u8) -> Self {
        self.step = minutes.clamp(1, 59);
        self
    }

    /// Returns the time.
    ///
    /// # Returns
    ///
    /// The time.
    pub fn get_value(&self) -> Time {
        self.value
    }

    /// Sets the time.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `time` - The time.
    pub fn set_value(&mut self, time: Time) {
        self.value = time;
        // A digit typed before this no longer counts.
        self.typed = None;
        self.set_invalidated(true);
    }

    /// Changes the clock written.
    fn set_format(&mut self, format: TimeFormat) {
        self.format = format;
        self.parts_changed();
    }

    /// Shows or hides the seconds.
    fn set_seconds(&mut self, seconds: bool) {
        self.seconds = seconds;
        self.parts_changed();
    }

    /// Keeps the selection on a part that is still shown, and repaints.
    fn parts_changed(&mut self) {
        if !self.shown().contains(&self.selected) {
            self.selected = TimePart::Hour;
        }

        self.typed = None;
        self.set_invalidated(true);
    }

    /// Returns the parts shown, in order.
    fn shown(&self) -> Vec<TimePart> {
        let mut parts = vec![TimePart::Hour, TimePart::Minute];

        if self.seconds {
            parts.push(TimePart::Second);
        }

        if self.format == TimeFormat::Hour12 {
            parts.push(TimePart::Period);
        }

        parts
    }

    /// Returns the time as written in the field.
    fn text(&self) -> String {
        let mut text = String::new();

        for part in self.shown() {
            text.push_str(match part {
                TimePart::Hour => "",
                TimePart::Period => " ",
                _ => ":",
            });
            text.push_str(&part.write(self.value, self.format));
        }

        text
    }

    /// Selects a part.
    fn select(&mut self, part: TimePart) {
        self.selected = part;
        self.typed = None;
        self.set_invalidated(true);
    }

    /// Selects the part `by` places from the selected one.  Returns `false`, and keeps the
    /// selection, when there is none.
    fn move_selection(&mut self, by: isize) -> bool {
        let shown = self.shown();
        let current = shown.iter().position(|&p| p == self.selected).unwrap_or(0);

        match current.checked_add_signed(by).and_then(|at| shown.get(at)) {
            Some(&part) => {
                self.select(part);
                true
            }
            None => false,
        }
    }

    /// Takes a time the user made, and announces it if it is another one.
    fn user_value(&mut self, time: Time, ctx: &mut EventCtx) {
        if time != self.value {
            self.value = time;
            self.set_invalidated(true);
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }
    }

    /// Steps the selected part `times` times, up if positive.
    fn user_step(&mut self, times: i32, ctx: &mut EventCtx) {
        let size = match self.selected {
            TimePart::Minute => i32::from(self.step),
            _ => 1,
        };

        self.typed = None;
        self.user_value(
            self.selected.step(self.value, times * size, self.format),
            ctx,
        );
    }

    /// Takes one typed character: a digit of the selected number, `A` or `P`, or a separator.
    fn type_char(&mut self, c: char, ctx: &mut EventCtx) {
        match c {
            ':' | ' ' => {
                self.move_selection(1);
            }
            'a' | 'A' | 'p' | 'P' if self.format == TimeFormat::Hour12 => {
                let mut time = self.value;

                time.hour = time.hour % 12 + if matches!(c, 'p' | 'P') { 12 } else { 0 };
                self.typed = None;
                self.user_value(time, ctx);
            }
            '0'..='9' if self.selected != TimePart::Period => {
                self.type_digit(c as u8 - b'0', ctx);
            }
            _ => {}
        }
    }

    /// Types a digit in the selected part, and goes to the next part once no other digit could
    /// follow.
    fn type_digit(&mut self, digit: u8, ctx: &mut EventCtx) {
        let part = self.selected;
        let largest = part.largest(self.format);
        // A second digit that would make too large a number starts again.
        let pair = self
            .typed
            .map(|first| first * 10 + digit)
            .filter(|&number| number <= largest);
        let number = pair.unwrap_or(digit);
        let complete = pair.is_some() || u16::from(digit) * 10 > u16::from(largest);

        if let Some(time) = part.with(self.value, number, self.format) {
            self.user_value(time, ctx);
        }

        self.typed = (!complete).then_some(digit);

        if complete {
            self.move_selection(1);
        }
    }

    /// Handles a key while the field has the focus.
    fn key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
            return Propagation::Continue;
        }

        let shown = self.shown();

        match key {
            Key::Up => self.user_step(1, ctx),
            Key::Down => self.user_step(-1, ctx),
            Key::Left => {
                self.move_selection(-1);
            }
            Key::Right => {
                self.move_selection(1);
            }
            Key::Home => self.select(TimePart::Hour),
            Key::End => self.select(shown[shown.len() - 1]),
            Key::Tab => {
                let back = modifiers.intersects(Modifiers::SHIFT);

                if !self.move_selection(if back { -1 } else { 1 }) {
                    // The focus leaves; coming back starts at the hour again.
                    self.select(TimePart::Hour);
                    return Propagation::Continue;
                }
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }

    /// Returns the box around the time, in the field's own coordinates.
    fn box_rect(&self) -> Rect {
        let bounds = self.get_size();
        let width = bounds.w.saturating_sub(2 * RING + GAP + STEPPER_SIZE.w);
        let x = if self.is_rtl() {
            bounds.w.saturating_sub(RING + width)
        } else {
            RING
        };

        Rect::new(
            x as i32,
            RING as i32,
            width,
            bounds.h.saturating_sub(2 * RING + GAP),
        )
    }

    /// Selects the part drawn nearest to a point of the box.
    fn press(&mut self, at: Point) {
        let distance =
            |&(_, x, width): &(TimePart, i32, i32)| (x - at.x).max(at.x - (x + width - 1)).max(0);
        let part = self
            .drawn
            .borrow()
            .iter()
            .min_by_key(|drawn| distance(drawn))
            .map(|&(part, ..)| part);

        if let Some(part) = part {
            self.select(part);
        }
    }
}

impl Widget for TimeField {
    /// Returns the field's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the field's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the field and, before the next frame, its stepper.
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

    /// Returns whether the field wants typed characters: always, for digits and `A` and `P`.
    ///
    /// # Returns
    ///
    /// `true`.
    fn accepts_text_input(&self) -> bool {
        true
    }

    /// Returns no dotted outline: the focused field has a second border.
    ///
    /// # Returns
    ///
    /// `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("format", self.format.name().to_string()));
        list.push(Property::bool("seconds", self.seconds));
        list.push(Property::int("step", i64::from(self.step)));
        list.push(Property::text("value", self.value.to_string()));

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `format` is `12` or
    /// `24`, `step` is in minutes, and `value` is text such as `21:05`.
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
    /// is the wrong kind, not a clock, not a step from 1 to 59, or not a time.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "format" => {
                let format = TimeFormat::from_name(expect_text(name, value)?)?;

                track(self, |w| w.set_format(format))
            }
            "seconds" => {
                let seconds = expect_bool(name, value)?;

                track(self, |w| w.set_seconds(seconds))
            }
            "step" => {
                let step = u8::try_from(expect_int(name, value)?)
                    .ok()
                    .filter(|step| (1..=59).contains(step))
                    .ok_or_else(|| Error::property(name, "must be from 1 to 59"))?;

                track(self, |w| w.step = step)
            }
            "value" => {
                let time: Time = expect_text(name, value)?.parse()?;

                track(self, |w| w.set_value(time))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A text entry whose value is the time as written.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::TextInput)
            .with_value(self.text())
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the box and the time, with the selected part inverted and a second border while
    /// the field has the focus.  Colors and a font set with [`Widget::set_style`] override the
    /// defaults.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the field.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();
        let appearance = self.style();
        let ink = appearance.border_color.unwrap_or(Color::BLACK);
        let fill = appearance.background.unwrap_or(Color::WHITE);
        let text_color = appearance.foreground.unwrap_or(Color::BLACK);
        let font = appearance
            .font
            .as_ref()
            .map_or_else(Font::default, |style| style.font.clone());
        let focused = self.state().contains(VisualState::FOCUSED);
        let area = self.box_rect();

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }

        p.fill_rect(area, fill);
        p.rect(area, ink);

        if focused {
            let ring = Rect::new(
                area.x - RING as i32,
                area.y - RING as i32,
                area.w + 2 * RING,
                area.h + 2 * RING,
            );

            p.rect(ring, ink);
        }

        let mut drawn = Vec::new();
        let mut x = area.x + PADDING;
        let right = area.x + area.w as i32 - 1;
        let style = TextStyle::new(font.clone(), text_color, TextJustify::Left);
        let inverted = TextStyle::new(font, fill, TextJustify::Left);
        let write = |p: &mut dyn Painter, x: i32, style: &TextStyle, text: &str| {
            let width = p.text_width(style, text) as i32;
            let room = Rect::new(x, area.y, (right - x).max(0) as u32, area.h);

            paint::text(p, room, style, style.font_color, text, Truncate::End);
            width
        };

        for part in self.shown() {
            let separator = match part {
                TimePart::Hour => "",
                TimePart::Period => " ",
                _ => ":",
            };

            if !separator.is_empty() {
                x += write(p, x, &style, separator);
            }

            let text = part.write(self.value, self.format);
            let width = p.text_width(&style, &text) as i32;

            if focused && part == self.selected {
                p.fill_rect(
                    Rect::new(
                        x,
                        area.y + SELECTION_INSET,
                        width as u32 + 1,
                        area.h.saturating_sub(2 * SELECTION_INSET as u32),
                    ),
                    text_color,
                );
                write(p, x, &inverted, &text);
            } else {
                write(p, x, &style, &text);
            }

            drawn.push((part, x, width));
            x += width;
        }

        *self.drawn.borrow_mut() = drawn;
    }

    /// Selects a part on a press, and takes typed characters and keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Emits `ValueChanged`, and gives the field's position and the modifiers held.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for what the field used.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let me = self.get_id();

        if !self.is_enabled() {
            return Propagation::Continue;
        }

        match event {
            Event::PointerPressed {
                id,
                button: MouseButton::Left,
                position,
                ..
            } if *id == me => {
                let origin = ctx.origin();

                self.press(point(position.x - origin.x, position.y - origin.y));
                Propagation::Stop
            }
            Event::TextEntered { id, text } if *id == me => {
                for c in text.chars() {
                    self.type_char(c, ctx);
                }

                Propagation::Stop
            }
            Event::FocusGained { id } if *id == me => {
                self.set_invalidated(true);
                Propagation::Continue
            }
            Event::FocusLost { id } if *id == me => {
                self.typed = None;
                self.set_invalidated(true);
                Propagation::Continue
            }
            Event::KeyPressed {
                id, key, modifiers, ..
            } if *id == me => self.key(*key, *modifiers, ctx),
            _ => Propagation::Continue,
        }
    }

    /// Returns the field as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the field as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for TimeField {
    /// Creates the stepper.  It only counts presses, and never takes the focus from the field.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut stepper = Stepper::new(-1000.0, 1000.0).value(0.0);

        stepper.set_behavior(Behavior::empty());
        parts.add(STEPPER_PART, stepper);
    }

    /// Returns the field's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the field's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the stepper after the box.
    ///
    /// # Returns
    ///
    /// The stepper and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let x = self.get_size().w.saturating_sub(STEPPER_SIZE.w) as i32;

        self.parts
            .get(STEPPER_PART)
            .map(|id| (id, Rect::new(x, 1, STEPPER_SIZE.w, STEPPER_SIZE.h)))
            .into_iter()
            .collect()
    }

    /// Right to left, the stepper is at the left.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Asks to take the stepper's presses when the parts are next synced.
    ///
    /// # Arguments
    ///
    /// * `_part` - Unused: the stepper is the only part.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, _part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) {
            self.request_arrange_parts();
            // Makes sure another frame is drawn, which is when the parts are synced.
            self.set_invalidated(true);
        }
    }

    /// Steps the selected part by what the stepper counted, and passes the enabled state on.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let enabled = self.is_enabled();
        let Some(stepper) = self
            .parts
            .get(STEPPER_PART)
            .and_then(|id| cache.get_as_mut::<Stepper>(id))
        else {
            return;
        };
        let steps = stepper.get_value() as i32;

        stepper.set_value(0.0);

        if stepper.is_enabled() != enabled {
            stepper.set_enabled(enabled);
        }

        if enabled && steps != 0 {
            self.user_step(steps, ctx);
        }
    }
}

/// A date picker and a time field in one row, with one value.  See the
/// [module documentation](self).
///
/// The parts are `date`, a [`DatePicker`], and `time`, a [`TimeField`].  Set the value through
/// this widget: a value set on a part is not seen until the user next changes either one.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::calendar::Date;
/// use pushrod_extra_widgets::time_field::{DateTimeField, Time};
///
/// let day = Date::new(2026, 11, 24).unwrap();
/// let when = DateTimeField::new().value(day, Time::new(9, 45, 0).unwrap());
///
/// assert_eq!(when.get_value().0, day);
/// ```
#[derive(Debug)]
pub struct DateTimeField {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The date picker and the time field.
    parts: PartList,
    /// The date.
    date: Date,
    /// The time.
    time: Time,
    /// The order and separator of the date; `None` for the locale's.
    date_format: Option<(DateOrder, char)>,
    /// The clock written.
    format: TimeFormat,
    /// Whether the seconds are shown.
    seconds: bool,
    /// How many minutes one step goes.
    step: u8,
    /// Whether the parts must be given the value and settings again.
    stale: bool,
}

impl Default for DateTimeField {
    /// The same as [`DateTimeField::new`].
    ///
    /// # Returns
    ///
    /// The new date-time field.
    fn default() -> Self {
        Self::new()
    }
}

impl DateTimeField {
    /// Creates a field holding today at midnight, 230 by 28 pixels at the upper left-hand
    /// corner of its parent, that writes the date as the locale does and the time on the
    /// 12-hour clock.
    ///
    /// # Returns
    ///
    /// The new date-time field.
    pub fn new() -> Self {
        let core = WidgetCore::new(
            point(0, 0),
            size(DATE_WIDTH + PARTS_GAP + TIME_WIDTH, FIELD_SIZE.h),
        );

        Self {
            core,
            parts: PartList::new(),
            date: Date::today(),
            time: Time::default(),
            date_format: None,
            format: TimeFormat::default(),
            seconds: false,
            step: 1,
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
    /// The date-time field, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the date and time to start with.
    ///
    /// # Arguments
    ///
    /// * `date` - The date.
    /// * `time` - The time.
    ///
    /// # Returns
    ///
    /// The date-time field, for chaining.
    #[must_use]
    pub fn value(mut self, date: Date, time: Time) -> Self {
        self.set_value(date, time);
        self
    }

    /// Writes the date in this order, whatever the locale.  Set it before the field is added to
    /// a window.
    ///
    /// # Arguments
    ///
    /// * `order` - The order of the month, day, and year.
    /// * `separator` - The character between them.
    ///
    /// # Returns
    ///
    /// The date-time field, for chaining.
    #[must_use]
    pub fn date_format(mut self, order: DateOrder, separator: char) -> Self {
        self.date_format = Some((order, separator));
        self
    }

    /// Sets the clock the time is written on.
    ///
    /// # Arguments
    ///
    /// * `format` - 12 hours with AM and PM, or 24 hours.
    ///
    /// # Returns
    ///
    /// The date-time field, for chaining.
    #[must_use]
    pub fn format(mut self, format: TimeFormat) -> Self {
        self.format = format;
        self.changed();
        self
    }

    /// Sets whether the seconds are shown, and makes room for them.
    ///
    /// # Arguments
    ///
    /// * `seconds` - `true` to show them.
    ///
    /// # Returns
    ///
    /// The date-time field, for chaining.
    #[must_use]
    pub fn seconds(mut self, seconds: bool) -> Self {
        self.set_seconds(seconds);
        self
    }

    /// Sets how many minutes one step of the time moves the minute.
    ///
    /// # Arguments
    ///
    /// * `minutes` - From 1 to 59; a number outside moves to the nearest of the two.
    ///
    /// # Returns
    ///
    /// The date-time field, for chaining.
    #[must_use]
    pub fn step(mut self, minutes: u8) -> Self {
        self.step = minutes.clamp(1, 59);
        self.changed();
        self
    }

    /// Returns the date and time.
    ///
    /// # Returns
    ///
    /// The one value of the two parts.
    pub fn get_value(&self) -> (Date, Time) {
        (self.date, self.time)
    }

    /// Sets the date and time.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `date` - The date.
    /// * `time` - The time.
    pub fn set_value(&mut self, date: Date, time: Time) {
        (self.date, self.time) = (date, time);
        self.changed();
    }

    /// Shows or hides the seconds, and widens or narrows the field for them.
    fn set_seconds(&mut self, seconds: bool) {
        if self.seconds != seconds {
            let bounds = self.get_size();
            let width = if seconds {
                bounds.w + SECONDS_WIDTH
            } else {
                bounds.w.saturating_sub(SECONDS_WIDTH)
            };

            self.seconds = seconds;
            self.set_size(size(width, bounds.h));
        }

        self.changed();
    }

    /// Asks for the parts to be given the value and settings again.
    fn changed(&mut self) {
        self.stale = true;
        self.request_arrange_parts();
    }

    /// Writes the value as the `value` property does, such as `2026-11-24 09:45`.
    fn written(&self) -> String {
        format!("{} {}", self.date, self.time)
    }

    /// Passes the enabled state on to the parts.
    fn sync_enabled(&self, cache: &mut WidgetCache) {
        let enabled = self.is_enabled();

        for name in [DATE_PART, TIME_PART] {
            if let Some(part) = self.parts.get(name).and_then(|id| cache.get_mut(id))
                && part.is_enabled() != enabled
            {
                part.set_enabled(enabled);
                part.set_invalidated(true);
            }
        }
    }
}

impl Widget for DateTimeField {
    /// Returns the field's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the field's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the field and, before the next frame, its parts.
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

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::text("format", self.format.name().to_string()));
        list.push(Property::bool("seconds", self.seconds));
        list.push(Property::int("step", i64::from(self.step)));
        list.push(Property::text("value", self.written()));

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `format` is `12` or
    /// `24`, `step` is in minutes, and `value` is text such as `2026-11-24 21:05`.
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
    /// is the wrong kind, not a clock, not a step from 1 to 59, or not a date and time.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "format" => {
                let format = TimeFormat::from_name(expect_text(name, value)?)?;

                track(self, |w| {
                    w.format = format;
                    w.changed();
                })
            }
            "seconds" => {
                let seconds = expect_bool(name, value)?;

                track(self, |w| w.set_seconds(seconds))
            }
            "step" => {
                let step = u8::try_from(expect_int(name, value)?)
                    .ok()
                    .filter(|step| (1..=59).contains(step))
                    .ok_or_else(|| Error::property(name, "must be from 1 to 59"))?;

                track(self, |w| {
                    w.step = step;
                    w.changed();
                })
            }
            "value" => {
                let (date, time) = expect_text(name, value)?
                    .trim()
                    .split_once(' ')
                    .ok_or_else(|| {
                        Error::property(name, "must be a date and time such as 2026-11-24 21:05")
                    })?;
                let (date, time) = (date.parse()?, time.parse()?);

                track(self, |w| w.set_value(date, time))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A group whose value is the date and time; the parts describe themselves.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Group).with_value(self.written())
    }

    /// Fills the background, which shows only around the parts.  It is transparent until set
    /// with `set_color`.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the field.
    fn paint(&self, p: &mut dyn Painter) {
        let bounds = self.get_size();

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            paint::fill(p, self.get_color());
        }
    }

    /// Returns the field as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the field as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for DateTimeField {
    /// Creates the date picker and the time field.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        let mut date = DatePicker::new().value(self.date);

        if let Some((order, separator)) = self.date_format {
            date = date.format(order, separator);
        }

        parts.add(DATE_PART, date);
        parts.add(TIME_PART, TimeField::new().value(self.time));
    }

    /// Returns the field's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the field's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the time field at the right and the date picker in the rest.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let time = if self.seconds {
            TIME_WIDTH + SECONDS_WIDTH
        } else {
            TIME_WIDTH
        };
        let date = bounds.w.saturating_sub(time + PARTS_GAP);
        let placements = [
            (DATE_PART, Rect::new(0, 0, date, DATE_HEIGHT)),
            (
                TIME_PART,
                Rect::new((date + PARTS_GAP) as i32, 0, time, bounds.h),
            ),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Right to left, the date is at the right.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Asks to read the parts when they are next synced, after the user changed one.
    ///
    /// # Arguments
    ///
    /// * `_part` - Unused: both parts are read.
    /// * `event` - The event.
    /// * `_ctx` - Unused.
    fn handle_part_event(&mut self, _part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if matches!(event, Event::ValueChanged { .. }) {
            self.request_arrange_parts();
            // Makes sure another frame is drawn, which is when the parts are synced.
            self.set_invalidated(true);
        }
    }

    /// Gives the parts the value and settings after the application changed them; otherwise
    /// takes the value from the parts, and emits `ValueChanged` if the user made another one.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        self.sync_enabled(cache);

        let (Some(date), Some(time)) = (self.parts.get(DATE_PART), self.parts.get(TIME_PART))
        else {
            return;
        };

        if std::mem::take(&mut self.stale) {
            if let Some(picker) = cache.get_as_mut::<DatePicker>(date) {
                picker.set_value(Some(self.date));
            }

            if let Some(field) = cache.get_as_mut::<TimeField>(time) {
                field.set_format(self.format);
                field.set_seconds(self.seconds);
                field.step = self.step;
                field.set_value(self.time);
            }

            return;
        }

        let before = (self.date, self.time);

        if let Some(value) = cache
            .get_as::<DatePicker>(date)
            .and_then(DatePicker::get_value)
        {
            self.date = value;
        }

        if let Some(value) = cache.get_as::<TimeField>(time).map(TimeField::get_value) {
            self.time = value;
        }

        if (self.date, self.time) != before {
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(text: &str) -> Time {
        text.parse().unwrap()
    }

    #[test]
    fn times_are_read_and_written() {
        for text in ["00:00", "21:05", "23:59:59"] {
            assert_eq!(time(text).to_string(), text);
        }

        for bad in ["", "9", "24:00", "09:60", "09:00:60", "1:2:3:4", "a:00"] {
            assert!(bad.parse::<Time>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_step_goes_round_within_its_part() {
        use TimeFormat::{Hour12, Hour24};
        use TimePart::{Hour, Minute, Period, Second};

        for (from, part, by, format, to) in [
            ("09:50", Minute, 15, Hour12, "09:05"),
            ("09:00", Minute, -1, Hour12, "09:59"),
            ("11:00", Hour, 1, Hour12, "00:00"),
            ("12:00", Hour, -1, Hour12, "23:00"),
            ("23:00", Hour, 1, Hour24, "00:00"),
            ("09:00:59", Second, 1, Hour24, "09:00"),
            ("09:30", Period, 1, Hour12, "21:30"),
            ("21:30", Period, -1, Hour12, "09:30"),
        ] {
            assert_eq!(
                part.step(time(from), by, format),
                time(to),
                "{from} {part:?}"
            );
        }
    }

    #[test]
    fn the_hour_is_written_on_either_clock() {
        for (from, twelve, period) in [
            ("00:00", "12", "AM"),
            ("09:00", "09", "AM"),
            ("12:00", "12", "PM"),
            ("23:00", "11", "PM"),
        ] {
            let time = time(from);

            assert_eq!(TimePart::Hour.write(time, TimeFormat::Hour12), twelve);
            assert_eq!(TimePart::Period.write(time, TimeFormat::Hour12), period);
            assert_eq!(TimePart::Hour.write(time, TimeFormat::Hour24), from[..2]);
        }
    }
}
