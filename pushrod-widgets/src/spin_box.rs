// Spin Box Widget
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

//! # SpinBox
//!
//! A number within a range, adjusted with two small arrows or typed into a field.  It is a
//! composite of a [`TextField`] (the `field` part) and two [`GlyphButton`]s stacked at its right
//! edge (`up` and `down`).
//!
//! * **Arrows:** pressing an arrow changes the value by one `step` at once, then repeats after
//!   400 ms and every 100 ms for as long as it is held (the glyph button's auto-repeat).
//! * **Keyboard:** while the field has the focus, Up and Down move by one step, Page Up and Page
//!   Down by ten.
//! * **Wheel:** scrolling over the spin box moves the value by one step per wheel step.
//! * **Typing:** the field takes any text while it is edited.  When editing finishes (Return, or
//!   the field loses the focus) the text is read as a number and **clamped** to the range; text
//!   that is not a number is put back as the current value.  With
//!   [`SpinBox::accepts_expressions`], a calculation such as `730/2` or `(16+4)*3` is worked out
//!   first, and text that is not a calculation is marked as invalid instead of put back.
//!
//! It emits `ValueChanged { id }` each time the value actually changes; read the new value with
//! [`SpinBox::get_value`].  Changing the value with [`SpinBox::set_value`] emits nothing.  Nothing
//! happens while the spin box is disabled.
//!
//! The parts are ordinary widgets with their own IDs; get them with
//! [`TypedParts::typed_parts`] and restyle them
//! (font, color, text) as any other widget.  The field's text is kept in step with the value, so
//! change the value with the spin box, not the field's text.

use crate::glyph_button::GlyphButton;
use crate::strings;
use crate::text_field::TextField;
use pushrod::cache::WidgetCache;
use pushrod::composite::{Composite, PartList, PartsBuilder, TypedParts};
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Rect, point, size};
use pushrod::input::Key;
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_float, expect_u32, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{VisualState, Widget, WidgetCore, WidgetId};

/// The width of the arrow column at the right edge, in pixels.
pub const ARROW_WIDTH: u32 = 16;

/// The most digits after the decimal point a spin box shows.
pub const MAX_DECIMALS: usize = 9;

/// How many steps Page Up and Page Down move.
const PAGE_STEPS: f64 = 10.0;

/// A spin box's parts, by role.  Get it with [`TypedParts::typed_parts`].
///
/// # Examples
///
/// ```rust
/// use pushrod::cache::WidgetCache;
/// use pushrod::composite::TypedParts;
/// use pushrod::geometry::size;
/// use pushrod::root_widget::RootWidget;
/// use pushrod_widgets::spin_box::SpinBox;
///
/// let mut cache = WidgetCache::new();
/// cache.add(Box::new(RootWidget::new(size(200, 60))));
///
/// let spin = cache.add(Box::new(SpinBox::new(0.0, 50.0).at(10, 10)));
/// let parts = cache.get_as::<SpinBox>(spin).unwrap().typed_parts();
///
/// assert_eq!(cache.part(spin, "field"), Some(parts.field));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SpinBoxParts {
    /// The numeric text field: a [`TextField`].
    pub field: WidgetId,
    /// The arrow that raises the value: a [`GlyphButton`].
    pub up: WidgetId,
    /// The arrow that lowers the value: a [`GlyphButton`].
    pub down: WidgetId,
}

/// What a spin box has been asked to do since the parts were last brought up to date.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Request {
    /// Move the value by this many steps (negative lowers it).
    Steps(f64),
    /// Read the field's text, clamp it, and make it the value.
    Commit,
    /// The field was edited: take the invalid-calculation mark off it.
    Unmark,
}

/// A numeric field with up and down arrows, a range, and a step.
///
/// See the [module documentation](self) for its behavior.
///
/// # Examples
///
/// ```rust
/// use pushrod_widgets::spin_box::SpinBox;
///
/// let mut copies = SpinBox::new(1.0, 50.0).at(80, 20).step(1.0).value(3.0);
///
/// assert_eq!(copies.get_value(), 3.0);
/// assert_eq!(copies.clamp(99.0), 50.0);
///
/// copies.set_value(7.0);
/// assert_eq!(copies.value_text(), "7");
/// ```
#[derive(Debug)]
pub struct SpinBox {
    core: WidgetCore,
    parts: PartList,
    min: f64,
    max: f64,
    value: f64,
    step: f64,
    decimals: usize,
    accepts_expressions: bool,
    /// Whether the field shows the mark for a calculation that could not be used.
    marked: bool,
    requests: Vec<Request>,
    /// Whether the field must be written again from the value (at the start, and after a change
    /// that did not come from the field).
    stale: bool,
}

