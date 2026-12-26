// Stepper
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

//! # Stepper
//!
//! A [`Stepper`] is a pair of small up and down arrows that step a value, to put next to whatever
//! shows that value: a field, a page number, a display of your own.  When the number and its
//! arrows belong in one control, use the standard `SpinBox` instead.
//!
//! ```text
//!           ┌───────┐ ┌─┐
//!   Level:  │   4   │ │▲│
//!           │       │ ├─┤
//!           └───────┘ │▼│
//!                     └─┘
//! ```
//!
//! The arrows are two [`GlyphButton`] parts, named `"up"` and `"down"`.  An arrow is disabled
//! while the value is at its limit, unless the stepper [wraps](Stepper::wraps).  A stepper with
//! the keyboard focus draws a dotted outline on both arrows.
//!
//! # Mouse and keyboard
//!
//! | Input | What it does |
//! |---|---|
//! | Click an arrow | steps once |
//! | Hold an arrow | steps, then repeats after 400 ms and every 100 ms |
//! | Up / Down | steps up / down |
//! | Page Up / Page Down | steps ten times up / down |
//! | Mouse wheel | steps up or down |
//!
//! # Buddies
//!
//! [`StepperBuddies::buddy`] keeps another widget in step with the stepper, both ways, through
//! property bindings.
//!
//! # Events
//!
//! Every step the user makes, repeats included, emits the engine's `ValueChanged`.  Register for
//! it with `Engine::on_value_change` and read the value with [`Stepper::get_value`].  Changing the
//! value from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::stepper::{Stepper, StepperBuddies};
//! use pushrod_widgets::text_field::TextField;
//!
//! let mut engine: Engine<f64> = Engine::new(size(320, 100), 30);
//! let field = engine.add_widget(TextField::new().at(64, 13).size(40, 26));
//! let level = engine.add_widget(Stepper::new(0.0, 10.0).value(4.0).at(108, 13));
//!
//! engine.buddy(level, field);
//! engine.on_value_change(level, move |shown, ui| {
//!     if let Some(stepper) = ui.get::<Stepper>(level) {
//!         *shown = stepper.get_value();
//!     }
//! });
//!
//! assert_eq!(engine.widgets().get_as::<TextField>(field).unwrap().text(), "4");
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, NumericValue, Role};
use pushrod::binding::BindingId;
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder};
use pushrod::engine::{Engine, Ui};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventKind, EventMask, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::Key;
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{Behavior, VisualState, Widget, WidgetCore, WidgetId};
use pushrod_widgets::glyph_button::GlyphButton;

/// The width of a new stepper, as in the mockup.
const WIDTH: u32 = 14;

/// The height of a new stepper: two 14 pixel arrows that share a border line.
const HEIGHT: u32 = 27;

/// How many steps Page Up and Page Down move.
const PAGE_STEPS: i32 = 10;

/// The parts that are the arrows, with the direction each one steps in and its glyph.
const ARROWS: [(&str, i32, char); 2] = [("up", 1, '\u{25B2}'), ("down", -1, '\u{25BC}')];

/// What a stepped value is rounded to, so that steps such as 0.1 don't drift.
const PRECISION: f64 = 1e9;

/// The events a stepper emits, for the registry.
pub(crate) const STEPPER_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ValueChanged",
    "The user stepped the value, once for each repeat too.",
    EventKind::ValueChanged,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_value_change")];

/// Up and down arrows that step a value.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::stepper::Stepper;
///
/// let hour = Stepper::new(0.0, 23.0).value(9.0).wraps(true);
///
/// assert_eq!(hour.get_value(), 9.0);
/// ```
#[derive(Debug)]
pub struct Stepper {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The two arrows.
    parts: PartList,
    /// The smallest value.
    min: f64,
    /// The largest value.
    max: f64,
    /// How far one step goes.
    step: f64,
    /// The value, from `min` to `max`.
    value: f64,
    /// Whether stepping past one end goes to the other.
    wraps: bool,
    /// The steps the user asked for since the parts were last brought up to date.
    requests: Vec<i32>,
}

impl Stepper {
    /// Creates a stepper from `min` to `max` at `min`, 14 by 27 pixels at the upper left-hand
    /// corner of its parent.  The step is 1 and it does not wrap.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.  A value that is not finite becomes 0.
    /// * `max` - The largest value.  A value that is not finite becomes 100.  If it is less than
    ///   `min`, the two are swapped.
    ///
    /// # Returns
    ///
    /// The new stepper.
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = Self::sanitize(min, max);
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        // The wheel bubbles up from the arrows.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::SCROLL | EventMask::FOCUS);

