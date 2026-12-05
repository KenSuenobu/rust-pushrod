// Rating Widget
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
//! A new widget: a row of stars (drawn as squares) where the user picks a rating.  It is a
//! regular widget in every way that matters to the core: it gets a [`WidgetId`] when added, can
//! take keyboard focus (Tab reaches it), and emits `ValueChanged`, so `engine.on_value_change`
//! callbacks run for it.
//!
//! - A click on a star sets the rating to that star.
//! - Left / Down lowers it by one, Right / Up raises it by one, Home clears it, End fills it.
//!
//! [`WidgetId`]: pushrod::widget::WidgetId

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::{Key, MouseButton};
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_int, read_only, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore};

/// The width and height of one star cell, in pixels.
pub const STAR_SIZE: u32 = 20;

/// The most stars a rating can have.
pub const MAX_STARS: u8 = 20;

/// The color of a filled star.
const FILLED: Color = Color::RGB(232, 170, 20);

/// The outline color of a star, and of the focus ring.
const OUTLINE: Color = Color::RGB(90, 90, 90);

/// A row of stars; the rating is how many are filled.
#[derive(Debug)]
pub struct Rating {
    core: WidgetCore,
    max: u8,
    value: u8,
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

    /// The widget's background does not invert while pressed, so the outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then `max` (read only, set by the
    /// constructor) and `value`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::int("max", i64::from(self.max)));
        list.push(Property::int("value", i64::from(self.value)));
        list
    }

    /// Sets a property by name; `value`, or else a core property.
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
    /// is the wrong kind or out of range.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "value" => {
                let n = u8::try_from(expect_int(name, value)?)
                    .ok()
                    .filter(|n| *n <= self.max)
                    .ok_or_else(|| Error::property(name, "expected 0 to max"))?;

                track(self, |w| w.set_value(n))
            }
            "max" => Err(read_only(name)),
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader as a slider whose value is the rating.
    ///
    /// # Returns
    ///
    /// The widget's role and value ("3 of 5").
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Slider).with_value(format!("{} of {}", self.value, self.max))
    }

    /// Draws one cell per star: filled stars are solid, the rest are outlines.  A focused rating
    /// has a ring around it.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the rating.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());

        for star in 0..self.max {
            let cell = Rect::new(
                i32::from(star) * STAR_SIZE as i32 + 3,
                3,
                STAR_SIZE - 6,
                STAR_SIZE - 6,
            );

            if star < self.value {
                p.fill_rect(cell, FILLED);
            }

            p.rect(cell, OUTLINE);
        }

        if self.state().contains(VisualState::FOCUSED) {
            paint::border(p, self.get_size(), OUTLINE, 1);
        }
    }

    /// Sets the rating from a left click or the arrow, Home and End keys, emitting
    /// `ValueChanged` when it changes.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the rating.
    /// * `ctx` - The context used to emit `ValueChanged`.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the presses and keys the rating handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let target = match event {
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => self.star_at(position.x - ctx.origin().x),
            Event::KeyPressed { key, .. } => match key {
                Key::Left | Key::Down => self.value.saturating_sub(1),
                Key::Right | Key::Up => self.value.saturating_add(1).min(self.max),
                Key::Home => 0,
                Key::End => self.max,
                _ => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        };

        if target != self.value {
            self.set_value(target);
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }

        Propagation::Stop
    }
}

impl Rating {
    /// Creates a rating with `max` stars, none filled, that can take keyboard focus.
    ///
    /// It is `max` star cells wide and one high, at the upper left-hand corner of its parent.
    /// `max` is clamped to `1..=`[`MAX_STARS`].
    ///
    /// ```rust
    /// use acme_widgets::Rating;
    /// use pushrod::widget::Widget;
    ///
    /// let stars = Rating::new(5);
    ///
    /// assert_eq!(stars.get_size().w, 100);
    /// assert_eq!(stars.value(), 0);
    /// ```
    ///
    /// # Arguments
    ///
    /// * `max` - The number of stars.
    ///
    /// # Returns
    ///
    /// The new `Rating`.
    pub fn new(max: u8) -> Self {
        let max = max.clamp(1, MAX_STARS);
        let mut core = WidgetCore::new(point(0, 0), size(u32::from(max) * STAR_SIZE, STAR_SIZE));

        // Presses pick a star and keys step the rating; the widget gets no other events.
        core.set_event_mask(EventMask::POINTER_BUTTONS | EventMask::KEYBOARD);

        let mut rating = Self {
            core,
            max,
            value: 0,
        };

        rating.set_behavior(Behavior::FOCUSABLE);
        rating
    }

    /// Returns the number of stars.
    ///
    /// # Returns
    ///
    /// The star count, `1..=`[`MAX_STARS`].
    pub fn max(&self) -> u8 {
        self.max
    }

    /// Returns the rating.
    ///
    /// # Returns
    ///
    /// How many stars are filled, `0..=max`.
    pub fn value(&self) -> u8 {
        self.value
    }

    /// Sets the rating without emitting `ValueChanged`, and invalidates the widget if it
    /// changed.  A value above `max` is clamped to `max`.
    ///
    /// # Arguments
    ///
    /// * `value` - How many stars to fill.
    pub fn set_value(&mut self, value: u8) {
        let value = value.min(self.max);

        if value != self.value {
            self.value = value;
            self.set_invalidated(true);
        }
    }

    /// Returns the rating that a click at `x` picks.
    ///
    /// # Arguments
    ///
    /// * `x` - The horizontal position, in widget coordinates.
    ///
    /// # Returns
    ///
    /// The number of the star under `x` (the first star is 1), clamped to `1..=max`.
    fn star_at(&self, x: i32) -> u8 {
        let star = (x.max(0) as u32 / STAR_SIZE).min(u32::from(self.max) - 1);

        u8::try_from(star + 1).unwrap_or(self.max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_is_clamped() {
        assert_eq!(Rating::new(0).max(), 1);
        assert_eq!(Rating::new(200).max(), MAX_STARS);
    }

    #[test]
    fn a_click_picks_the_star_under_it() {
        let stars = Rating::new(5);

        assert_eq!(stars.star_at(-4), 1);
        assert_eq!(stars.star_at(0), 1);
        assert_eq!(stars.star_at(19), 1);
        assert_eq!(stars.star_at(20), 2);
        assert_eq!(stars.star_at(99), 5);
        assert_eq!(stars.star_at(500), 5);
    }

    #[test]
    fn values_are_clamped_and_max_is_read_only() {
        let mut stars = Rating::new(5);

        stars.set_value(9);
        assert_eq!(stars.value(), 5);
        assert!(stars.set_property("value", &PropertyValue::Int(6)).is_err());
        assert!(stars.set_property("max", &PropertyValue::Int(3)).is_err());
        assert!(stars.set_property("value", &PropertyValue::Int(1)).unwrap());
        assert_eq!(stars.value(), 1);
    }
}
