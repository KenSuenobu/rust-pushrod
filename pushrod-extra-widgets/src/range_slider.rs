// Range Slider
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

//! # Range slider
//!
//! A [`RangeSlider`] picks a lower and an upper value on one scale, such as a price from and to,
//! a span of years, or a trim range.  It has two thumbs on a horizontal track, and the span
//! between them is filled.
//!
//! ```text
//!   ──────[ ]████████████[ ]──────  20 to 70
//! ```
//!
//! The thumbs never cross, and [`min_gap`](RangeSlider::min_gap) keeps them at least that far
//! apart.  With a [`step`](RangeSlider::step) both values are multiples of it counted from the
//! minimum (the maximum is always reachable).  [`ticks`](RangeSlider::ticks) draws marks under
//! the track, and [`show_value`](RangeSlider::show_value) writes `20 to 70` beside it.  Right
//! to left, the minimum is at the right.
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Drag a thumb | moves it, up to the other one |
//! | Drag the filled span | moves both, keeping the distance between them |
//! | Press the track outside the span | moves the nearer thumb there, and drags it |
//! | Tab / Shift+Tab | goes from one thumb to the other, then on to the next control |
//! | Right, Up / Left, Down | steps the focused thumb up / down |
//! | Page Up / Page Down | steps it ten times up / down |
//! | Home / End | moves it as far down / up as it can go |
//!
//! # Events
//!
//! The slider posts [`RangeChanged`] each time the user changes a value (continuously while
//! dragging, and for each key press), and emits the core's `EditingFinished { id }` when a drag
//! is released.  Register for them with [`RangeSliderCallbacks::on_range_change`] and
//! `Engine::on_editing_finished`.  In the outline drawing mode the thumbs still follow the
//! pointer, but `RangeChanged` is posted once, on release.  Changing the values from code emits
//! nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::range_slider::{RangeSlider, RangeSliderCallbacks};
//!
//! let mut engine: Engine<(f64, f64)> = Engine::new(size(320, 100), 30);
//! let price = engine.add_widget(
//!     RangeSlider::new(0.0, 100.0)
//!         .step(5.0)
//!         .values(20.0, 70.0)
//!         .show_value(true)
//!         .at(10, 10),
//! );
//!
//! engine.on_range_change(price, |chosen, _ui, _id, low, high| *chosen = (low, high));
//!
//! let slider = engine.widgets().get_as::<RangeSlider>(price).unwrap();
//!
//! assert_eq!(slider.get_values(), (20.0, 70.0));
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, Role};
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore, WidgetId};

/// The width of a new range slider, the same as a slider's.
const WIDTH: u32 = 200;

/// The height of a new range slider, the same as a slider's.
const HEIGHT: u32 = 24;

/// The width of a thumb, as in the mockup.
const THUMB_WIDTH: u32 = 12;

/// The height of a thumb, as in the mockup.
const THUMB_HEIGHT: u32 = 18;

/// The height of the filled span between the thumbs.
const SPAN_HEIGHT: u32 = 9;

/// The length of a tick mark.
const TICK_LENGTH: u32 = 4;

/// The space between a thumb and its focus outline.
const FOCUS_MARGIN: i32 = 3;

/// The space between the end of the track and the value text.
const TEXT_GAP: u32 = 12;

/// The room estimated for each character of the value text.
const CHAR_WIDTH: u32 = 7;

/// The color of a thumb while it is dragged, as in the mockup.
const DRAGGED: Color = Color::RGBA(90, 90, 90, 255);

/// How many steps Page Up and Page Down move.
const PAGE_STEPS: f64 = 10.0;

/// What a value is rounded to, so that steps such as 0.1 don't drift.
const PRECISION: f64 = 1e9;

/// How far apart two numbers may be and still count as the same.
const TOLERANCE: f64 = 1e-9;

/// The events a range slider emits, for the registry.
pub(crate) const RANGE_SLIDER_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "RangeChanged",
        "The user moved a thumb or the span.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("low", "f64"),
            PayloadField::new("high", "f64"),
        ],
    )
    .default_event()
    .with_callback("on_range_change"),
    EventInfo::new(
        "EditingFinished",
        "A drag was released.",
        EventKind::EditingFinished,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_editing_finished"),
];