        let mut stepper = Self {
            core,
            parts: PartList::new(),
            min,
            max,
            step: 1.0,
            value: min,
            wraps: false,
            requests: Vec::new(),
        };

        stepper.set_behavior(Behavior::FOCUSABLE);
        stepper
    }

    /// Sets how far one step goes.
    ///
    /// # Arguments
    ///
    /// * `step` - The step; see [`Stepper::set_step`].
    ///
    /// # Returns
    ///
    /// The stepper, for chaining.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.set_step(step);
        self
    }

    /// Sets the starting value.
    ///
    /// # Arguments
    ///
    /// * `value` - The value; see [`Stepper::set_value`].
    ///
    /// # Returns
    ///
    /// The stepper, for chaining.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.set_value(value);
        self
    }

    /// Sets whether stepping past one end of the range goes to the other, as for hours or
    /// compass headings.  A step that would pass an end stops at it first.
    ///
    /// # Arguments
    ///
    /// * `wraps` - `true` to wrap.
    ///
    /// # Returns
    ///
    /// The stepper, for chaining.
    #[must_use]
    pub fn wraps(mut self, wraps: bool) -> Self {
        self.set_wraps(wraps);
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
    /// The stepper, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The arrows share them.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The stepper, for chaining.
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

    /// Sets the value, limited to the range.  A value that is not finite is ignored.  Emits no
    /// event.
    ///
    /// # Arguments
    ///
    /// * `value` - The new value.
    pub fn set_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }

        let value = value.clamp(self.min, self.max);

        if value != self.value {
            self.value = value;
            self.changed();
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

    /// Sets the range, and limits the value to it.  The bounds are repaired as by
    /// [`Stepper::new`].  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    pub fn set_range(&mut self, min: f64, max: f64) {
        (self.min, self.max) = Self::sanitize(min, max);
        self.value = self.value.clamp(self.min, self.max);
        self.changed();
    }

    /// Returns how far one step goes.
    ///
    /// # Returns
    ///
    /// The step, above zero.
    pub fn get_step(&self) -> f64 {
        self.step
    }

    /// Sets how far one step goes.  The sign is dropped; zero, or a value that is not finite,
    /// is ignored.
    ///
    /// # Arguments
    ///
    /// * `step` - The step.
    pub fn set_step(&mut self, step: f64) {
        if step.is_finite() && step != 0.0 {
            self.step = step.abs();
        }
    }

    /// Returns whether stepping past one end of the range goes to the other.
    ///
    /// # Returns
    ///
    /// `true` if it wraps.
    pub fn get_wraps(&self) -> bool {
        self.wraps
    }

    /// Sets whether stepping past one end of the range goes to the other; see
    /// [`Stepper::wraps`].
    ///
    /// # Arguments
    ///
    /// * `wraps` - `true` to wrap.
    pub fn set_wraps(&mut self, wraps: bool) {
        if self.wraps != wraps {
            self.wraps = wraps;
            self.changed();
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

    /// Returns the value one step away.
    ///
    /// # Arguments
    ///
    /// * `direction` - `1` to step up, `-1` to step down.
    ///
    /// # Returns
    ///
    /// The new value: the far end when wrapping from an end, and otherwise within the range.
    fn stepped(&self, direction: i32) -> f64 {
        if self.wraps {
            if direction > 0 && self.value >= self.max {
                return self.min;
            }
            if direction < 0 && self.value <= self.min {
                return self.max;
            }
        }

        let value = self.value + f64::from(direction) * self.step;
        let rounded = (value * PRECISION).round() / PRECISION;
        // A value too large to scale is left as it is.
        let value = if rounded.is_finite() { rounded } else { value };

        value.clamp(self.min, self.max)
    }

    /// Returns whether an arrow can do nothing: at its end of a range that doesn't wrap, or
    /// with a range of one value.
    ///
    /// # Arguments
    ///
    /// * `direction` - `1` for the up arrow, `-1` for the down arrow.
    ///
    /// # Returns
    ///
    /// `true` if the arrow is to be disabled.
    fn at_limit(&self, direction: i32) -> bool {
        let at_end = if direction > 0 {
            self.value >= self.max
        } else {
            self.value <= self.min
        };

        self.min == self.max || (!self.wraps && at_end)
    }

    /// Repaints and brings the arrows up to date before the next frame.
    fn changed(&mut self) {
        self.request_arrange_parts();
        self.set_invalidated(true);
    }

    /// Asks for steps, made when the parts are next brought up to date.
    ///
    /// # Arguments
    ///
    /// * `steps` - How many; negative steps down.
    fn ask(&mut self, steps: i32) {
        self.requests.push(steps);
        self.request_arrange_parts();
    }
}

impl Widget for Stepper {
    /// Returns the stepper's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the stepper's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the stepper and, before the next frame, its arrows.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the stepper, `false` to disable it.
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

        list.push(Property::float("min", self.min));
        list.push(Property::float("max", self.max));
        list.push(Property::float("step", self.step));
        list.push(Property::float("value", self.value));
        list.push(Property::bool("wraps", self.wraps));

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
            "wraps" => {
                let wraps = expect_bool(name, value)?;

                track(self, |w| w.set_wraps(wraps))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A numeric control with the value and range.
    fn accessibility(&self) -> AccessInfo {
        AccessInfo::of(self, Role::Slider)
            .with_numeric(NumericValue {
                value: self.value,
                min: self.min,
                max: self.max,
                step: Some(self.step),
            })
            .with_actions(AccessActions::FOCUS | AccessActions::SET_VALUE)
    }

    /// Fills the background (transparent unless set with `set_color`); the arrows draw the rest.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the stepper.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
    }

    /// Steps for Up, Down, Page Up, Page Down, and the wheel, and has the arrows follow the
    /// focus outline.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the stepper.
    /// * `_ctx` - Unused: the change is made, and announced, when the parts are brought up to
    ///   date.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys and wheel movement it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        // The arrows cover the stepper, so they show its focus.  Tab brings the outline back
        // without moving the focus when the stepper is the only stop.
        if matches!(
            event,
            Event::FocusGained { .. } | Event::FocusLost { .. } | Event::KeyPressed { .. }
        ) {
            self.request_arrange_parts();
        }

        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let steps = match event {
            Event::KeyPressed { key, .. } => match key {
                Key::Up => 1,
                Key::Down => -1,
                Key::PageUp => PAGE_STEPS,
                Key::PageDown => -PAGE_STEPS,
                _ => return Propagation::Continue,
            },
            Event::Scrolled { delta, .. } if delta.y != 0 => delta.y.clamp(-PAGE_STEPS, PAGE_STEPS),
            _ => return Propagation::Continue,
        };

        self.ask(steps);
        Propagation::Stop
    }

    /// Returns the stepper as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the stepper as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for Stepper {
    /// Creates the two arrows, which repeat while held.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        for (name, _, glyph) in ARROWS {
            parts.add(name, GlyphButton::new(glyph).activate_on_press());
        }
    }

    /// Returns the stepper's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the stepper's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Stacks the arrows, the upper one over the lower, sharing a border line.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let half = bounds.h / 2;
        let placements = [
            ("up", Rect::new(0, 0, bounds.w, half + 1)),
            ("down", Rect::new(0, half as i32, bounds.w, bounds.h - half)),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// Queues a step for each `Clicked` from an arrow: the first press and every repeat.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the change is announced when the parts are brought up to date.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !self.is_enabled() || !matches!(event, Event::Clicked { .. }) {
            return;
        }

        let name = self.parts.name_of(part);

        if let Some(&(_, direction, _)) = ARROWS.iter().find(|(arrow, ..)| name == Some(arrow)) {
            self.ask(direction);
        }
    }

    /// Makes the steps asked for, disables the arrows that can do nothing, shows the stepper's
    /// focus on the arrows, and emits `ValueChanged` if the value changed.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let before = self.value;

        for steps in std::mem::take(&mut self.requests) {
            for _ in 0..steps.unsigned_abs() {
                self.value = self.stepped(steps.signum());
            }
        }

        for (name, direction, _) in ARROWS {
            let enabled = self.is_enabled() && !self.at_limit(direction);

            if let Some(arrow) = self.parts.get(name).and_then(|id| cache.get_mut(id))
                && arrow.is_enabled() != enabled
            {
                arrow.set_enabled(enabled);

                // An arrow held until it reaches its limit would otherwise stay inverted.
                if !enabled {
                    let mut state = arrow.state();

                    state.remove(VisualState::PRESSED);
                    arrow.set_state(state);
                }

                arrow.set_invalidated(true);
            }
        }

        // The arrows paint over the stepper's own outline, so each one draws it.
        let focus = VisualState::FOCUSED | VisualState::FOCUS_HIDDEN;
        let shown = self.state() & focus;

        for (name, ..) in ARROWS {
            if let Some(arrow) = self.parts.get(name).and_then(|id| cache.get_mut(id)) {
                let mut state = arrow.state();

                state.remove(focus);
                state.insert(shown);
                arrow.set_state(state);
            }
        }

        if self.value != before {
            self.set_invalidated(true);
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }
    }
}

