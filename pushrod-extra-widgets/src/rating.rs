// Rating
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

//! # Rating
//!
//! A [`Rating`] is a row of flat stars for entering or showing a rating, such as the stars of a
//! review or of a song in a library.
//!
//! ```text
//!  ★ ★ ★ ☆ ☆
//! ```
//!
//! | Input | What it does |
//! |---|---|
//! | Pointer over a star | previews the value a click would set |
//! | Click on a star | sets that value |
//! | Right, Up / Left, Down | one star (or half a star) more / less |
//! | Home / End | no stars / all of them |
//!
//! With [`half_steps`](Rating::half_steps), the left half of a star sets half of it.
//! A [`read_only`](Rating::read_only) rating only displays: it takes no focus and no input.
//!
//! In a right-to-left window the stars fill from the right, and Left and Right swap.
//!
//! # Events
//!
//! A value the user chooses posts [`RatingChanged`]; receive it with
//! [`RatingCallbacks::on_rating_change`].  The core's `ValueChanged { id }` is emitted too.
//! Changing the value from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::rating::{Rating, RatingCallbacks};
//!
//! let mut engine: Engine<f64> = Engine::new(size(240, 80), 30);
//! let stars = engine.add_widget(Rating::new(5).value(3.0).at(10, 10));
//!
//! engine.on_rating_change(stars, |chosen, _ui, _id, value| *chosen = value);
//! ```

use pushrod::accessibility::{AccessActionKind, AccessActions, AccessInfo, NumericValue, Role};
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{
    EngineEvent, Event, EventCtx, EventKind, EventMask, EventPhase, EventTarget, Propagation,
};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::{Key, Modifiers, MouseButton};
use pushrod::paint::Painter;
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};

/// The width of one star's cell.
const CELL: u32 = 30;

/// The height of a new rating.
const HEIGHT: u32 = 36;

/// The space left of the first star's cell and, less one pixel, right of the last.
const MARGIN: u32 = 3;

/// The distance from a star's center to its points.
const RADIUS: f64 = 12.0;

/// How far from the center the inner corners are, as a share of [`RADIUS`].
const INNER: f64 = 0.45;

/// The most stars a rating has.
const MAX_STARS: u32 = 100;

/// The properties a form file can give a rating; `max` comes before `value`, which it limits.
pub(crate) const PROPERTY_NAMES: [&str; 4] = ["max", "half_steps", "value", "read_only"];

/// The events a rating emits, for the registry.
pub(crate) const RATING_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "ValueChanged",
        "The user set the rating.",
        EventKind::ValueChanged,
        &[PayloadField::new("id", "WidgetId")],
    )
    .with_callback("on_value_change"),
    EventInfo::new(
        "RatingChanged",
        "The user set the rating.",
        EventKind::Custom,
        &[
            PayloadField::new("id", "WidgetId"),
            PayloadField::new("value", "f64"),
        ],
    )
    .default_event()
    .with_callback("on_rating_change"),
];

/// Payload of the custom event posted when the user sets a [`Rating`].  Receive it with
/// [`RatingCallbacks::on_rating_change`], or with `Engine::on_custom::<RatingChanged, _>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatingChanged {
    /// The rating.
    pub id: WidgetId,
    /// The stars now set, a whole number or a half.
    pub value: f64,
}

/// Registers rating callbacks, which get the value, on an [`Engine`].
pub trait RatingCallbacks<S> {
    /// Registers a callback that runs each time the user sets a rating.
    ///
    /// # Arguments
    ///
    /// * `id` - The rating.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the rating's ID, and
    ///   the stars now set.
    fn on_rating_change<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f64) + 'static;
}

impl<S: 'static> RatingCallbacks<S> for Engine<S> {
    /// See [`RatingCallbacks::on_rating_change`].
    ///
    /// # Arguments
    ///
    /// * `id` - The rating.
    /// * `callback` - The callback.
    fn on_rating_change<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, f64) + 'static,
    {
        self.on_custom::<RatingChanged, _>(move |state, ui, _source, changed| {
            if changed.id == id {
                callback(state, ui, id, changed.value);
            }
        });
    }
}

