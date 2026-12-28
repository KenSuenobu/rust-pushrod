// Dial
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

//! # Dial
//!
//! A [`Dial`] is a round control, a rotary knob, for values that are naturally turned: volume,
//! pan, gain, or an angle.  It takes less room than a slider.
//!
//! ```text
//!        ' ' | ' '
//!      '   .---.   '
//!     -   /  /  \   -
//!     -  |  /    |  -
//!         \     /
//!      '   '---'   '
//!        Volume 65
//! ```
//!
//! An indicator line shows the value, clockwise from the lower left (the smallest) to the lower
//! right (the largest), with [notch marks](Dial::notches) around the rim.  A
//! [wrapping](Dial::wrapping) dial turns all the way round, from the top, and rolls over: its
//! largest value is the same place as its smallest, as for angles.  The value can be written
//! below the circle with [`show_value`](Dial::show_value), after a [`prefix`](Dial::prefix).
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Drag from inside the circle | up raises the value, down lowers it; 200 pixels is the whole range |
//! | Drag from around the rim | turns the dial as the pointer goes round its center |
//! | Mouse wheel | steps up or down |
//! | Up, Right / Down, Left | steps up / down |
//! | Page Up / Page Down | steps ten times up / down |
//! | Home / End | the smallest / largest value |
//!
//! # Events
//!
//! The dial emits the core's `ValueChanged { id }` each time the user changes the value, and
//! `EditingFinished { id }` when a drag that turned it is released.  Register for them with
//! `Engine::on_value_change` and `Engine::on_editing_finished`, and read the value with
//! [`Dial::get_value`].  In the outline drawing mode the indicator still follows the pointer,
//! but `ValueChanged` is emitted once, on release.  Changing the value from code emits nothing.
//!
//! # Gauge
//!
//! A [`Gauge`] is the dial's read-only style, for dashboards and instrument panels: a labelled
//! scale with colored ranges, a needle, and the value as text.  It takes no input.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::dial::Dial;
//!
//! let mut engine: Engine<f64> = Engine::new(size(200, 150), 30);
//! let volume = engine.add_widget(
//!     Dial::new(0.0, 100.0)
//!         .value(30.0)
//!         .show_value(true)
//!         .prefix("Volume")
//!         .at(10, 10),
//! );
//!
//! engine.on_value_change(volume, move |level, ui| {
//!     if let Some(dial) = ui.get::<Dial>(volume) {
//!         *level = dial.get_value();
//!     }
//! });
//!
//! assert_eq!(engine.widgets().get_as::<Dial>(volume).unwrap().get_value(), 30.0);
//! ```

mod gauge;

pub use gauge::Gauge;

use std::f64::consts::PI;

use pushrod::accessibility::{AccessActions, AccessInfo, NumericValue, Role};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, expect_int, expect_text,
    set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, Widget, WidgetCore};

/// The width of a new dial, which leaves room for its focus outline, as in the mockup.
const WIDTH: u32 = 89;

/// The height of a new dial: the circle's square and the value below it.
const HEIGHT: u32 = 106;

/// How much of the height the value text takes below the circle's square.
const TEXT_ROOM: i32 = 17;

/// The height of the value text's line.
const TEXT_HEIGHT: u32 = 18;

/// The size of the value text, in points.
const FONT_SIZE: u16 = 12;

/// The space between the circle and the focus outline; the notches are inside it.
const MARGIN: i32 = 10;

/// The notches of a new dial, as in the mockup.
const NOTCHES: u32 = 11;

/// The most notches a dial draws.
const MAX_NOTCHES: u32 = 360;

/// The color of the notches and the value text.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// How many degrees a dial that doesn't wrap turns, centered on the top.
const SWEEP: f64 = 270.0;

/// How many pixels of vertical dragging cover the whole range.
const DRAG_PIXELS: f64 = 200.0;

/// How many steps Page Up and Page Down move.
const PAGE_STEPS: i32 = 10;