impl Widget for SpinBox {
    /// Returns the spin box's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the spin box's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the spin box and, before the next frame, its parts.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable the spin box, `false` to disable it.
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
        list.push(Property::int("decimals", self.decimals as i64));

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
    /// property, it is read only, or the value is the wrong kind or out of range.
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
            "decimals" => {
                let n = expect_u32(name, value)?;

                track(self, |w| w.set_decimals(n as usize))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Fills the background (transparent unless set with `set_color`); the parts draw the rest.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the spin box.
    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.style().background.unwrap_or(self.get_color()));
    }

    /// Moves the value for Up, Down, Page Up and Page Down (bubbling up from the field) and for
    /// the wheel.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the spin box.
    /// * `_ctx` - Unused: the change is made, and announced, when the parts are brought up to
    ///   date.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for the keys and wheel movement it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, _ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let steps = match event {
            Event::KeyPressed { key, .. } => match key {
                Key::Up => 1.0,
                Key::Down => -1.0,
                Key::PageUp => PAGE_STEPS,
                Key::PageDown => -PAGE_STEPS,
                _ => return Propagation::Continue,
            },
            Event::Scrolled { delta, .. } if delta.y != 0 => f64::from(delta.y),
            _ => return Propagation::Continue,
        };

        self.ask(Request::Steps(steps));
        Propagation::Stop
    }

    /// Returns the spin box as a composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite(&self) -> Option<&dyn Composite> {
        Some(self)
    }

    /// Returns the spin box as a mutable composite.
    ///
    /// # Returns
    ///
    /// `Some(self)`.
    fn as_composite_mut(&mut self) -> Option<&mut dyn Composite> {
        Some(self)
    }
}

impl Composite for SpinBox {
    /// Creates the field and the two arrows.  The arrows repeat while held.
    ///
    /// # Arguments
    ///
    /// * `parts` - Adds the parts.
    fn build(&mut self, parts: &mut PartsBuilder) {
        parts.add("field", TextField::new());

        for (name, glyph) in [("up", '\u{25B2}'), ("down", '\u{25BC}')] {
            parts.add(name, GlyphButton::new(glyph).activate_on_press());
        }
    }