/// Payload of the custom event posted when the user changes a range slider's values.  Receive it
/// with [`RangeSliderCallbacks::on_range_change`], or with `Engine::on_custom::<RangeChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeChanged {
    /// The range slider.
    pub id: WidgetId,
    /// The lower value.
    pub low: f64,
    /// The upper value.
    pub high: f64,
}

/// Registers range slider callbacks, which get both values, on an [`Engine`].
pub trait RangeSliderCallbacks<S> {
    /// Registers a callback that runs each time the user changes a range slider's values.
    ///
    /// # Arguments
    ///
    /// * `id` - The range slider.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the slider's ID, the
    ///   lower value, and the upper value.
    fn on_range_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f64, f64) + 'static;
}

impl<S: 'static> RangeSliderCallbacks<S> for Engine<S> {
    /// See [`RangeSliderCallbacks::on_range_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The range slider.
    /// * `callback` - The callback.
    fn on_range_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f64, f64) + 'static,
    {
        self.on_custom::<RangeChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.low, changed.high);
            }
        });
    }
}

/// One of the two thumbs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thumb {
    /// The thumb of the lower value.
    Low,
    /// The thumb of the upper value.
    High,
}

/// What a drag in progress moves.
#[derive(Debug, Clone, Copy)]
enum Grip {
    /// One thumb, whose center is this many pixels from the pointer.
    Thumb(Thumb, i32),
    /// Two thumbs at one value: the first movement, away from this coordinate, picks one.
    Either(i32),
    /// The span, with the pointer this far in value units above the lower value.
    Span(f64),
}

/// A drag in progress.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// What it moves.
    grip: Grip,
    /// Whether it is in outline mode, so `RangeChanged` waits for the release.
    outline: bool,
    /// Whether a change is waiting to be announced.
    unannounced: bool,
}

/// A slider with two thumbs that pick a lower and an upper value.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::range_slider::RangeSlider;
///
/// let years = RangeSlider::new(1990.0, 2030.0).step(1.0).min_gap(5.0).values(2000.0, 2001.0);
///
/// assert_eq!(years.get_values(), (2000.0, 2005.0));
/// ```
#[derive(Debug)]
pub struct RangeSlider {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The smallest value.
    min: f64,
    /// The largest value.
    max: f64,
    /// The lower value.
    low: f64,
    /// The upper value.
    high: f64,
    /// What values are multiples of, counted from `min`; 0 for no snapping.
    step: f64,
    /// The least distance between the values.
    min_gap: f64,
    /// The distance between tick marks, in value units; 0 for none.
    ticks: f64,
    /// Whether the values are written beside the track.
    show_value: bool,
    /// The thumb the keyboard moves.
    active: Thumb,
    /// The drag in progress.
    drag: Option<Drag>,
}