/// What a value is rounded to, so that steps such as 0.1 don't drift.
const PRECISION: f64 = 1e9;

/// The events a dial emits, for the registry.
pub(crate) const DIAL_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user turned or stepped the dial.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .default_event()
    .with_callback("on_value_change"),
    EventInfo::new(
        "EditingFinished",
        "A drag that turned the dial was released.",
        EventKind::EditingFinished,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_editing_finished"),
];

/// A drag in progress.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// Whether the press was around the rim, so the pointer's angle turns the dial.
    around: bool,
    /// Where the pointer was last: its angle in degrees around the center, or its height.
    last: f64,
    /// The value before snapping, so that small movements add up.
    exact: f64,
    /// Whether the value has changed since the press.
    changed: bool,
    /// Whether the drag is in outline mode, so `ValueChanged` waits for the release.
    outline: bool,
}

/// A rotary knob that picks a value from a range.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::dial::Dial;
///
/// let heading = Dial::new(0.0, 360.0).wrapping(true).step(15.0).value(375.0);
///
/// assert_eq!(heading.get_value(), 15.0);
/// ```
#[derive(Debug)]
pub struct Dial {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The smallest value.
    min: f64,
    /// The largest value.
    max: f64,
    /// The value, within the range and on the step.
    value: f64,
    /// What values are multiples of, counted from `min`; 0 for no snapping.
    step: f64,
    /// Whether the value rolls over from one end to the other.
    wrapping: bool,
    /// How many notch marks are drawn around the rim.
    notches: u32,
    /// Whether the value is written below the circle.
    show_value: bool,
    /// The label written before the value.
    prefix: String,
    /// The drag in progress.
    drag: Option<Drag>,
}

