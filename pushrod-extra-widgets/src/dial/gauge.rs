// Gauge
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

//! The read-only style of the dial: the [`Gauge`].

use std::time::Duration;

use pushrod::accessibility::{AccessInfo, NumericValue, Role};
use pushrod::color::Color;
use pushrod::error::Result;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::font::Font;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, expect_int, expect_text,
    set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Behavior, Invalidation, VisualState, Widget, WidgetCore};

use super::{DARK, SWEEP, fill_disc, number, polar};

/// The width and height of a new gauge, as in the mockup.
const SIDE: u32 = 172;

/// The space between the face and the edge of the gauge.
const MARGIN: i32 = 4;

/// The largest face drawn, which keeps the work of painting a huge gauge bounded.
const MAX_RADIUS: i32 = 2048;

/// The labelled intervals of a new gauge's scale.
const TICKS: u32 = 5;

/// The most labelled intervals a scale has.
const MAX_TICKS: u32 = 20;

/// How many minor intervals each labelled interval is divided into.
const MINOR: u32 = 5;

/// The space between the rim and the ranges and tick marks.
const INSET: i32 = 3;

/// The length of a labelled tick mark.
const MAJOR_LENGTH: i32 = 10;

/// The length of a tick mark between labels.
const MINOR_LENGTH: i32 = 5;

/// How far inside the rim the tick labels are centered.
const LABEL_INSET: i32 = 23;

/// How far the needle stops short of the rim.
const NEEDLE_INSET: i32 = 32;

/// The radius of the hub the needle turns on.
const HUB: i32 = 5;

/// The smallest face with room for tick labels and the label.
const LABELLED_RADIUS: i32 = 50;

/// The smallest face with room for the value as text.
const VALUE_RADIUS: i32 = 30;

/// The size of the tick labels, in points.
const TICK_FONT: u16 = 10;

/// The size of the label, in points.
const LABEL_FONT: u16 = 11;

/// The size of the value, in points.
const VALUE_FONT: u16 = 13;

/// The thickness of the normal range.  Each worse range is thicker, so that the ranges read
/// without color.
const NORMAL_WIDTH: i32 = 4;

/// The thickness of the warning range.
const WARNING_WIDTH: i32 = 7;

/// The thickness of the danger range.
const DANGER_WIDTH: i32 = 10;

/// The color of the normal range.
const GREEN: Color = Color::RGBA(46, 140, 70, 255);

/// The color of the warning range.
const AMBER: Color = Color::RGBA(214, 150, 0, 255);

/// The color of the danger range.
const RED: Color = Color::RGBA(200, 40, 40, 255);

/// The time, in seconds, in which a smoothed needle covers about two thirds of what is left.
const GLIDE: f64 = 0.12;

/// The most time one tick moves a smoothed needle by, so that a long pause between frames
/// doesn't make it jump.
const MAX_STEP: Duration = Duration::from_millis(50);

/// The part of the range within which a smoothed needle has arrived.
const SETTLED: f64 = 0.002;

/// Which range a value is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    /// Not past a threshold.
    Normal,
    /// Past the warning value.
    Warning,
    /// Past the danger value.
    Danger,
}

impl Zone {
    /// Returns the thickness and color of the range.
    fn band(self) -> (i32, Color) {
        match self {
            Zone::Normal => (NORMAL_WIDTH, GREEN),
            Zone::Warning => (WARNING_WIDTH, AMBER),
            Zone::Danger => (DANGER_WIDTH, RED),
        }
    }
}