/// A row of flat stars for entering or showing a rating.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::rating::Rating;
///
/// let average = Rating::new(5).value(3.5).read_only(true);
///
/// assert_eq!((average.get_value(), average.get_max()), (3.5, 5));
/// ```
#[derive(Debug)]
pub struct Rating {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// How many stars there are, at least 1.
    max: u32,
    /// The stars set, in halves of a star.
    halves: u32,
    /// The value under the pointer, in halves of a star.
    preview: Option<u32>,
    /// Whether the user can choose half stars.
    half_steps: bool,
    /// Whether the rating only displays.
    read_only: bool,
}

impl Rating {
    /// Creates a rating with no stars set, at the upper left-hand corner of its parent, 36 pixels
    /// high and 30 pixels wide for each star, plus 2.
    ///
    /// # Arguments
    ///
    /// * `max` - How many stars there are, 1 to 100; a number outside that is brought into it.
    ///
    /// # Returns
    ///
    /// The new rating.
    pub fn new(max: u32) -> Self {
        let max = max.clamp(1, MAX_STARS);
        let mut rating = Self {
            core: WidgetCore::new(point(0, 0), size(width_for(max), HEIGHT)),
            max,
            halves: 0,
            preview: None,
            half_steps: false,
            read_only: true,
        };

        rating.set_color(Color::RGBA(0, 0, 0, 0));
        rating.set_read_only(false);
        rating
    }