/// Keeps another widget's value in step with a [`Stepper`].  Implemented for [`Engine`], and for
/// the [`Ui`] handle that callbacks get.
pub trait StepperBuddies {
    /// Makes `widget` a buddy of a stepper, with a two-way property binding between them: the
    /// buddy shows the stepper's value at once and after each step, and the stepper follows what
    /// the user does to the buddy.
    ///
    /// A buddy with a numeric `value` property, such as a slider, shares that value.  A buddy
    /// without one, such as a text field or a label, shows the number as its `text`; text that
    /// is not a number leaves the stepper as it is.
    ///
    /// As with any binding, a value set by calling a setter from code is not seen: set the
    /// property by name instead, with `set_widget_property`.
    ///
    /// # Arguments
    ///
    /// * `stepper` - The stepper.
    /// * `widget` - The buddy.
    ///
    /// # Returns
    ///
    /// The binding, to end it with `unbind`.
    fn buddy(&mut self, stepper: WidgetId, widget: WidgetId) -> BindingId;
}

/// How a buddy holds the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// A fractional `value`.
    Float,
    /// A whole `value`.
    Int,
    /// `text`.
    Text,
}

impl Holds {
    /// Looks at a buddy's properties.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `id` - The buddy.
    ///
    /// # Returns
    ///
    /// How it holds the number.  A widget with neither property counts as `Float`, so the
    /// binding reports the missing `value`.
    fn of(widgets: &WidgetCache, id: WidgetId) -> Self {
        let properties = widgets.get(id).map(Widget::properties).unwrap_or_default();
        let find = |name: &str| properties.iter().find(|p| p.name == name);

        match find("value").map(|p| &p.value) {
            Some(PropertyValue::Int(_)) => Self::Int,
            Some(_) => Self::Float,
            None if find("text").is_some() => Self::Text,
            None => Self::Float,
        }
    }