/// An analog gauge: a read-only dial with a labelled scale, colored ranges, a needle, and the
/// value as text.  Use it to show a measurement on a dashboard or instrument panel; to let the
/// user set a value, use a [`Dial`](super::Dial).
///
/// The scale runs three quarters of a circle, clockwise from the lower left.  With a
/// [warning](Gauge::warning) or [danger](Gauge::danger) value, the scale is banded: thin and
/// green up to the warning value, thicker and amber past it, and thickest and red past the
/// danger value.  Both are upper thresholds: a value is past them when it is higher.
///
/// It takes no input or focus and emits no events.  A screen reader hears its label, value,
/// range, and whether the value is past a threshold, and is told of a new value without the
/// focus moving.
///
/// With [smoothing](Gauge::smoothing), the needle glides to a new value instead of jumping.  It
/// glides on animation ticks, so ask for one after each [`set_value`](Gauge::set_value), with
/// `ui.widgets().request_animation(id)` in a callback or `engine.widgets().request_animation(id)`
/// outside one.  With reduced motion on, the needle jumps.
///
/// # Examples
///
/// ```rust
/// use pushrod::engine::Engine;
/// use pushrod::geometry::size;
/// use pushrod_extra_widgets::dial::Gauge;
///
/// let mut engine: Engine<()> = Engine::new(size(200, 200), 30);
/// let speed = engine.add_widget(
///     Gauge::new(0.0, 100.0)
///         .warning(70.0)
///         .danger(90.0)
///         .label("Speed")
///         .unit("km/h")
///         .smoothing(true)
///         .at(10, 10),
/// );
///
/// if let Some(gauge) = engine.widgets().get_as_mut::<Gauge>(speed) {
///     gauge.set_value(80.0);
/// }
///
/// engine.widgets().request_animation(speed);
/// assert_eq!(engine.widgets().get_as::<Gauge>(speed).unwrap().get_value(), 80.0);
/// ```
#[derive(Debug)]
pub struct Gauge {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The smallest value.
    min: f64,
    /// The largest value.
    max: f64,
    /// The value, within the range.
    value: f64,
    /// Where the needle points, which lags behind the value while it glides.
    needle: f64,
    /// The value past which the scale is in the warning range.
    warning: Option<f64>,
    /// The value past which the scale is in the danger range.
    danger: Option<f64>,
    /// How many labelled intervals the scale has.
    ticks: u32,
    /// What is measured; empty for none.
    label: String,
    /// The unit written after the value; empty for none.
    unit: String,
    /// Whether the needle glides to a new value.
    smoothing: bool,
}

impl Gauge {
    /// Creates a gauge from `min` to `max` at `min`, 172 pixels square at the upper left-hand
    /// corner of its parent.  It has five labelled intervals and no ranges, label, unit, or
    /// smoothing.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.  A value that is not finite becomes 0.
    /// * `max` - The largest value.  A value that is not finite becomes 100.  If it is less than
    ///   `min`, the two are swapped.
    ///
    /// # Returns
    ///
    /// The new gauge.
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = super::Dial::sanitize(min, max);
        let mut core = WidgetCore::new(point(0, 0), size(SIDE, SIDE));

        // It is read-only, so it hears nothing unless its needle glides.
        core.set_event_mask(EventMask::NONE);