    /// Returns the spin box's parts.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list(&self) -> &PartList {
        &self.parts
    }

    /// Returns the spin box's parts for modification.
    ///
    /// # Returns
    ///
    /// The [`PartList`].
    fn part_list_mut(&mut self) -> &mut PartList {
        &mut self.parts
    }

    /// Places the field at the left, and the arrows stacked at the right, the upper one over the
    /// lower, sharing a border line.
    ///
    /// # Returns
    ///
    /// Each part and its rectangle.
    fn layout_parts(&self) -> Vec<(WidgetId, Rect)> {
        let bounds = self.get_size();
        let arrows = ARROW_WIDTH.min(bounds.w);
        let half = bounds.h / 2;
        let placements = [
            ("field", Rect::new(0, 0, bounds.w - arrows, bounds.h)),
            (
                "up",
                Rect::new((bounds.w - arrows) as i32, 0, arrows, half + 1),
            ),
            (
                "down",
                Rect::new(
                    (bounds.w - arrows) as i32,
                    half as i32,
                    arrows,
                    bounds.h - half,
                ),
            ),
        ];

        placements
            .into_iter()
            .filter_map(|(name, rect)| self.parts.get(name).map(|id| (id, rect)))
            .collect()
    }

    /// The arrows are at the right edge in a left-to-right layout, and at the left in a
    /// right-to-left one.
    ///
    /// # Returns
    ///
    /// Always `true`.
    fn mirrors_parts(&self) -> bool {
        true
    }

    /// Queues a step for each `Clicked` from an arrow (the first press and every repeat), and a
    /// commit when the field finishes editing.  Nothing happens while disabled.
    ///
    /// # Arguments
    ///
    /// * `part` - The part that emitted the event.
    /// * `event` - The event.
    /// * `_ctx` - Unused: the change is announced when the parts are brought up to date.
    fn handle_part_event(&mut self, part: WidgetId, event: &Event, _ctx: &mut EventCtx) {
        if !self.is_enabled() {
            return;
        }

        match (self.parts.name_of(part), event) {
            (Some("up"), Event::Clicked { .. }) => self.ask(Request::Steps(1.0)),
            (Some("down"), Event::Clicked { .. }) => self.ask(Request::Steps(-1.0)),
            (Some("field"), Event::EditingFinished { .. }) => self.ask(Request::Commit),
            (Some("field"), Event::TextChanged { .. }) if self.marked => self.ask(Request::Unmark),
            _ => {}
        }
    }

    /// Does what was asked since the last time, writes the value into the field when it is out
    /// of date, passes the enabled state on to the parts, and emits `ValueChanged` if the value
    /// changed.
    ///
    /// # Arguments
    ///
    /// * `cache` - The cache holding the parts.
    /// * `ctx` - Emits `ValueChanged`.
    fn sync_parts(&mut self, cache: &mut WidgetCache, ctx: &mut EventCtx) {
        let Some(field) = self.parts.get("field") else {
            return;
        };
        let before = self.value;
        let mut mark = None;

        for request in std::mem::take(&mut self.requests) {
            match request {
                Request::Steps(steps) => {
                    self.value = self.clamp(self.value + steps * self.step);
                    self.stale = true;
                }
                Request::Commit => {
                    let widget = cache.get_as::<TextField>(field);
                    let text = widget.map(TextField::text).unwrap_or_default();
                    let typed = widget.and_then(Self::read).or_else(|| {
                        self.accepts_expressions
                            .then(|| pushrod::expr::evaluate(&text))
                            .flatten()
                    });

                    if let Some(number) = typed {
                        let scale = 10f64.powi(self.decimals as i32);

                        self.value = self.clamp((number * scale).round() / scale);
                    }

                    if self.accepts_expressions && typed.is_none() && !text.trim().is_empty() {
                        // Keep what was typed, so the mark has something to point at.
                        mark = Some(true);
                    } else {
                        // The field shows the value again: clamped, or restored.
                        self.stale = true;
                        mark = Some(false);
                    }
                }
                Request::Unmark => mark = Some(false),
            }
        }

        // Rewriting the field from the value (a step, `set_value`) replaces what was marked.
        if self.stale && self.marked && mark != Some(true) {
            mark = Some(false);
        }

        if let Some(on) = mark {
            self.marked = on;

            let message = on.then(|| strings::text(strings::EXPRESSION_INVALID));

            if let Some(widget) = cache.get_as_mut::<TextField>(field) {
                widget.set_validation_message(message.as_deref());
            }
        }

        if self.stale {
            self.stale = false;

            let text = self.value_text();

            if let Some(widget) = cache.get_as_mut::<TextField>(field) {
                widget.set_text(&text);
                widget.set_invalidated(true);
            }
        }

        let enabled = self.is_enabled();

        for id in self.parts.ids() {
            if let Some(part) = cache.get_mut(id)
                && part.is_enabled() != enabled
            {
                part.set_enabled(enabled);
            }
        }

        if self.value != before {
            self.set_invalidated(true);
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }
    }
}

impl TypedParts for SpinBox {
    type Parts = SpinBoxParts;

    /// Returns the spin box's parts by role.
    ///
    /// # Returns
    ///
    /// The part IDs; before the spin box is added to a `WidgetCache` they are all the spin box's
    /// own ID.
    fn typed_parts(&self) -> SpinBoxParts {
        let find = |name: &str| self.parts.get(name).unwrap_or(self.get_id());

        SpinBoxParts {
            field: find("field"),
            up: find("up"),
            down: find("down"),
        }
    }
}

impl SpinBox {
    /// Creates a spin box from `min` to `max`, 80 by 24 pixels at the upper left-hand corner of
    /// its parent, showing `min`.
    ///
    /// The step is `1` and no decimals are shown.  If `min` is greater than `max` the two are
    /// swapped, and a bound that is not a finite number becomes `0` (`min`) or `100` (`max`).
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    ///
    /// # Returns
    ///
    /// The new `SpinBox`.
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = Self::sanitize(min, max);
        let mut core = WidgetCore::new(point(0, 0), size(80, 24));

        // Keys and the wheel bubble up from the field and the arrows.
        core.set_event_mask(EventMask::KEYBOARD | EventMask::SCROLL);