    /// Sets the stars to start with.
    ///
    /// # Arguments
    ///
    /// * `value` - The stars; see [`Rating::set_value`].
    ///
    /// # Returns
    ///
    /// The rating, for chaining.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.set_value(value);
        self
    }

    /// Sets whether the user can choose half stars.
    ///
    /// # Arguments
    ///
    /// * `half_steps` - `true` to let them; see [`Rating::set_half_steps`].
    ///
    /// # Returns
    ///
    /// The rating, for chaining.
    #[must_use]
    pub fn half_steps(mut self, half_steps: bool) -> Self {
        self.set_half_steps(half_steps);
        self
    }

    /// Sets whether the rating only displays.
    ///
    /// # Arguments
    ///
    /// * `read_only` - `true` to ignore input; see [`Rating::set_read_only`].
    ///
    /// # Returns
    ///
    /// The rating, for chaining.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.set_read_only(read_only);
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
    /// The rating, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Returns the stars set.
    ///
    /// # Returns
    ///
    /// A whole number or a half, from 0 to the number of stars.
    pub fn get_value(&self) -> f64 {
        f64::from(self.halves) / 2.0
    }

    /// Sets the stars, rounded to the nearest half and limited to the number of stars.  A half is
    /// shown even without [half steps](Rating::set_half_steps), as for an average.  A value that
    /// is not finite is ignored.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `value` - The stars.
    pub fn set_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }

        // The cast saturates, so a negative value is 0.
        let halves = ((value * 2.0).round() as u32).min(self.max * 2);

        if halves != self.halves {
            self.halves = halves;
            self.set_invalidated(true);
        }
    }

    /// Returns how many stars there are.
    ///
    /// # Returns
    ///
    /// The number of stars.
    pub fn get_max(&self) -> u32 {
        self.max
    }

    /// Sets how many stars there are, and brings the value down to it.  A rating left at its
    /// default width is resized to fit.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `max` - The number of stars, 1 to 100; a number outside that is brought into it.
    pub fn set_max(&mut self, max: u32) {
        let max = max.clamp(1, MAX_STARS);
        let bounds = self.get_size();

        if bounds.w == width_for(self.max) {
            self.set_size(size(width_for(max), bounds.h));
        }

        self.max = max;
        self.halves = self.halves.min(max * 2);
        self.preview = None;
        self.set_invalidated(true);
    }

    /// Returns whether the user can choose half stars.
    ///
    /// # Returns
    ///
    /// `true` when they can.
    pub fn is_half_steps(&self) -> bool {
        self.half_steps
    }

    /// Sets whether the user can choose half stars, with the pointer on the first half of a star
    /// or with the arrow keys.  The value is not changed.
    ///
    /// # Arguments
    ///
    /// * `half_steps` - `true` to let them.
    pub fn set_half_steps(&mut self, half_steps: bool) {
        self.half_steps = half_steps;
        self.preview = None;
        self.set_invalidated(true);
    }

    /// Returns whether the rating only displays.
    ///
    /// # Returns
    ///
    /// `true` when input is ignored.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Sets whether the rating only displays.  A read-only one takes no keyboard focus, shows no
    /// preview, and ignores the pointer and keys; code can still set its value.
    ///
    /// # Arguments
    ///
    /// * `read_only` - `true` to ignore input.
    pub fn set_read_only(&mut self, read_only: bool) {
        self.read_only = read_only;
        self.preview = None;
        self.core.set_event_mask(if read_only {
            EventMask::NONE
        } else {
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::HOVER
                | EventMask::KEYBOARD
                | EventMask::ENGINE
        });

        let mut behavior = self.behavior();

        behavior.set(Behavior::FOCUSABLE, !read_only);
        self.set_behavior(behavior);
    }

    /// Returns the cell of a star, counted from 0, in the rating's own coordinates.
    fn cell(&self, index: u32) -> Rect {
        let bounds = self.get_size();
        let left = (MARGIN + index * CELL) as i32;
        let x = if self.is_rtl() {
            bounds.w as i32 - left - CELL as i32
        } else {
            left
        };

        Rect::new(x, 0, CELL, bounds.h)
    }

    /// Returns the value, in halves, that a click at a point would set, or `None` off the stars.
    fn halves_at(&self, at: Point) -> Option<u32> {
        let bounds = self.get_size();

        if at.x < 0 || at.y < 0 || at.x >= bounds.w as i32 || at.y >= bounds.h as i32 {
            return None;
        }

        (0..self.max).find_map(|index| {
            let cell = self.cell(index);
            let offset = at.x - cell.x;

            if !(0..CELL as i32).contains(&offset) {
                return None;
            }

            // A star starts at its right side in a right-to-left window.
            let first_half = (offset < CELL as i32 / 2) != self.is_rtl();

            Some(index * 2 + if self.half_steps && first_half { 1 } else { 2 })
        })
    }

    /// Shows the value a click would set, or none.
    fn set_preview(&mut self, preview: Option<u32>) {
        if preview != self.preview {
            self.preview = preview;
            self.set_invalidated(true);
        }
    }

    /// Returns the value one arrow key away, in halves.
    ///
    /// # Arguments
    ///
    /// * `up` - `true` for more, `false` for less.
    fn stepped(&self, up: bool) -> u32 {
        let step = if self.half_steps { 1 } else { 2 };

        if up {
            ((self.halves / step + 1) * step).min(self.max * 2)
        } else {
            self.halves.saturating_sub(1) / step * step
        }
    }

    /// Takes a value the user asked for, and reports a change.
    fn choose(&mut self, halves: u32, ctx: &mut EventCtx) {
        if halves == self.halves {
            return;
        }

        self.halves = halves;
        self.set_invalidated(true);
        ctx.emit(Event::ValueChanged { id: self.get_id() });
        self.report(ctx);
    }

    /// Posts [`RatingChanged`] with the current value.
    fn report(&self, ctx: &mut EventCtx) {
        let changed = RatingChanged {
            id: self.get_id(),
            value: self.get_value(),
        };

        ctx.post(EventTarget::ApplicationOnly, changed);
    }

    /// Handles a key.
    fn key(&mut self, key: Key, ctx: &mut EventCtx) -> Propagation {
        let halves = match key {
            Key::Up => self.stepped(true),
            Key::Down => self.stepped(false),
            Key::Right => self.stepped(!self.is_rtl()),
            Key::Left => self.stepped(self.is_rtl()),
            Key::Home => 0,
            Key::End => self.max * 2,
            _ => return Propagation::Continue,
        };

        // Show what the key did, not what the pointer is resting on.
        self.set_preview(None);
        self.choose(halves, ctx);
        Propagation::Stop
    }

    /// Draws one star.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `cell` - The star's cell.
    /// * `filled` - How much of the star is filled, in halves: 0, 1, or 2.
    /// * `colors` - The fill of a set star, the inside of an empty one, and the outline.
    fn paint_star(&self, p: &mut dyn Painter, cell: Rect, filled: u32, colors: [Color; 3]) {
        let [ink, paper, outline] = colors;
        let center = point(cell.x + CELL as i32 / 2, cell.y + cell.h as i32 / 2);
        let corners = star(center);
        let top = corners.iter().map(|c| c.y).min().unwrap_or(center.y);
        let bottom = corners.iter().map(|c| c.y).max().unwrap_or(center.y);

        for y in top..=bottom {
            for (left, right) in spans(&corners, y) {
                let mut fill = |from: i32, to: i32, color: Color| {
                    if to >= from {
                        p.fill_rect(Rect::new(from, y, (to - from + 1) as u32, 1), color);
                    }
                };

                match filled {
                    0 => fill(left, right, paper),
                    1 if self.is_rtl() => {
                        fill(left, right.min(center.x - 1), paper);
                        fill(left.max(center.x), right, ink);
                    }
                    1 => {
                        fill(left, right.min(center.x), ink);
                        fill(left.max(center.x + 1), right, paper);
                    }
                    _ => fill(left, right, ink),
                }
            }
        }

        for (index, &from) in corners.iter().enumerate() {
            p.line(from, corners[(index + 1) % corners.len()], outline);
        }
    }
}