impl RangeSlider {
    /// Creates a range slider from `min` to `max` with the thumbs at the two ends, 200 by 24
    /// pixels at the upper left-hand corner of its parent.  It takes keyboard focus and has no
    /// step, gap, ticks, or value text.  Reversed bounds are swapped, and a bound that is not a
    /// finite number becomes `0` (`min`) or `100` (`max`).
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    ///
    /// # Returns
    ///
    /// The new `RangeSlider`.
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = Self::sanitize(min, max);
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::KEYBOARD,
        );

        let mut slider = Self {
            core,
            min,
            max,
            low: min,
            high: max,
            step: 0.0,
            min_gap: 0.0,
            ticks: 0.0,
            show_value: false,
            active: Thumb::Low,
            drag: None,
        };

        slider.set_behavior(Behavior::FOCUSABLE);
        slider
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
    /// The range slider, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  Ticks need a height of about 32 pixels.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The range slider, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Starts the thumbs at two values; see [`set_values`](RangeSlider::set_values).
    ///
    /// # Arguments
    ///
    /// * `low` - The lower value.
    /// * `high` - The upper value.
    ///
    /// # Returns
    ///
    /// The range slider, for chaining.
    #[must_use]
    pub fn values(mut self, low: f64, high: f64) -> Self {
        self.set_values(low, high);
        self
    }

    /// Snaps the values to multiples of `step`, counted from the minimum.
    ///
    /// # Arguments
    ///
    /// * `step` - The step; `0`, a negative, or a non-finite number means no snapping.
    ///
    /// # Returns
    ///
    /// The range slider, for chaining.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.set_step(step);
        self
    }

    /// Keeps the two values at least this far apart.
    ///
    /// # Arguments
    ///
    /// * `gap` - The least distance, in value units; a negative or non-finite number means `0`.
    ///   A gap wider than the range counts as the whole range.
    ///
    /// # Returns
    ///
    /// The range slider, for chaining.
    #[must_use]
    pub fn min_gap(mut self, gap: f64) -> Self {
        self.set_min_gap(gap);
        self
    }

    /// Draws a tick mark every `spacing` value units, starting at the minimum.
    ///
    /// # Arguments
    ///
    /// * `spacing` - The distance between marks; `0`, a negative, or a non-finite number draws
    ///   none.
    ///
    /// # Returns
    ///
    /// The range slider, for chaining.
    #[must_use]
    pub fn ticks(mut self, spacing: f64) -> Self {
        self.set_ticks(spacing);
        self
    }

    /// Writes the values beside the track, as `20 to 70`.
    ///
    /// # Arguments
    ///
    /// * `show` - `true` to show them.
    ///
    /// # Returns
    ///
    /// The range slider, for chaining.
    #[must_use]
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// Returns the two values.
    ///
    /// # Returns
    ///
    /// `(low, high)`.
    pub fn get_values(&self) -> (f64, f64) {
        (self.low, self.high)
    }

    /// Sets both values and invalidates the slider.  Emits no event.  Each is limited to the
    /// range and snapped to the step; reversed values are swapped, and values closer than the
    /// gap are moved apart, the upper one first.
    ///
    /// # Arguments
    ///
    /// * `low` - The lower value; not a number counts as the minimum.
    /// * `high` - The upper value; not a number counts as the maximum.
    pub fn set_values(&mut self, low: f64, high: f64) {
        self.low = self.snap(if low.is_nan() { self.min } else { low });
        self.high = self.snap(if high.is_nan() { self.max } else { high });
        self.repair();
    }

    /// Returns the range.
    ///
    /// # Returns
    ///
    /// `(min, max)`.
    pub fn range(&self) -> (f64, f64) {
        (self.min, self.max)
    }

    /// Sets the range (see [`RangeSlider::new`] for how bad bounds are repaired), keeps the
    /// values inside it, and invalidates the slider.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The new minimum.
    /// * `max` - The new maximum.
    pub fn set_range(&mut self, min: f64, max: f64) {
        (self.min, self.max) = Self::sanitize(min, max);
        self.set_values(self.low, self.high);
    }

    /// Returns the step.
    ///
    /// # Returns
    ///
    /// The step, or `0` when values are not snapped.
    pub fn get_step(&self) -> f64 {
        self.step
    }

    /// Sets the step (see [`RangeSlider::step`]), snaps the values to it, and invalidates the
    /// slider.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `step` - The step, in value units.
    pub fn set_step(&mut self, step: f64) {
        self.step = Self::positive(step);
        self.set_values(self.low, self.high);
    }

    /// Returns the least distance between the values.
    ///
    /// # Returns
    ///
    /// The gap, as it was set.
    pub fn get_min_gap(&self) -> f64 {
        self.min_gap
    }

    /// Sets the least distance between the values (see [`RangeSlider::min_gap`]), moves them
    /// apart if needed, and invalidates the slider.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `gap` - The distance, in value units.
    pub fn set_min_gap(&mut self, gap: f64) {
        self.min_gap = Self::positive(gap);
        self.set_values(self.low, self.high);
    }

    /// Sets the tick spacing (see [`RangeSlider::ticks`]) and invalidates the slider.
    fn set_ticks(&mut self, spacing: f64) {
        self.ticks = Self::positive(spacing);
        self.set_invalidated(true);
    }

    /// Returns a finite number above zero as it is, and anything else as zero.
    fn positive(number: f64) -> f64 {
        if number.is_finite() && number > 0.0 {
            number
        } else {
            0.0
        }
    }

    /// Orders and repairs a pair of bounds.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    ///
    /// # Returns
    ///
    /// The bounds, both finite and in order.
    fn sanitize(min: f64, max: f64) -> (f64, f64) {
        let min = if min.is_finite() { min } else { 0.0 };
        let max = if max.is_finite() { max } else { 100.0 };

        (min.min(max), min.max(max))
    }

    /// Drops the floating-point noise of the arithmetic, and keeps a value in the range.
    fn clean(&self, value: f64) -> f64 {
        let rounded = (value * PRECISION).round() / PRECISION;
        // A value too large to scale is left as it is.
        let value = if rounded.is_finite() { rounded } else { value };

        value.clamp(self.min, self.max)
    }

    /// Returns the nearest value on the step; the maximum is always one of them.
    fn snap(&self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);

        if self.step <= 0.0 {
            return self.clean(value);
        }

        let grid = self.min + ((value - self.min) / self.step).round() * self.step;
        let grid = grid.min(self.max);

        self.clean(if self.max - value < (grid - value).abs() {
            self.max
        } else {
            grid
        })
    }

    /// Returns the largest value on the step that is not above `limit`.
    fn snap_down(&self, limit: f64) -> f64 {
        if self.step <= 0.0 || limit >= self.max {
            return self.clean(limit);
        }

        let steps = ((limit - self.min) / self.step + TOLERANCE).floor();

        self.clean(self.min + steps * self.step)
    }

    /// Returns the smallest value on the step, or the maximum, that is not below `limit`.
    fn snap_up(&self, limit: f64) -> f64 {
        if self.step <= 0.0 {
            return self.clean(limit);
        }

        let steps = ((limit - self.min) / self.step - TOLERANCE).ceil();

        self.clean(self.min + steps * self.step)
    }

    /// Returns the gap the values keep: `min_gap`, or the whole range if that is narrower.
    fn gap(&self) -> f64 {
        self.min_gap.min(self.max - self.min)
    }

    /// Orders the values, moves them apart to the gap, and invalidates the slider.
    fn repair(&mut self) {
        if self.low > self.high {
            std::mem::swap(&mut self.low, &mut self.high);
        }

        let gap = self.gap();

        if self.high - self.low < gap - TOLERANCE {
            self.high = self.snap_up(self.low + gap);

            if self.high - self.low < gap - TOLERANCE {
                self.low = self.snap_down(self.high - gap);
            }
        }

        self.set_invalidated(true);
    }

    /// Returns where one thumb may go when asked for a value: on the step, and no closer to the
    /// other thumb than the gap.
    fn limited(&self, thumb: Thumb, value: f64) -> f64 {
        let value = self.snap(value);

        match thumb {
            Thumb::Low if value > self.high - self.gap() => self.snap_down(self.high - self.gap()),
            Thumb::High if value < self.low + self.gap() => self.snap_up(self.low + self.gap()),
            _ => value,
        }
    }

    /// Returns the value of one thumb.
    fn value_of(&self, thumb: Thumb) -> f64 {
        match thumb {
            Thumb::Low => self.low,
            Thumb::High => self.high,
        }
    }

    /// Returns how far one arrow key moves: the step, or a hundredth of the range.
    fn key_step(&self) -> f64 {
        if self.step > 0.0 {
            self.step
        } else {
            (self.max - self.min) / 100.0
        }
    }

    /// Returns a value as written: a whole number without decimals, or else at most two
    /// decimals with trailing zeros removed.
    fn number(value: f64) -> String {
        // Adding zero turns -0 into 0.
        let text = format!("{:.2}", value + 0.0);

        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }

    /// Returns the values as written beside the track.
    fn value_text(&self) -> String {
        format!("{} to {}", Self::number(self.low), Self::number(self.high))
    }

    /// Returns the room kept for the value text.  It is worked out from the range, not the
    /// values, so the track doesn't change length during a drag.
    fn text_width(&self) -> u32 {
        if !self.show_value {
            return 0;
        }

        let widest = Self::number(self.min)
            .len()
            .max(Self::number(self.max).len());
        // Without a whole-number step the values may have two decimals.
        let decimals = if self.step > 0.0 && self.step.fract() == 0.0 && self.min.fract() == 0.0 {
            0
        } else {
            3
        };
        let characters = (widest + decimals) * 2 + " to ".len();

        characters as u32 * CHAR_WIDTH + TEXT_GAP - THUMB_WIDTH / 2
    }

    /// Returns where the track starts and how long it is.  The thumbs' centers travel over it,
    /// so it is inset by half a thumb, by the focus outline's margin (so the outline isn't
    /// clipped at either end), and by the value text's room.
    fn track(&self) -> (i32, i32) {
        let reserved = self.text_width() as i32;
        // Right to left, the value text takes the room at the left end.
        let before = if self.is_rtl() { reserved } else { 0 };
        let width = self.get_size().w.min(i32::MAX as u32) as i32;

        (
            before + THUMB_WIDTH as i32 / 2 + FOCUS_MARGIN,
            (width - reserved - THUMB_WIDTH as i32 - 2 * FOCUS_MARGIN).max(0),
        )
    }

    /// Returns the horizontal coordinate of a value, in the slider's own coordinates.
    fn position_of(&self, value: f64) -> i32 {
        let (start, length) = self.track();
        let fraction = if self.max > self.min {
            ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let along = if self.is_rtl() {
            1.0 - fraction
        } else {
            fraction
        };

        start + (f64::from(length) * along).round() as i32
    }

    /// Returns the value under a horizontal coordinate, not limited to the range.
    fn value_under(&self, x: i32) -> f64 {
        let (start, length) = self.track();
        let along = if length > 0 {
            f64::from(x.saturating_sub(start)) / f64::from(length)
        } else {
            0.0
        };
        let fraction = if self.is_rtl() { 1.0 - along } else { along };

        self.min + fraction * (self.max - self.min)
    }

    /// Returns a thumb's rectangle in the slider's own coordinates.
    fn thumb_bounds(&self, thumb: Thumb) -> Rect {
        let center = self.get_size().h as i32 / 2;

        Rect::new(
            self.position_of(self.value_of(thumb)) - THUMB_WIDTH as i32 / 2,
            center - THUMB_HEIGHT as i32 / 2,
            THUMB_WIDTH,
            THUMB_HEIGHT,
        )
    }

    /// Posts the values.
    fn announce(&self, ctx: &mut EventCtx) {
        ctx.post(
            EventTarget::ApplicationOnly,
            RangeChanged {
                id: self.get_id(),
                low: self.low,
                high: self.high,
            },
        );
    }

    /// Takes values the user asked for and, if either differs, invalidates the slider and
    /// announces them: at once, or on release for an outline drag.
    fn change_to(&mut self, low: f64, high: f64, ctx: &mut EventCtx) {
        if low == self.low && high == self.high {
            return;
        }

        self.low = low;
        self.high = high;
        self.set_invalidated(true);

        match self.drag.as_mut() {
            Some(drag) if drag.outline => drag.unannounced = true,
            _ => self.announce(ctx),
        }
    }

    /// Moves one thumb as far toward a value as it can go.
    fn move_thumb(&mut self, thumb: Thumb, value: f64, ctx: &mut EventCtx) {
        let value = self.limited(thumb, value);

        match thumb {
            Thumb::Low => self.change_to(value, self.high, ctx),
            Thumb::High => self.change_to(self.low, value, ctx),
        }
    }

    /// Moves both thumbs, keeping the distance between them, so the lower one is at `low` or as
    /// near as the range allows.
    fn move_span(&mut self, low: f64, ctx: &mut EventCtx) {
        let width = self.high - self.low;
        let low = self.snap(low).min(self.clean(self.max - width));

        self.change_to(low, self.clean(low + width), ctx);
    }

    /// Starts a drag of whatever is at a point in the slider's own coordinates.
    fn press(&mut self, at: Point, outline: bool, ctx: &mut EventCtx) {
        let (low, high) = (self.position_of(self.low), self.position_of(self.high));
        let hit = |thumb| {
            let r = self.thumb_bounds(thumb);

            at.x >= r.x && at.x < r.x + r.w as i32 && at.y >= r.y && at.y < r.y + r.h as i32
        };
        let nearer = if (at.x - low).abs() < (at.x - high).abs() {
            Thumb::Low
        } else {
            Thumb::High
        };
        let on_thumb = hit(Thumb::Low) || hit(Thumb::High);
        let grip = if on_thumb && self.low == self.high {
            Grip::Either(at.x)
        } else if on_thumb {
            let thumb = match (hit(Thumb::Low), hit(Thumb::High)) {
                (true, false) => Thumb::Low,
                (false, true) => Thumb::High,
                _ => nearer,
            };

            Grip::Thumb(thumb, self.position_of(self.value_of(thumb)) - at.x)
        } else if at.x > low.min(high) && at.x < low.max(high) {
            Grip::Span(self.value_under(at.x) - self.low)
        } else {
            Grip::Thumb(nearer, 0)
        };

        if let Grip::Thumb(thumb, _) = grip {
            self.active = thumb;
        }

        self.drag = Some(Drag {
            grip,
            outline,
            unannounced: false,
        });
        self.set_invalidated(true);

        // A press on a thumb only grabs it: a value doesn't survive the trip through whole
        // pixels, so following the pointer now would change it.
        if !on_thumb {
            self.follow(at.x, ctx);
        }
    }

    /// Moves what is being dragged to follow the pointer at the horizontal coordinate `x`.
    fn follow(&mut self, x: i32, ctx: &mut EventCtx) {
        let Some(mut grip) = self.drag.map(|drag| drag.grip) else {
            return;
        };

        if let Grip::Either(from) = grip {
            if x == from {
                return;
            }

            // Toward larger values only the upper thumb can go, and toward smaller the lower.
            let thumb = if (x > from) != self.is_rtl() {
                Thumb::High
            } else {
                Thumb::Low
            };

            grip = Grip::Thumb(thumb, self.position_of(self.value_of(thumb)) - from);
            self.active = thumb;
            self.set_invalidated(true);

            if let Some(drag) = self.drag.as_mut() {
                drag.grip = grip;
            }
        }

        match grip {
            Grip::Thumb(thumb, offset) => {
                let value = self.value_under(x.saturating_add(offset));

                self.move_thumb(thumb, value, ctx);
            }
            Grip::Span(above) => self.move_span(self.value_under(x) - above, ctx),
            Grip::Either(_) => {}
        }
    }

    /// Ends a drag, announcing what an outline drag changed, then that editing is finished.
    fn release(&mut self, ctx: &mut EventCtx) {
        let Some(drag) = self.drag.take() else {
            return;
        };

        self.set_invalidated(true);

        if drag.unannounced {
            self.announce(ctx);
        }

        ctx.emit(Event::EditingFinished { id: self.get_id() });
    }

    /// Handles a key press: Tab between the thumbs, and the keys that move the focused one.
    fn on_key(&mut self, key: Key, modifiers: Modifiers, ctx: &mut EventCtx) -> Propagation {
        if key == Key::Tab {
            if modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) {
                return Propagation::Continue;
            }

            let (from, to) = if modifiers.intersects(Modifiers::SHIFT) {
                (Thumb::High, Thumb::Low)
            } else {
                (Thumb::Low, Thumb::High)
            };
            let within = self.active == from;

            // Leaving keeps the thumb, so coming straight back the other way starts on it.
            if within {
                self.active = to;
                self.set_invalidated(true);
                return Propagation::Stop;
            }

            return Propagation::Continue;
        }

        // Right to left, the values grow leftward.
        let right = if self.is_rtl() {
            -self.key_step()
        } else {
            self.key_step()
        };
        let value = self.value_of(self.active);
        let target = match key {
            Key::Right => value + right,
            Key::Left => value - right,
            Key::Up => value + self.key_step(),
            Key::Down => value - self.key_step(),
            Key::PageUp => value + self.key_step() * PAGE_STEPS,
            Key::PageDown => value - self.key_step() * PAGE_STEPS,
            Key::Home => self.min,
            Key::End => self.max,
            _ => return Propagation::Continue,
        };

        self.move_thumb(self.active, target, ctx);
        Propagation::Stop
    }
}