impl Dial {
    /// Creates a dial from `min` to `max` at `min`, 89 by 106 pixels at the upper left-hand
    /// corner of its parent.  The step is 1, it does not wrap, it has 11 notches, and the value
    /// is not written below it.  It takes keyboard focus.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.  A value that is not finite becomes 0.
    /// * `max` - The largest value.  A value that is not finite becomes 100.  If it is less than
    ///   `min`, the two are swapped.
    ///
    /// # Returns
    ///
    /// The new dial.
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = Self::sanitize(min, max);
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::SCROLL
                | EventMask::KEYBOARD,
        );

        let mut dial = Self {
            core,
            min,
            max,
            value: min,
            step: 1.0,
            wrapping: false,
            notches: NOTCHES,
            show_value: false,
            prefix: String::new(),
            drag: None,
        };

        dial.set_behavior(Behavior::FOCUSABLE);
        dial
    }

    /// Sets the step that values snap to.
    ///
    /// # Arguments
    ///
    /// * `step` - The step; see [`Dial::set_step`].
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.set_step(step);
        self
    }

    /// Sets the starting value.
    ///
    /// # Arguments
    ///
    /// * `value` - The value; see [`Dial::set_value`].
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.set_value(value);
        self
    }

    /// Sets whether the value rolls over, as for angles and compass headings.
    ///
    /// # Arguments
    ///
    /// * `wrapping` - `true` to wrap; see [`Dial::set_wrapping`].
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn wrapping(mut self, wrapping: bool) -> Self {
        self.set_wrapping(wrapping);
        self
    }

    /// Sets how many notch marks are drawn around the rim.
    ///
    /// # Arguments
    ///
    /// * `notches` - How many; see [`Dial::set_notches`].
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn notches(mut self, notches: u32) -> Self {
        self.set_notches(notches);
        self
    }

    /// Sets whether the value is written below the circle.
    ///
    /// # Arguments
    ///
    /// * `show` - `true` to write it.
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn show_value(mut self, show: bool) -> Self {
        self.set_show_value(show);
        self
    }

    /// Sets the label written before the value ("Volume"), which also names the dial to a
    /// screen reader.
    ///
    /// # Arguments
    ///
    /// * `prefix` - The label.
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn prefix(mut self, prefix: &str) -> Self {
        self.set_prefix(prefix);
        self
    }

    /// Sets the upper left-hand corner, relative to the parent `Widget`.
    ///
    /// # Arguments
    ///
    /// * `x` - Horizontal position in pixels.
    /// * `y` - Vertical position in pixels.
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The circle grows or shrinks to fit.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The dial, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the value.
    ///
    /// # Returns
    ///
    /// The value, within the range.
    pub fn get_value(&self) -> f64 {
        self.value
    }

    /// Sets the value, snapped to the step.  It is limited to the range, or, when the dial
    /// wraps, rolled over into it.  A value that is not finite is ignored.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `value` - The new value.
    pub fn set_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }

        let value = self.snap(value);

        if value != self.value {
            self.value = value;

            if let Some(drag) = self.drag.as_mut() {
                drag.exact = value;
            }

            self.set_invalidated(true);
        }
    }

    /// Returns the range.
    ///
    /// # Returns
    ///
    /// The smallest and largest values.
    pub fn range(&self) -> (f64, f64) {
        (self.min, self.max)
    }

    /// Sets the range, and brings the value into it.  The bounds are repaired as by
    /// [`Dial::new`].  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    pub fn set_range(&mut self, min: f64, max: f64) {
        (self.min, self.max) = Self::sanitize(min, max);
        self.value = self.snap(self.value);
        self.set_invalidated(true);
    }

    /// Returns the step.
    ///
    /// # Returns
    ///
    /// The step, or 0 when values are not snapped.
    pub fn get_step(&self) -> f64 {
        self.step
    }

    /// Snaps values to multiples of `step`, counted from the smallest value; the largest value
    /// can always be reached.  0, a negative number, or a value that is not finite turns
    /// snapping off, and the keys and wheel then move a hundredth of the range.
    ///
    /// # Arguments
    ///
    /// * `step` - The step.
    pub fn set_step(&mut self, step: f64) {
        self.step = if step.is_finite() && step > 0.0 {
            step
        } else {
            0.0
        };
        self.value = self.snap(self.value);
        self.set_invalidated(true);
    }

    /// Returns whether the value rolls over.
    ///
    /// # Returns
    ///
    /// `true` if the dial wraps.
    pub fn is_wrapping(&self) -> bool {
        self.wrapping
    }

    /// Sets whether the value rolls over from one end of the range to the other.  A wrapping
    /// dial turns all the way round, and its largest value is the same as its smallest, which
    /// is the one it reports: from 0 to 360, 360 reads as 0.
    ///
    /// # Arguments
    ///
    /// * `wrapping` - `true` to wrap.
    pub fn set_wrapping(&mut self, wrapping: bool) {
        self.wrapping = wrapping;
        self.value = self.snap(self.value);
        self.set_invalidated(true);
    }

    /// Returns how many notch marks are drawn.
    ///
    /// # Returns
    ///
    /// The count; 0 for none.
    pub fn get_notches(&self) -> u32 {
        self.notches
    }

    /// Sets how many notch marks are drawn, evenly spaced along the dial's travel.  They only
    /// mark the rim: the [step](Dial::set_step) is what values snap to.
    ///
    /// # Arguments
    ///
    /// * `notches` - How many, at most 360; 0 draws none.
    pub fn set_notches(&mut self, notches: u32) {
        self.notches = notches.min(MAX_NOTCHES);
        self.set_invalidated(true);
    }

    /// Returns whether the value is written below the circle.
    ///
    /// # Returns
    ///
    /// `true` when it is.
    pub fn shows_value(&self) -> bool {
        self.show_value
    }

    /// Sets whether the value is written below the circle.
    ///
    /// # Arguments
    ///
    /// * `show` - `true` to write it.
    pub fn set_show_value(&mut self, show: bool) {
        self.show_value = show;
        self.set_invalidated(true);
    }

    /// Returns the label written before the value.
    ///
    /// # Returns
    ///
    /// The label; empty for none.
    pub fn get_prefix(&self) -> &str {
        &self.prefix
    }

    /// Sets the label written before the value; see [`Dial::prefix`].
    ///
    /// # Arguments
    ///
    /// * `prefix` - The label.
    pub fn set_prefix(&mut self, prefix: &str) {
        self.prefix = prefix.to_string();
        self.set_invalidated(true);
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

    /// Returns the width of the range, kept finite for the widest ranges.
    fn span(&self) -> f64 {
        (self.max - self.min).min(f64::MAX)
    }

    /// Brings a finite value into the range, limiting it or rolling it over, and onto the step.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The nearest value the dial can hold.
    fn snap(&self, value: f64) -> f64 {
        let value = self.bound(value);
        let mut snapped = value;

        if self.step > 0.0 {
            let grid = self.min + ((value - self.min) / self.step).round() * self.step;
            let grid = grid.clamp(self.min, self.max);

            // The largest value is reachable even when the steps don't land on it.
            snapped = if self.max - value < (grid - value).abs() {
                self.max
            } else {
                grid
            };
        }

        // Drop the floating-point noise of the arithmetic.  A value too large to scale is
        // left as it is.
        let rounded = (snapped * PRECISION).round() / PRECISION;

        if rounded.is_finite() {
            snapped = rounded.clamp(self.min, self.max);
        }

        if self.wrapping && snapped >= self.max {
            self.min
        } else {
            snapped
        }
    }

    /// Limits a value to the range or, when wrapping, rolls it over.
    ///
    /// # Arguments
    ///
    /// * `value` - The value.
    ///
    /// # Returns
    ///
    /// The value, from `min` to `max`.
    fn bound(&self, value: f64) -> f64 {
        if self.wrapping && self.span() > 0.0 && !(self.min..self.max).contains(&value) {
            let turned = self.min + (value - self.min).rem_euclid(self.span());

            if turned.is_finite() {
                return turned.clamp(self.min, self.max);
            }
        }

        value.clamp(self.min, self.max)
    }

    /// Returns how far round its travel a value is, from 0 to 1.
    fn fraction(&self, value: f64) -> f64 {
        let span = self.span();

        if span > 0.0 {
            ((value - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Returns how many degrees the dial turns from its smallest value to its largest.
    fn sweep(&self) -> f64 {
        if self.wrapping { 360.0 } else { SWEEP }
    }

    /// Returns the direction of a point along the travel, in degrees clockwise from the top.
    ///
    /// # Arguments
    ///
    /// * `fraction` - How far along, from 0 to 1.
    ///
    /// # Returns
    ///
    /// The angle: from -135 to 135, or from 0 to 360 when wrapping.
    fn angle(&self, fraction: f64) -> f64 {
        let start = if self.wrapping { 0.0 } else { -SWEEP / 2.0 };

        start + fraction * self.sweep()
    }

    /// Returns the circle's center and radius, in the dial's own coordinates.  The value text,
    /// when shown, takes the bottom of the dial.
    fn circle(&self) -> (Point, i32) {
        let bounds = self.get_size();
        let width = bounds.w.min(i32::MAX as u32) as i32;
        let room = if self.show_value { TEXT_ROOM } else { 0 };
        let height = (bounds.h.min(i32::MAX as u32) as i32 - room).max(0);
        let radius = ((width.min(height) - 1) / 2 - MARGIN).max(0);

        (point(width / 2, height / 2), radius)
    }

    /// Returns the value as written below the circle: the prefix, then a whole number without
    /// decimals, or else at most two decimals with trailing zeros removed.
    fn value_text(&self) -> String {
        let number = number(self.value);

        if self.prefix.is_empty() {
            number
        } else {
            format!("{} {number}", self.prefix)
        }
    }

    /// Returns how far one arrow key or wheel step moves: the step, or a hundredth of the
    /// range when values are not snapped.
    fn key_step(&self) -> f64 {
        if self.step > 0.0 {
            self.step
        } else {
            self.span() / 100.0
        }
    }

    /// Moves to a value the user asked for, and announces a change: at once, or on release for
    /// an outline drag.
    ///
    /// # Arguments
    ///
    /// * `target` - The value asked for, which may be out of range.
    /// * `ctx` - Emits `ValueChanged`.
    fn change_to(&mut self, target: f64, ctx: &mut EventCtx) {
        if target.is_nan() {
            return;
        }

        let value = self.snap(target);

        if value == self.value {
            return;
        }

        self.value = value;
        self.set_invalidated(true);

        if let Some(drag) = self.drag.as_mut() {
            drag.changed = true;

            if drag.outline {
                return;
            }
        }

        ctx.emit(Event::ValueChanged { id: self.get_id() });
    }

    /// Steps the value from the keyboard or the wheel.
    ///
    /// # Arguments
    ///
    /// * `steps` - How many; negative steps down.
    /// * `ctx` - Emits `ValueChanged`.
    fn step_by(&mut self, steps: i32, ctx: &mut EventCtx) {
        let mut target = self.value + f64::from(steps) * self.key_step();

        // A wrapping dial goes round its steps, even when they don't divide the range.
        if self.wrapping && self.span() > 0.0 {
            target = self.min + (target - self.min).rem_euclid(self.key_turn());
        }

        self.move_to(target, ctx);
    }

    /// Returns how far the keys and wheel go to come round a wrapping dial: the range, rounded
    /// up to a whole number of steps.
    fn key_turn(&self) -> f64 {
        if self.step > 0.0 {
            // The allowance keeps a quotient such as 3.0000000001 from adding a step.
            let turn = (self.span() / self.step - 1e-9).ceil().max(1.0) * self.step;

            if turn.is_finite() {
                return turn;
            }
        }

        self.span()
    }

    /// Moves to a value from the keyboard or the wheel; a drag in progress goes on from there.
    ///
    /// # Arguments
    ///
    /// * `target` - The value asked for.
    /// * `ctx` - Emits `ValueChanged`.
    fn move_to(&mut self, target: f64, ctx: &mut EventCtx) {
        self.change_to(target, ctx);

        if let Some(drag) = self.drag.as_mut() {
            drag.exact = self.value;
        }
    }

    /// Starts a drag: around the center for a press near the rim, and otherwise vertical.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the press was, in the dial's own coordinates.
    /// * `outline` - Whether the drag is in outline mode.
    fn press(&mut self, at: Point, outline: bool) {
        let (center, radius) = self.circle();
        let (dx, dy) = (f64::from(at.x - center.x), f64::from(at.y - center.y));
        let distance = dx.hypot(dy);
        let around =
            distance > f64::from(radius - MARGIN) && distance <= f64::from(radius + MARGIN);

        self.drag = Some(Drag {
            around,
            last: if around {
                heading(center, at)
            } else {
                f64::from(at.y)
            },
            exact: self.value,
            changed: false,
            outline,
        });
    }

    /// Turns the dial as a drag moves to `at`.
    ///
    /// # Arguments
    ///
    /// * `at` - Where the pointer is, in the dial's own coordinates.
    /// * `ctx` - Emits `ValueChanged`.
    fn follow(&mut self, at: Point, ctx: &mut EventCtx) {
        let (center, _) = self.circle();
        let (span, sweep) = (self.span(), self.sweep());
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let (now, turned) = if drag.around {
            let now = heading(center, at);
            // The short way round, so crossing the bottom doesn't jump.
            let turned = (now - drag.last + 180.0).rem_euclid(360.0) - 180.0;

            (now, turned / sweep)
        } else {
            let now = f64::from(at.y);

            (now, (drag.last - now) / DRAG_PIXELS)
        };

        drag.last = now;

        if turned == 0.0 {
            return;
        }

        let exact = drag.exact + turned * span;

        // Held to the range, so turning back from an end moves at once.
        let exact = self.bound(exact);

        if let Some(drag) = self.drag.as_mut() {
            drag.exact = exact;
        }

        self.change_to(exact, ctx);
    }

    /// Ends a drag, announcing it if it turned the dial.
    ///
    /// # Arguments
    ///
    /// * `ctx` - Emits `ValueChanged`, held back in outline mode, and `EditingFinished`.
    fn release(&mut self, ctx: &mut EventCtx) {
        let Some(drag) = self.drag.take() else {
            return;
        };

        if drag.changed {
            if drag.outline {
                ctx.emit(Event::ValueChanged { id: self.get_id() });
            }

            ctx.emit(Event::EditingFinished { id: self.get_id() });
        }
    }
}

/// Returns a number as a dial or gauge writes it: a whole number without decimals, or else at
/// most two decimals with trailing zeros removed.
fn number(value: f64) -> String {
    // Adding zero turns -0 into 0.
    let text = format!("{:.2}", value + 0.0);

    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Returns the direction from `center` to `at`, in degrees clockwise from the top.
fn heading(center: Point, at: Point) -> f64 {
    let (dx, dy) = (f64::from(at.x - center.x), f64::from(at.y - center.y));

    dx.atan2(-dy) * 180.0 / PI
}

/// Returns the point `distance` pixels from `center` in a direction.
///
/// # Arguments
///
/// * `center` - The point to measure from.
/// * `degrees` - The direction, clockwise from the top.
/// * `distance` - How far, in pixels.
///
/// # Returns
///
/// The nearest pixel.
fn polar(center: Point, degrees: f64, distance: i32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let distance = f64::from(distance);

    point(
        center.x + (distance * sin).round() as i32,
        center.y - (distance * cos).round() as i32,
    )
}

/// Fills a disc one row at a time, since the painter has no circle primitive.
///
/// # Arguments
///
/// * `p` - The painter.
/// * `center` - The disc's center.
/// * `radius` - The disc's radius in pixels.
/// * `color` - The color to fill it with.
fn fill_disc(p: &mut dyn Painter, center: Point, radius: i32, color: Color) {
    let r = f64::from(radius);

    for dy in -radius..=radius {
        let rise = f64::from(dy);
        let half = (r * r - rise * rise + r).sqrt().floor() as i32;

        p.fill_rect(
            Rect::new(center.x - half, center.y + dy, (half * 2 + 1) as u32, 1),
            color,
        );
    }
}

impl Widget for Dial {
    /// Returns the dial's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the dial's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the square around the circle and its notches, as in the mockup.
    ///
    /// # Returns
    ///
    /// The rectangle to outline.
    fn focus_rect(&self) -> Option<Rect> {
        let (center, radius) = self.circle();
        let reach = radius + MARGIN;
        let side = reach as u32 * 2 + 1;

        Some(Rect::new(center.x - reach, center.y - reach, side, side))
    }

    /// The dial is never drawn inverted, so the focus outline stays black.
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
        list.push(Property::float("value", self.value));
        list.push(Property::bool("wrapping", self.wrapping));
        list.push(Property::int("notches", i64::from(self.notches)));
        list.push(Property::bool("show_value", self.show_value));
        list.push(Property::text("prefix", &self.prefix));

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
            "value" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_value(n))
            }
            "wrapping" => {
                let wrapping = expect_bool(name, value)?;

                track(self, |w| w.set_wrapping(wrapping))
            }
            "notches" => {
                let notches = expect_int(name, value)?.clamp(0, i64::from(MAX_NOTCHES)) as u32;

                track(self, |w| w.set_notches(notches))
            }
            "show_value" => {
                let show = expect_bool(name, value)?;

                track(self, |w| w.set_show_value(show))
            }
            "prefix" => {
                let prefix = expect_text(name, value)?.to_string();

                track(self, |w| w.set_prefix(&prefix))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A numeric control with the value and range, named by the prefix.
    fn accessibility(&self) -> AccessInfo {
        let info = AccessInfo::of(self, Role::Slider)
            .with_numeric(NumericValue {
                value: self.value,
                min: self.min,
                max: self.max,
                step: (self.step > 0.0).then_some(self.step),
            })
            .with_value(self.value_text())
            .with_actions(AccessActions::FOCUS | AccessActions::SET_VALUE);

        if self.prefix.is_empty() {
            info
        } else {
            info.with_literal_name(&self.prefix)
        }
    }

    /// Draws the circle, its notches and indicator line, and the value below when shown.
    /// Colors set with [`Widget::set_style`] override the background, the ink of the circle and
    /// indicator (`border_color`), and the notches and text (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the dial.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.border_color.unwrap_or(Color::BLACK);
        let dim = appearance.foreground.unwrap_or(DARK);
        let (center, radius) = self.circle();

        paint::fill(p, appearance.background.unwrap_or(self.get_color()));

        if radius > 0 {
            fill_disc(p, center, radius, ink);
            fill_disc(p, center, radius - 1, Color::WHITE);

            // A wrapping dial's two ends are one place, so it has one gap more.
            let gaps = if self.wrapping {
                self.notches
            } else {
                self.notches.saturating_sub(1)
            };

            for notch in 0..self.notches {
                let degrees = self.angle(f64::from(notch) / f64::from(gaps.max(1)));

                p.line(
                    polar(center, degrees, radius + 3),
                    polar(center, degrees, radius + 7),
                    dim,
                );
            }

            // The indicator, three pixels thick: offset across its shallower direction.
            let tip = polar(
                center,
                self.angle(self.fraction(self.value)),
                (radius - 5).max(0),
            );
            let flat = (tip.x - center.x).abs() > (tip.y - center.y).abs();

            for offset in -1..=1 {
                let (x, y) = if flat { (0, offset) } else { (offset, 0) };

                p.line(
                    point(center.x + x, center.y + y),
                    point(tip.x + x, tip.y + y),
                    ink,
                );
            }
        }

        if self.show_value {
            let font = appearance.font.as_ref().map_or_else(
                || Font::default().with_size(FONT_SIZE),
                |style| style.font.clone(),
            );
            let style = TextStyle::new(font, dim, TextJustify::Center);
            let area = Rect::new(
                0,
                center.y + radius + MARGIN,
                self.get_size().w,
                TEXT_HEIGHT,
            );

            paint::text(p, area, &style, dim, &self.value_text(), Truncate::End);
        }
    }

    /// Turns the dial for drags, the wheel, and the keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the dial.
    /// * `ctx` - Emits `ValueChanged` and `EditingFinished`, and gives the dial's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the pointer events, keys, and wheel movement it handles;
    /// otherwise [`Propagation::Continue`].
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

                self.press(local(position), outline);
            }
            Event::PointerMoved { position, .. } if self.drag.is_some() => {
                self.follow(local(position), ctx);
            }
            Event::PointerReleased {
                button: MouseButton::Left,
                ..
            } if self.drag.is_some() => self.release(ctx),
            Event::Scrolled { delta, .. } if delta.y != 0 => {
                self.step_by(delta.y.clamp(-PAGE_STEPS, PAGE_STEPS), ctx);
            }
            Event::KeyPressed { key, .. } => match key {
                Key::Up | Key::Right => self.step_by(1, ctx),
                Key::Down | Key::Left => self.step_by(-1, ctx),
                Key::PageUp => self.step_by(PAGE_STEPS, ctx),
                Key::PageDown => self.step_by(-PAGE_STEPS, ctx),
                Key::Home => self.move_to(self.min, ctx),
                // A wrapping dial's largest value is its smallest, so End goes to the last step.
                Key::End if self.wrapping => {
                    self.move_to(self.min + self.key_turn() - self.key_step(), ctx);
                }
                Key::End => self.move_to(self.max, ctx),
                _ => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }
}