        Self {
            core,
            parts: PartList::new(),
            min,
            max,
            value: min,
            step: 1.0,
            decimals: 0,
            accepts_expressions: false,
            marked: false,
            requests: Vec::new(),
            stale: true,
        }
    }

    /// Orders and repairs a pair of bounds.
    fn sanitize(min: f64, max: f64) -> (f64, f64) {
        let min = if min.is_finite() { min } else { 0.0 };
        let max = if max.is_finite() { max } else { 100.0 };

        (min.min(max), min.max(max))
    }

    /// Reads a number from a field's text, plain (`5.5`) or with the locale's separators.
    fn read(field: &TextField) -> Option<f64> {
        let text = field.text();

        text.trim()
            .parse::<f64>()
            .ok()
            .or_else(|| field.value_f64())
            .filter(|number| number.is_finite())
    }

    /// Records a request and asks for the parts to be brought up to date.
    fn ask(&mut self, request: Request) {
        self.requests.push(request);
        self.request_arrange_parts();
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
    /// The spin box, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The spin box, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Sets how much an arrow, key press or wheel step changes the value.  `1` is the default.
    ///
    /// # Arguments
    ///
    /// * `step` - The step, in value units; a value that is not a positive, finite number
    ///   becomes `1`.
    ///
    /// # Returns
    ///
    /// The spin box, for chaining.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.set_step(step);
        self
    }

    /// Sets how many digits are shown after the decimal point.
    ///
    /// # Arguments
    ///
    /// * `decimals` - The number of digits, at most [`MAX_DECIMALS`].
    ///
    /// # Returns
    ///
    /// The spin box, for chaining.
    #[must_use]
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.set_decimals(decimals);
        self
    }

    /// Starts the spin box at a value (clamped to the range).
    ///
    /// # Arguments
    ///
    /// * `value` - The starting value.
    ///
    /// # Returns
    ///
    /// The spin box, for chaining.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.value = self.clamp(value);
        self
    }

    /// Returns the current value.
    ///
    /// # Returns
    ///
    /// The value, always within the range.
    pub fn get_value(&self) -> f64 {
        self.value
    }

    /// Sets the value (clamped) and brings the field up to date before the next frame.  Emits no
    /// event.
    ///
    /// # Arguments
    ///
    /// * `value` - The new value.
    pub fn set_value(&mut self, value: f64) {
        self.value = self.clamp(value);
        self.stale = true;
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Returns the range.
    ///
    /// # Returns
    ///
    /// `(min, max)`.
    pub fn range(&self) -> (f64, f64) {
        (self.min, self.max)
    }

    /// Sets the range (see [`SpinBox::new`] for how bad bounds are repaired) and keeps the value
    /// inside it.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The new minimum.
    /// * `max` - The new maximum.
    pub fn set_range(&mut self, min: f64, max: f64) {
        (self.min, self.max) = Self::sanitize(min, max);
        self.set_value(self.value);
    }

    /// Returns the step.
    ///
    /// # Returns
    ///
    /// The amount an arrow press changes the value.
    pub fn get_step(&self) -> f64 {
        self.step
    }

    /// Sets the step (see [`SpinBox::step`]).
    ///
    /// # Arguments
    ///
    /// * `step` - The step, in value units.
    pub fn set_step(&mut self, step: f64) {
        self.step = if step.is_finite() && step > 0.0 {
            step
        } else {
            1.0
        };
    }

    /// Returns how many digits are shown after the decimal point.
    ///
    /// # Returns
    ///
    /// The number of digits.
    pub fn get_decimals(&self) -> usize {
        self.decimals
    }

    /// Sets how many digits are shown after the decimal point (see [`SpinBox::decimals`]).
    ///
    /// # Arguments
    ///
    /// * `decimals` - The number of digits; more than [`MAX_DECIMALS`] counts as that many.
    pub fn set_decimals(&mut self, decimals: usize) {
        self.decimals = decimals.min(MAX_DECIMALS);
        self.stale = true;
        self.set_invalidated(true);
        self.request_arrange_parts();
    }

    /// Lets the field take a calculation.  When editing finishes, text such as `730/2`,
    /// `48+12` or `(16+4)*3` is worked out (see [`pushrod::expr::evaluate`]) and the result is
    /// rounded to the decimals and clamped to the range like a typed number, then shown in the
    /// field.  Text that is not a calculation is marked with an error outline and the message
    /// `Not a valid calculation` instead of being put back; the mark goes away with the next
    /// edit.  It is off by default.
    ///
    /// # Arguments
    ///
    /// * `on` - `true` to accept calculations.
    ///
    /// # Returns
    ///
    /// The spin box, for chaining.
    #[must_use]
    pub fn accepts_expressions(mut self, on: bool) -> Self {
        self.accepts_expressions = on;
        self
    }

    /// Returns the value as the field shows it, with [`SpinBox::get_decimals`] digits after the
    /// decimal point.
    ///
    /// # Returns
    ///
    /// The text.
    pub fn value_text(&self) -> String {
        format!("{:.*}", self.decimals, self.value)
    }

    /// Clamps a value to the range, dropping floating-point noise (`0.30000000000000004` is
    /// `0.3`).
    ///
    /// # Arguments
    ///
    /// * `value` - The value to adjust; not a number counts as the minimum.
    ///
    /// # Returns
    ///
    /// The value within `min..=max`.
    pub fn clamp(&self, value: f64) -> f64 {
        let value = if value.is_nan() { self.min } else { value };
        let value = value.clamp(self.min, self.max);

        ((value * 1e9).round() / 1e9).clamp(self.min, self.max)
    }
}