        Self {
            core,
            min,
            max,
            value: min,
            needle: min,
            warning: None,
            danger: None,
            ticks: TICKS,
            label: String::new(),
            unit: String::new(),
            smoothing: false,
        }
    }

    /// Sets the starting value, with the needle already on it.
    ///
    /// # Arguments
    ///
    /// * `value` - The value; see [`Gauge::set_value`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.set_value(value);
        self.needle = self.value;
        self
    }

    /// Sets the value past which the scale turns into the warning range.
    ///
    /// # Arguments
    ///
    /// * `warning` - The threshold; see [`Gauge::set_warning`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn warning(mut self, warning: f64) -> Self {
        self.set_warning(Some(warning));
        self
    }

    /// Sets the value past which the scale turns into the danger range.
    ///
    /// # Arguments
    ///
    /// * `danger` - The threshold; see [`Gauge::set_danger`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn danger(mut self, danger: f64) -> Self {
        self.set_danger(Some(danger));
        self
    }

    /// Sets how many labelled intervals the scale has.
    ///
    /// # Arguments
    ///
    /// * `ticks` - How many; see [`Gauge::set_ticks`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn ticks(mut self, ticks: u32) -> Self {
        self.set_ticks(ticks);
        self
    }

    /// Sets what the gauge measures, such as "Speed".
    ///
    /// # Arguments
    ///
    /// * `label` - The label; see [`Gauge::set_label`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn label(mut self, label: &str) -> Self {
        self.set_label(label);
        self
    }

    /// Sets the unit written after the value, such as "km/h".
    ///
    /// # Arguments
    ///
    /// * `unit` - The unit; see [`Gauge::set_unit`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn unit(mut self, unit: &str) -> Self {
        self.set_unit(unit);
        self
    }

    /// Sets whether the needle glides to a new value.
    ///
    /// # Arguments
    ///
    /// * `smoothing` - `true` to glide; see [`Gauge::set_smoothing`].
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn smoothing(mut self, smoothing: bool) -> Self {
        self.set_smoothing(smoothing);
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
    /// The gauge, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The face grows or shrinks to fit; a small one leaves out the
    /// tick labels and the label, and a smaller one the value text too.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The gauge, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the value shown.
    ///
    /// # Returns
    ///
    /// The value, within the range, whether or not a gliding needle has reached it.
    pub fn get_value(&self) -> f64 {
        self.value
    }

    /// Shows a value, limited to the range.  A value that is not finite is ignored.  With
    /// [smoothing](Gauge::smoothing), request an animation tick afterwards to move the needle;
    /// a hidden or disabled gauge gets no ticks, so its needle jumps.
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

            if !self.smoothing || self.is_hidden() || !self.is_enabled() {
                self.needle = value;
            }

            self.set_invalidated(true);
        }
    }

    /// Returns the range of the scale.
    ///
    /// # Returns
    ///
    /// The smallest and largest values.
    pub fn range(&self) -> (f64, f64) {
        (self.min, self.max)
    }

    /// Sets the range of the scale, and brings the value into it.  The bounds are repaired as by
    /// [`Gauge::new`].  The thresholds are kept as they are.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    pub fn set_range(&mut self, min: f64, max: f64) {
        (self.min, self.max) = super::Dial::sanitize(min, max);
        self.value = self.value.clamp(self.min, self.max);
        self.needle = self.needle.clamp(self.min, self.max);
        self.set_invalidated(true);
    }

    /// Returns the warning threshold.
    ///
    /// # Returns
    ///
    /// The threshold, or `None` when there is none.
    pub fn get_warning(&self) -> Option<f64> {
        self.warning
    }

    /// Sets the value past which the scale is in the warning range.  `None`, or a value that is
    /// not finite, removes it.
    ///
    /// # Arguments
    ///
    /// * `warning` - The threshold.
    pub fn set_warning(&mut self, warning: Option<f64>) {
        self.warning = warning.filter(|w| w.is_finite());
        self.set_invalidated(true);
    }

    /// Returns the danger threshold.
    ///
    /// # Returns
    ///
    /// The threshold, or `None` when there is none.
    pub fn get_danger(&self) -> Option<f64> {
        self.danger
    }

    /// Sets the value past which the scale is in the danger range.  `None`, or a value that is
    /// not finite, removes it.
    ///
    /// # Arguments
    ///
    /// * `danger` - The threshold.
    pub fn set_danger(&mut self, danger: Option<f64>) {
        self.danger = danger.filter(|d| d.is_finite());
        self.set_invalidated(true);
    }

    /// Returns how many labelled intervals the scale has.
    ///
    /// # Returns
    ///
    /// The count; 0 for no tick marks.
    pub fn get_ticks(&self) -> u32 {
        self.ticks
    }

    /// Divides the scale into this many labelled intervals, each with five minor ones.
    ///
    /// # Arguments
    ///
    /// * `ticks` - How many, at most 20; 0 draws no tick marks or tick labels.
    pub fn set_ticks(&mut self, ticks: u32) {
        self.ticks = ticks.min(MAX_TICKS);
        self.set_invalidated(true);
    }

    /// Returns what the gauge measures.
    ///
    /// # Returns
    ///
    /// The label; empty for none.
    pub fn get_label(&self) -> &str {
        &self.label
    }

    /// Sets what the gauge measures, written on its face and read by a screen reader as its
    /// name.
    ///
    /// # Arguments
    ///
    /// * `label` - The label; empty for none.
    pub fn set_label(&mut self, label: &str) {
        self.label = label.to_string();
        self.set_invalidated(true);
    }

    /// Returns the unit written after the value.
    ///
    /// # Returns
    ///
    /// The unit; empty for none.
    pub fn get_unit(&self) -> &str {
        &self.unit
    }

    /// Sets the unit written after the value.
    ///
    /// # Arguments
    ///
    /// * `unit` - The unit; empty for none.
    pub fn set_unit(&mut self, unit: &str) {
        self.unit = unit.to_string();
        self.set_invalidated(true);
    }

    /// Returns whether the needle glides to a new value.
    ///
    /// # Returns
    ///
    /// `true` when it does.
    pub fn is_smoothing(&self) -> bool {
        self.smoothing
    }

    /// Sets whether the needle glides to a new value; see [`Gauge`].  Turning it off puts the
    /// needle on the value at once.
    ///
    /// # Arguments
    ///
    /// * `smoothing` - `true` to glide.
    pub fn set_smoothing(&mut self, smoothing: bool) {
        self.smoothing = smoothing;

        if !smoothing {
            self.needle = self.value;
        }

        self.core.set_event_mask(if smoothing {
            EventMask::TIMER
        } else {
            EventMask::NONE
        });
        self.set_invalidated(true);
    }

    /// Returns how far along the scale a value is, from 0 to 1.
    fn fraction(&self, value: f64) -> f64 {
        let span = (self.max - self.min).min(f64::MAX);

        if span > 0.0 {
            ((value - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Returns the direction of a point of the scale, in degrees clockwise from the top.
    fn angle(fraction: f64) -> f64 {
        (fraction - 0.5) * SWEEP
    }

    /// Returns the range a place on the scale is in.
    ///
    /// # Arguments
    ///
    /// * `fraction` - How far along the scale, from 0 to 1.
    fn zone(&self, fraction: f64) -> Zone {
        let past = |threshold: Option<f64>| threshold.is_some_and(|t| fraction > self.fraction(t));

        if past(self.danger) {
            Zone::Danger
        } else if past(self.warning) {
            Zone::Warning
        } else {
            Zone::Normal
        }
    }

    /// Returns the value as written on the face: at most two decimals, then the unit.
    fn value_text(&self) -> String {
        let number = number(self.value);

        if self.unit.is_empty() {
            number
        } else {
            format!("{number} {}", self.unit)
        }
    }

    /// Returns the face's center and radius, in the gauge's own coordinates.
    fn face(&self) -> (Point, i32) {
        let bounds = self.get_size();
        let width = bounds.w.min(i32::MAX as u32) as i32;
        let height = bounds.h.min(i32::MAX as u32) as i32;
        let radius = ((width.min(height) - 1) / 2 - MARGIN).clamp(0, MAX_RADIUS);

        (point(width / 2, height / 2), radius)
    }

    /// Draws the colored ranges as a band inside the rim, one row of pixels at a time, since
    /// the painter has no arc primitive.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `center` - The face's center.
    /// * `outer` - The outer radius of the band.
    fn paint_ranges(&self, p: &mut dyn Painter, center: Point, outer: i32) {
        // Whether a pixel `square` from the center, squared, is within `radius`.
        let within = |square: i64, radius: i32| {
            radius > 0 && square <= i64::from(radius) * i64::from(radius + 1)
        };
        let color_at = |dx: i32, dy: i32| {
            let square = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);

            if !within(square, outer) || within(square, outer - DANGER_WIDTH) {
                return None;
            }

            let degrees = f64::from(dx).atan2(f64::from(-dy)).to_degrees();

            if degrees.abs() > SWEEP / 2.0 {
                return None;
            }

            let (width, color) = self.zone(degrees / SWEEP + 0.5).band();

            (!within(square, outer - width)).then_some(color)
        };

        for dy in -outer..=outer {
            // The run of one color being gathered: where it starts, and its color.
            let mut run: Option<(i32, Color)> = None;

            for dx in -outer..=outer + 1 {
                let color = color_at(dx, dy);

                if run.map(|(_, c)| c) == color {
                    continue;
                }

                if let Some((start, c)) = run {
                    let width = (dx - start) as u32;

                    p.fill_rect(Rect::new(center.x + start, center.y + dy, width, 1), c);
                }

                run = color.map(|c| (dx, c));
            }
        }
    }

    /// Writes a line of text centered in `area`.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `area` - Where the text goes.
    /// * `points` - The size of the text, when no font is set.
    /// * `color` - The color of the text.
    /// * `text` - The text.
    fn write(&self, p: &mut dyn Painter, area: Rect, points: u16, color: Color, text: &str) {
        let font = self
            .style()
            .font
            .map_or_else(|| Font::default().with_size(points), |style| style.font);
        let style = TextStyle::new(font, color, TextJustify::Center);

        paint::text(p, area, &style, color, text, Truncate::End);
    }

    /// Draws the tick marks, and on a large enough face their labels.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `center` - The face's center.
    /// * `radius` - The face's radius.
    /// * `ink` - The color of the labelled ticks.
    /// * `dim` - The color of the other ticks and the labels.
    fn paint_scale(&self, p: &mut dyn Painter, center: Point, radius: i32, ink: Color, dim: Color) {
        if self.ticks == 0 {
            return;
        }

        let count = self.ticks * MINOR;

        for tick in 0..=count {
            let fraction = f64::from(tick) / f64::from(count);
            let degrees = Self::angle(fraction);
            let major = tick % MINOR == 0;
            let (length, color) = if major {
                (MAJOR_LENGTH, ink)
            } else {
                (MINOR_LENGTH, dim)
            };
            let outer = radius - INSET;

            p.line(
                polar(center, degrees, outer),
                polar(center, degrees, (outer - length).max(0)),
                color,
            );

            if major && radius >= LABELLED_RADIUS {
                let at = polar(center, degrees, radius - LABEL_INSET);
                // Weighted, rather than a step from `min`, so the widest ranges stay finite.
                let value = self.min * (1.0 - fraction) + self.max * fraction;
                let area = Rect::new(at.x - 20, at.y - 7, 40, 14);

                self.write(p, area, TICK_FONT, dim, &number(value));
            }
        }
    }
}

impl Widget for Gauge {
    /// Returns the gauge's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the gauge's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Hides or shows the gauge.  Hiding it puts a gliding needle on the value.
    ///
    /// # Arguments
    ///
    /// * `state` - `true` to hide.
    fn set_hidden(&mut self, state: bool) {
        if state {
            self.needle = self.value;
        }

        let mut behavior = self.behavior();

        behavior.set(Behavior::HIDDEN, state);
        self.set_behavior(behavior);
        self.request_layout();
        self.invalidate(Invalidation::Composite);
    }

    /// Enables or disables the gauge.  Disabling it puts a gliding needle on the value.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `false` to disable.
    fn set_enabled(&mut self, enabled: bool) {
        if !enabled {
            self.needle = self.value;
        }

        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.set_state(state);
    }

    /// Lists the widget's properties: the core properties, then its own.  `warning` and
    /// `danger` are listed only when set.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);

        list.push(Property::float("min", self.min));
        list.push(Property::float("max", self.max));
        list.push(Property::float("value", self.value));

        if let Some(warning) = self.warning {
            list.push(Property::float("warning", warning));
        }

        if let Some(danger) = self.danger {
            list.push(Property::float("danger", danger));
        }

        list.push(Property::int("ticks", i64::from(self.ticks)));
        list.push(Property::text("label", &self.label));
        list.push(Property::text("unit", &self.unit));
        list.push(Property::bool("smoothing", self.smoothing));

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
            "value" => {
                let n = expect_float(name, value)?;

                track(self, |w| w.set_value(n))
            }
            // Not listed until set, so `track` can't tell whether they changed.
            "warning" => {
                let before = self.warning;

                self.set_warning(Some(expect_float(name, value)?));
                Ok(self.warning != before)
            }
            "danger" => {
                let before = self.danger;

                self.set_danger(Some(expect_float(name, value)?));
                Ok(self.danger != before)
            }
            "ticks" => {
                let n = expect_int(name, value)?.clamp(0, i64::from(MAX_TICKS)) as u32;

                track(self, |w| w.set_ticks(n))
            }
            "label" => {
                let label = expect_text(name, value)?.to_string();

                track(self, |w| w.set_label(&label))
            }
            "unit" => {
                let unit = expect_text(name, value)?.to_string();

                track(self, |w| w.set_unit(&unit))
            }
            "smoothing" => {
                let smoothing = expect_bool(name, value)?;

                track(self, |w| w.set_smoothing(smoothing))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A read-only indicator with the value and range, named by the label; the text value says
    /// when it is past a threshold.  It is announced, so a screen reader reads a new value
    /// without the focus moving.
    fn accessibility(&self) -> AccessInfo {
        let value = match self.zone(self.fraction(self.value)) {
            Zone::Normal => self.value_text(),
            Zone::Warning => format!("{}, warning", self.value_text()),
            Zone::Danger => format!("{}, danger", self.value_text()),
        };
        let mut info = AccessInfo::of(self, Role::ProgressIndicator)
            .with_numeric(NumericValue {
                value: self.value,
                min: self.min,
                max: self.max,
                step: None,
            })
            .with_value(value);

        info.read_only = true;
        info.announced = true;

        if self.label.is_empty() {
            info
        } else {
            info.with_literal_name(&self.label)
        }
    }

    /// Draws the face, the ranges, the scale, the label and value, and the needle.  Colors set
    /// with [`Widget::set_style`] override the background, the rim, labelled ticks, needle,
    /// and value (`border_color`), and the other ticks, tick labels, and label
    /// (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the gauge.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.border_color.unwrap_or(Color::BLACK);
        let dim = appearance.foreground.unwrap_or(DARK);
        let (center, radius) = self.face();
        let width = self.get_size().w;

        paint::fill(p, appearance.background.unwrap_or(self.get_color()));

        if radius == 0 {
            return;
        }

        fill_disc(p, center, radius, ink);
        fill_disc(p, center, radius - 1, Color::WHITE);

        if self.warning.is_some() || self.danger.is_some() {
            self.paint_ranges(p, center, radius - INSET);
        }

        self.paint_scale(p, center, radius, ink, dim);

        if radius >= LABELLED_RADIUS && !self.label.is_empty() {
            let area = Rect::new(0, center.y + 18, width, 16);

            self.write(p, area, LABEL_FONT, dim, &self.label);
        }

        if radius >= VALUE_RADIUS {
            // Never under the hub, which would cover it on a small face.
            let top = center.y + (radius - 34).max(HUB + 1);
            let area = Rect::new(0, top, width, 18);

            self.write(p, area, VALUE_FONT, ink, &self.value_text());
        }

        // The needle, three pixels thick: offset across its shallower direction.
        let tip = polar(
            center,
            Self::angle(self.fraction(self.needle)),
            (radius - NEEDLE_INSET).max(radius / 2),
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

        fill_disc(p, center, HUB.min(radius / 4), ink);
    }

    /// Moves a gliding needle towards the value on each animation tick, and asks for the next
    /// tick until it arrives.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the gauge.
    /// * `ctx` - Asks for ticks, and says whether motion is reduced.
    ///
    /// # Returns
    ///
    /// [`Propagation::Continue`]: the gauge takes no input.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        let Event::Tick { elapsed } = event else {
            return Propagation::Continue;
        };

        if self.needle != self.value {
            let time = (*elapsed).min(MAX_STEP).as_secs_f64();
            let next = self.needle + (self.value - self.needle) * (1.0 - (-time / GLIDE).exp());
            let close = (self.max - self.min).min(f64::MAX) * SETTLED;

            if ctx.reduced_motion() || !next.is_finite() || (self.value - next).abs() <= close {
                self.needle = self.value;
            } else {
                self.needle = next;
                ctx.request_animation();
            }

            self.set_invalidated(true);
        }

        Propagation::Continue
    }
}