/// Returns the width of a rating of so many stars.
fn width_for(max: u32) -> u32 {
    max * CELL + MARGIN - 1
}

/// Returns the ten corners of a star, clockwise from its top point.
fn star(center: Point) -> [Point; 10] {
    std::array::from_fn(|index| {
        let radius = if index % 2 == 0 {
            RADIUS
        } else {
            RADIUS * INNER
        };
        let angle = std::f64::consts::PI * (index as f64 / 5.0 - 0.5);

        point(
            center.x + (radius * angle.cos()).round() as i32,
            center.y + (radius * angle.sin()).round() as i32,
        )
    })
}

/// Returns the runs of pixels inside a polygon on one row, as first and last columns.
fn spans(corners: &[Point], y: i32) -> Vec<(i32, i32)> {
    let mut crossings: Vec<f64> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        // Each edge takes its upper end and not its lower one, so a corner counts once.
        .filter(|(a, b)| (a.y <= y) != (b.y <= y))
        .map(|(a, b)| f64::from(a.x) + f64::from((y - a.y) * (b.x - a.x)) / f64::from(b.y - a.y))
        .collect();

    crossings.sort_by(f64::total_cmp);
    crossings
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0].ceil() as i32, pair[1].floor() as i32))
        .filter(|(left, right)| right >= left)
        .collect()
}