    /// Returns the name of the buddy's property.
    ///
    /// # Returns
    ///
    /// `"value"` or `"text"`.
    fn property(self) -> &'static str {
        match self {
            Self::Float | Self::Int => "value",
            Self::Text => "text",
        }
    }

    /// Converts the stepper's value for the buddy.
    ///
    /// # Arguments
    ///
    /// * `value` - The stepper's `value` property.
    ///
    /// # Returns
    ///
    /// The buddy's value, or `None` if `value` is not a number.
    fn write(self, value: &PropertyValue) -> Option<PropertyValue> {
        let PropertyValue::Float(number) = *value else {
            return None;
        };

        Some(match self {
            Self::Float => PropertyValue::Float(number),
            Self::Int => PropertyValue::Int(number.round() as i64),
            // Adding zero turns -0 into 0.
            Self::Text => PropertyValue::Text((number + 0.0).to_string()),
        })
    }

    /// Converts the buddy's value for the stepper.
    ///
    /// # Arguments
    ///
    /// * `value` - The buddy's property.
    ///
    /// # Returns
    ///
    /// The stepper's value, or `None` for text that is not a finite number.
    fn read(value: &PropertyValue) -> Option<PropertyValue> {
        let number = match value {
            PropertyValue::Float(number) => *number,
            PropertyValue::Int(number) => *number as f64,
            PropertyValue::Text(text) => text.trim().parse().ok()?,
            _ => return None,
        };

        number.is_finite().then_some(PropertyValue::Float(number))
    }
}

impl<S: 'static> StepperBuddies for Engine<S> {
    /// See [`StepperBuddies::buddy`].
    ///
    /// # Arguments
    ///
    /// * `stepper` - The stepper.
    /// * `widget` - The buddy.
    ///
    /// # Returns
    ///
    /// The binding.
    fn buddy(&mut self, stepper: WidgetId, widget: WidgetId) -> BindingId {
        let holds = Holds::of(self.widgets(), widget);

        self.bind(stepper, "value", widget, holds.property())
            .transform(move |value| holds.write(value))
            .transform_back(Holds::read)
            .build()
    }
}

impl<S: 'static> StepperBuddies for Ui<'_, S> {
    /// See [`StepperBuddies::buddy`].
    ///
    /// # Arguments
    ///
    /// * `stepper` - The stepper.
    /// * `widget` - The buddy.
    ///
    /// # Returns
    ///
    /// The binding.
    fn buddy(&mut self, stepper: WidgetId, widget: WidgetId) -> BindingId {
        let holds = Holds::of(self.widgets(), widget);

        self.bind(stepper, "value", widget, holds.property())
            .transform(move |value| holds.write(value))
            .transform_back(Holds::read)
            .build()
    }
}