impl Widget for RangeSlider {
    /// Returns the range slider's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the range slider's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the area around the thumb the keyboard moves.
    ///
    /// # Returns
    ///
    /// The rectangle to outline.
    fn focus_rect(&self) -> Option<Rect> {
        let thumb = self.thumb_bounds(self.active);
        let margin = FOCUS_MARGIN as u32 * 2;

        Some(Rect::new(
            thumb.x - FOCUS_MARGIN,
            thumb.y - FOCUS_MARGIN,
            thumb.w + margin,
            thumb.h + margin,
        ))
    }

    /// The slider is never drawn inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then its own.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::float("min", self.min));
        list.push(Property::float("max", self.max));
        list.push(Property::float("step", self.step));
        list.push(Property::float("min_gap", self.min_gap));
        list.push(Property::float("low", self.low));
        list.push(Property::float("high", self.high));
        list.push(Property::float("ticks", self.ticks));
        list.push(Property::bool("show_value", self.show_value));

        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `low` and `high`
    /// stop at the other value, as a dragged thumb does.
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
    /// Returns [`Error::Property`](pushrod::error::Error::Property) if there is no such
    /// property, it is read only, or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "min" => {
                let n = expect_float(name, value)?;
                let max = self.max;

                track(self, |w| w.set_range(n, max))
            }
            "max" => {
                let n = expect_float(name, value)?;
                let min = self.min;

                track(self, |w| w.set_range(min, n))
            }
            "step" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_step(n))
            }
            "min_gap" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_min_gap(n))
            }
            "low" => {
                let n = expect_float(name, value)?;

                track(self, |w| {
                    let low = w.limited(Thumb::Low, if n.is_nan() { w.min } else { n });

                    w.set_values(low, w.high);
                })
            }
            "high" => {
                let n = expect_float(name, value)?;

                track(self, |w| {
                    let high = w.limited(Thumb::High, if n.is_nan() { w.max } else { n });

                    w.set_values(w.low, high);
                })
            }
            "ticks" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_ticks(n))
            }
            "show_value" => {
                let show = expect_bool(name, value)?;

                track(self, |w| {
                    w.show_value = show;
                    w.set_invalidated(true);
                })
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A slider whose value reads as `20 to 70`.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Slider)
            .with_value(self.value_text())
            .with_actions(AccessActions::FOCUS)
    }

    /// Draws the track, the filled span, the ticks, the thumbs, and (with `show_value`) the
    /// values.  A thumb is dark while it is dragged.  Colors set with [`Widget::set_style`]
    /// override the background, the track, span and frames (`border_color`), and the text
    /// (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the range slider.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.border_color.unwrap_or(Color::BLACK);
        let bounds = self.get_size();
        let center = bounds.h as i32 / 2;
        let (start, length) = self.track();
        let (low, high) = (self.position_of(self.low), self.position_of(self.high));

        paint::fill(p, appearance.background.unwrap_or(self.get_color()));

        p.fill_rect(Rect::new(start, center - 1, length as u32, 2), ink);
        p.fill_rect(
            Rect::new(
                low.min(high),
                center - SPAN_HEIGHT as i32 / 2,
                low.abs_diff(high),
                SPAN_HEIGHT,
            ),
            ink,
        );

        if self.ticks > 0.0 && self.max > self.min {
            let count = ((self.max - self.min) / self.ticks + TOLERANCE).floor() as u32;
            let top = center + THUMB_HEIGHT as i32 / 2 + 2;

            for index in 0..=count.min(1000) {
                let at = self.position_of(self.min + f64::from(index) * self.ticks);

                p.fill_rect(Rect::new(at, top, 1, TICK_LENGTH), ink);
            }
        }

        for thumb in [Thumb::Low, Thumb::High] {
            let dragged = matches!(
                self.drag,
                Some(Drag { grip: Grip::Thumb(held, _), .. }) if held == thumb
            );
            let area = self.thumb_bounds(thumb);

            p.fill_rect(area, if dragged { DRAGGED } else { Color::WHITE });
            p.rect(area, ink);
        }

        if self.show_value {
            let room = self.text_width().saturating_sub(TEXT_GAP - THUMB_WIDTH / 2);
            let x = if self.is_rtl() {
                0
            } else {
                start + length + TEXT_GAP as i32
            };
            let color = appearance.foreground.unwrap_or(Color::BLACK);
            let font = appearance
                .font
                .as_ref()
                .map_or_else(Font::default, |style| style.font.clone());
            let style = TextStyle::new(font, color, TextJustify::Left);

            paint::text(
                p,
                Rect::new(x, 0, room, bounds.h),
                &style,
                color,
                &self.value_text(),
                Truncate::End,
            );
        }
    }

    /// Drags the thumbs and the span, and moves the focused thumb with the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the range slider.
    /// * `ctx` - Posts `RangeChanged`, emits `EditingFinished`, and gives the slider's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events and keys it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            self.drag = None;
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: &Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let outline = self.effective_drawing_mode(ctx).is_outline();

                self.press(local(position), outline, ctx);
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                self.follow(local(position).x, ctx);
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => self.release(ctx),
            Event::KeyPressed { key, modifiers, .. } => {
                return self.on_key(*key, *modifiers, ctx);
            }
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }
}