impl Widget for Rating {
    /// Returns the rating's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the rating's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the rating, and forgets the preview: the pointer may leave while it
    /// hears nothing.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.preview = None;
        self.set_state(state);
    }

    /// Lists the core properties, `max`, `half_steps`, `value`, and `read_only`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.extend([
            Property::int("max", i64::from(self.max)),
            Property::bool("half_steps", self.half_steps),
            Property::float("value", self.get_value()),
            Property::bool("read_only", self.read_only),
        ]);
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
    /// `true` if the value changed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] if there is no such property or the value is the wrong kind.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "max" => {
                let PropertyValue::Int(number) = *value else {
                    return Err(Error::property(name, "must be a whole number"));
                };
                let max = number.clamp(1, i64::from(MAX_STARS)) as u32;

                track(self, |w| w.set_max(max))
            }
            "value" => {
                let stars = expect_float(name, value)?;

                track(self, |w| w.set_value(stars))
            }
            "half_steps" => {
                let half_steps = expect_bool(name, value)?;

                track(self, |w| w.set_half_steps(half_steps))
            }
            "read_only" => {
                let read_only = expect_bool(name, value)?;

                track(self, |w| w.set_read_only(read_only))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the rating to a screen reader, such as "4 of 5".
    ///
    /// # Returns
    ///
    /// A slider with the value and its range.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Slider)
            .with_value(format!("{} of {}", self.get_value(), self.max))
            .with_numeric(NumericValue {
                value: self.get_value(),
                min: 0.0,
                max: f64::from(self.max),
                step: Some(if self.half_steps { 0.5 } else { 1.0 }),
            });

        info.read_only = self.read_only;

        if !self.read_only {
            info = info.with_actions(AccessActions::FOCUS | AccessActions::SET_VALUE);
        }

        info
    }

    /// Returns where the focus outline goes: around the whole rating.
    ///
    /// # Returns
    ///
    /// The rating's bounds.
    fn focus_rect(&self) -> Option<Rect> {
        let bounds = self.get_size();

        Some(Rect::new(0, 0, bounds.w, bounds.h))
    }

    /// The rating is never drawn inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Draws the stars, filled up to the value previewed or set.  Colors set with
    /// [`Widget::set_style`] override the fill of a set star (`foreground`), the inside of an
    /// empty one (`background`), and the outline (`border_color`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the rating.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let colors = [
            ink,
            appearance.background.unwrap_or(Color::WHITE),
            appearance.border_color.unwrap_or(ink),
        ];
        let bounds = self.get_size();
        let halves = self.preview.unwrap_or(self.halves);

        if self.get_color().a == 0 {
            p.erase_rect(Rect::new(0, 0, bounds.w, bounds.h));
        } else {
            p.fill(self.get_color());
        }

        for index in 0..self.max {
            let filled = halves.saturating_sub(index * 2).min(2);

            self.paint_star(p, self.cell(index), filled, colors);
        }
    }

    /// Previews the value under the pointer, and sets the value by click, key, and screen reader.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the events and gives the rating's window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a click on a star and the keys it handles.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if self.read_only || !self.is_enabled() {
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerMoved { position, .. } => {
                self.set_preview(self.halves_at(local(*position)));
                Propagation::Continue
            }
            Event::PointerExited { id } if *id == self.get_id() => {
                self.set_preview(None);
                Propagation::Continue
            }
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let Some(halves) = self.halves_at(local(*position)) else {
                    return Propagation::Continue;
                };

                self.choose(halves, ctx);
                Propagation::Stop
            }
            Event::KeyPressed { key, modifiers, .. }
                if ctx.phase() == EventPhase::Target
                    && !modifiers.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) =>
            {
                self.key(*key, ctx)
            }
            // The core sets the property and emits `ValueChanged` for a screen reader.
            Event::Engine(EngineEvent::AccessActionPerformed {
                id,
                action: AccessActionKind::SetValue,
            }) if *id == self.get_id() => {
                // Without half steps the user chooses whole stars only.
                if !self.half_steps && self.halves % 2 == 1 {
                    self.halves += 1;
                    self.set_invalidated(true);
                }

                self.report(ctx);
                Propagation::Continue
            }
            _ => Propagation::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_steps_go_to_the_next_whole_or_half_star() {
        let mut rating = Rating::new(5).value(3.5);

        assert_eq!((rating.stepped(true), rating.stepped(false)), (8, 6));
        rating.set_half_steps(true);
        assert_eq!((rating.stepped(true), rating.stepped(false)), (8, 6));
        rating.set_value(5.0);
        assert_eq!((rating.stepped(true), rating.stepped(false)), (10, 9));
        rating.set_value(0.0);
        assert_eq!((rating.stepped(true), rating.stepped(false)), (1, 0));
    }

    #[test]
    fn a_star_has_one_run_of_pixels_at_its_center_and_two_between_its_legs() {
        let corners = star(point(20, 20));

        assert_eq!(corners[0], point(20, 8));
        assert_eq!(spans(&corners, 20).len(), 1);
        assert_eq!(spans(&corners, 29).len(), 2);
    }
}
