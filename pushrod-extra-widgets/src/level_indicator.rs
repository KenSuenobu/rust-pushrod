// LevelIndicator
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

//! # Level indicator
//!
//! A [`LevelIndicator`] is a bar that shows a level, such as disk usage, battery, signal, or
//! password strength, against warning and critical thresholds.  Use it for an amount that is
//! not moving toward done; for a task's progress use `ProgressBar`.
//!
//! ```text
//!  [########||||||    ]      solid, then hatched past the warning value
//!           '     '          notches at the warning and critical values
//!  80 GB of 100 GB
//! ```
//!
//! The fill is solid up to the [warning](LevelIndicator::warning) value, hatched past it, and
//! dithered past the [critical](LevelIndicator::critical) value, so the levels read without
//! color.  It is one [continuous](LevelStyle::Continuous) bar, or
//! [separate segments](LevelStyle::Discrete): a segment that reaches past the warning value is
//! dithered, and one that reaches past the critical value is hatched and dithered.  Both
//! thresholds are upper ones: a level is past them when it is higher.
//!
//! [Text](LevelIndicator::text) of the application's own can go below the bar, inside it, or
//! beside it; see [`TextPlacement`].
//!
//! # Editing
//!
//! The indicator only displays, until [`editable`](LevelIndicator::editable) is set.  An
//! editable one takes keyboard focus:
//!
//! | Input | What it does |
//! |---|---|
//! | Click on the bar | sets the value there, or fills up to the segment clicked |
//! | Click on the bar's left edge | the smallest value |
//! | Right, Up / Left, Down | one segment, or a hundredth of the range, more / less |
//! | Home / End | the smallest / largest value |
//!
//! # Events
//!
//! It emits the core's `ValueChanged { id }` each time the user changes the value.  Register
//! for it with `Engine::on_value_change`, and read the value with
//! [`LevelIndicator::get_value`].  Changing the value from code emits nothing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::level_indicator::LevelIndicator;
//!
//! let mut engine: Engine<()> = Engine::new(size(240, 80), 30);
//! let disk = engine.add_widget(
//!     LevelIndicator::new(0.0, 100.0)
//!         .value(80.0)
//!         .warning(70.0)
//!         .critical(90.0)
//!         .text("80 GB of 100 GB")
//!         .at(10, 10),
//! );
//!
//! assert_eq!(engine.widgets().get_as::<LevelIndicator>(disk).unwrap().get_value(), 80.0);
//! ```

use pushrod::accessibility::{AccessActions, AccessInfo, NumericValue, Role};
use pushrod::color::Color;
use pushrod::error::{Error, Result};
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

/// The width of a new indicator: the mockup's 200 pixel bar and the room around it.
const WIDTH: u32 = 206;

/// The height of a new indicator: the bar, its notches, and the text below.
const HEIGHT: u32 = 44;

/// The space around the bar, where the focus outline goes.
const MARGIN: u32 = 3;

/// The height of the bar.
const BAR_HEIGHT: u32 = 18;

/// The distance from the bar's outer edge to the fill: the frame and a 1 pixel gap.
const INSET: u32 = 2;

/// The distance between the white lines of the hatching.
const HATCH: u32 = 4;

/// The length of a threshold's notch below the bar.
const NOTCH_LENGTH: u32 = 5;

/// How far below the top of the bar the text below it starts.
const TEXT_DROP: i32 = 24;

/// The height of the text's line.
const TEXT_HEIGHT: u32 = 16;

/// The size of the text, in points.
const FONT_SIZE: u16 = 11;

/// The width kept for text beside the bar, so that stacked indicators line up.
const BESIDE_WIDTH: u32 = 110;

/// The space between the bar and the text beside it.
const BESIDE_GAP: u32 = 8;

/// The most segments a discrete indicator draws.
const MAX_SEGMENTS: u32 = 100;

/// How many key steps cover the range of a continuous indicator.
const CONTINUOUS_STEPS: f64 = 100.0;

/// The color of the notches and the text.
const DARK: Color = Color::RGBA(90, 90, 90, 255);

/// The color of the frame of an empty segment.
const MID: Color = Color::RGBA(150, 150, 150, 255);

/// Allowance for floating-point error when comparing fractions of the range.
const EPSILON: f64 = 1e-9;

/// The events a level indicator emits, for the registry.
pub(crate) const LEVEL_INDICATOR_EVENTS: &[EventInfo] = &[EventInfo::new(
    "ValueChanged",
    "The user set the value of an editable indicator.",
    EventKind::ValueChanged,
    &[PayloadField::new("id", "WidgetId")],
)
.default_event()
.with_callback("on_value_change")];

/// How a [`LevelIndicator`] draws its level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LevelStyle {
    /// One filled bar.
    #[default]
    Continuous,
    /// This many separate segments, each filled once the level reaches its end.  An indicator
    /// takes at most 100, and treats 0 as [`LevelStyle::Continuous`].
    Discrete(u32),
}

/// Where a [`LevelIndicator`] writes its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextPlacement {
    /// Under the bar, at its left.
    #[default]
    Below,
    /// In the bar, on a plate so that it reads over any fill.  The plate is at the right end of
    /// the bar, or at the left end when the fill reaches too far for that.  Text wider than about
    /// half the bar can still hide where the fill ends.
    Inside,
    /// Right of the bar, which gives up 118 pixels for it.
    Beside,
}

impl TextPlacement {
    /// Returns the name used by the `text_placement` property.
    fn name(self) -> &'static str {
        match self {
            TextPlacement::Below => "below",
            TextPlacement::Inside => "inside",
            TextPlacement::Beside => "beside",
        }
    }

    /// Returns the placement a `text_placement` property names.
    ///
    /// # Arguments
    ///
    /// * `name` - `below`, `inside`, or `beside`.
    ///
    /// # Returns
    ///
    /// The placement.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Property`] for any other name.
    pub(crate) fn from_name(name: &str) -> Result<Self> {
        [Self::Below, Self::Inside, Self::Beside]
            .into_iter()
            .find(|placement| placement.name() == name)
            .ok_or_else(|| Error::property("text_placement", "must be below, inside, or beside"))
    }
}

/// A bar that shows a level against warning and critical thresholds.  See the
/// [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::level_indicator::{LevelIndicator, LevelStyle};
///
/// let signal = LevelIndicator::new(0.0, 5.0)
///     .level_style(LevelStyle::Discrete(5))
///     .value(4.0);
///
/// assert_eq!(signal.get_value(), 4.0);
/// ```
#[derive(Debug)]
pub struct LevelIndicator {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The smallest value.
    min: f64,
    /// The largest value.
    max: f64,
    /// The level, within the range.
    value: f64,
    /// The value past which the fill is hatched.
    warning: Option<f64>,
    /// The value past which the fill is dithered.
    critical: Option<f64>,
    /// One bar, or segments.
    level_style: LevelStyle,
    /// The application's text; empty for none.
    text: String,
    /// Where the text goes.
    text_placement: TextPlacement,
    /// Whether the user can set the value.
    editable: bool,
}

impl LevelIndicator {
    /// Creates an indicator from `min` to `max` at `min`, 206 by 44 pixels at the upper
    /// left-hand corner of its parent.  It is one continuous bar with no thresholds and no
    /// text, and only displays.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.  A value that is not finite becomes 0.
    /// * `max` - The largest value.  A value that is not finite becomes 100.  If it is less than
    ///   `min`, the two are swapped.
    ///
    /// # Returns
    ///
    /// The new indicator.
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = Self::sanitize(min, max);
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        // It hears nothing until it is editable.
        core.set_event_mask(EventMask::NONE);

        Self {
            core,
            min,
            max,
            value: min,
            warning: None,
            critical: None,
            level_style: LevelStyle::Continuous,
            text: String::new(),
            text_placement: TextPlacement::Below,
            editable: false,
        }
    }

    /// Sets the starting value.
    ///
    /// # Arguments
    ///
    /// * `value` - The level; see [`LevelIndicator::set_value`].
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn value(mut self, value: f64) -> Self {
        self.set_value(value);
        self
    }

    /// Sets the warning threshold: the fill past it is hatched.
    ///
    /// # Arguments
    ///
    /// * `warning` - The threshold; see [`LevelIndicator::set_warning`].
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn warning(mut self, warning: f64) -> Self {
        self.set_warning(Some(warning));
        self
    }

    /// Sets the critical threshold: the fill past it is dithered.
    ///
    /// # Arguments
    ///
    /// * `critical` - The threshold; see [`LevelIndicator::set_critical`].
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn critical(mut self, critical: f64) -> Self {
        self.set_critical(Some(critical));
        self
    }

    /// Sets whether the level is one bar or segments.
    ///
    /// # Arguments
    ///
    /// * `style` - The style; see [`LevelIndicator::set_level_style`].
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn level_style(mut self, style: LevelStyle) -> Self {
        self.set_level_style(style);
        self
    }

    /// Sets the text written with the bar, such as "62 GB of 100 GB".
    ///
    /// # Arguments
    ///
    /// * `text` - The text; see [`LevelIndicator::set_text`].
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.set_text(text);
        self
    }

    /// Sets where the text goes.
    ///
    /// # Arguments
    ///
    /// * `placement` - Below, inside, or beside the bar.
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn text_placement(mut self, placement: TextPlacement) -> Self {
        self.set_text_placement(placement);
        self
    }

    /// Sets whether the user can set the value with a click or the keys.
    ///
    /// # Arguments
    ///
    /// * `editable` - `true` to let them; see [`LevelIndicator::set_editable`].
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn editable(mut self, editable: bool) -> Self {
        self.set_editable(editable);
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
    /// The indicator, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The bar follows the width and stays 18 pixels high.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The indicator, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the level.
    ///
    /// # Returns
    ///
    /// The value, within the range.
    pub fn get_value(&self) -> f64 {
        self.value
    }

    /// Sets the level, limited to the range.  A value that is not finite is ignored.  Emits no
    /// event.
    ///
    /// # Arguments
    ///
    /// * `value` - The new level.
    pub fn set_value(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }

        let value = value.clamp(self.min, self.max);

        if value != self.value {
            self.value = value;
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
    /// [`LevelIndicator::new`].  The thresholds are kept as they are.  Emits no event.
    ///
    /// # Arguments
    ///
    /// * `min` - The smallest value.
    /// * `max` - The largest value.
    pub fn set_range(&mut self, min: f64, max: f64) {
        (self.min, self.max) = Self::sanitize(min, max);
        self.value = self.value.clamp(self.min, self.max);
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

    /// Sets the value past which the fill is hatched, marked by a notch below a continuous bar.
    /// `None`, or a value that is not finite, removes it.
    ///
    /// # Arguments
    ///
    /// * `warning` - The threshold.
    pub fn set_warning(&mut self, warning: Option<f64>) {
        self.warning = warning.filter(|w| w.is_finite());
        self.set_invalidated(true);
    }

    /// Returns the critical threshold.
    ///
    /// # Returns
    ///
    /// The threshold, or `None` when there is none.
    pub fn get_critical(&self) -> Option<f64> {
        self.critical
    }

    /// Sets the value past which the fill is dithered, marked by a notch below a continuous bar.
    /// `None`, or a value that is not finite, removes it.
    ///
    /// # Arguments
    ///
    /// * `critical` - The threshold.
    pub fn set_critical(&mut self, critical: Option<f64>) {
        self.critical = critical.filter(|c| c.is_finite());
        self.set_invalidated(true);
    }

    /// Returns whether the level is one bar or segments.
    ///
    /// # Returns
    ///
    /// The style.
    pub fn get_level_style(&self) -> LevelStyle {
        self.level_style
    }

    /// Sets whether the level is one bar or segments.  At most 100 segments are drawn, and 0
    /// makes one continuous bar.
    ///
    /// # Arguments
    ///
    /// * `style` - The style.
    pub fn set_level_style(&mut self, style: LevelStyle) {
        self.level_style = match style {
            LevelStyle::Discrete(0) | LevelStyle::Continuous => LevelStyle::Continuous,
            LevelStyle::Discrete(n) => LevelStyle::Discrete(n.min(MAX_SEGMENTS)),
        };
        self.set_invalidated(true);
    }

    /// Returns the text written with the bar.
    ///
    /// # Returns
    ///
    /// The text; empty for none.
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Sets the text written with the bar, which a screen reader also hears as its value.  The
    /// indicator does not change it when the value changes.  Text too long for its place is cut
    /// short.
    ///
    /// # Arguments
    ///
    /// * `text` - The text; empty for none.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.set_invalidated(true);
    }

    /// Returns where the text goes.
    ///
    /// # Returns
    ///
    /// The placement.
    pub fn get_text_placement(&self) -> TextPlacement {
        self.text_placement
    }

    /// Sets where the text goes.
    ///
    /// # Arguments
    ///
    /// * `placement` - Below, inside, or beside the bar.
    pub fn set_text_placement(&mut self, placement: TextPlacement) {
        self.text_placement = placement;
        self.set_invalidated(true);
    }

    /// Returns whether the user can set the value.
    ///
    /// # Returns
    ///
    /// `true` when they can.
    pub fn is_editable(&self) -> bool {
        self.editable
    }

    /// Sets whether the user can set the value with a click or the keys.  Only an editable
    /// indicator takes keyboard focus and input.
    ///
    /// # Arguments
    ///
    /// * `editable` - `true` to let them.
    pub fn set_editable(&mut self, editable: bool) {
        self.editable = editable;
        self.core.set_event_mask(if editable {
            EventMask::POINTER_BUTTONS | EventMask::KEYBOARD
        } else {
            EventMask::NONE
        });

        let mut behavior = self.behavior();

        behavior.set(Behavior::FOCUSABLE, editable);
        self.set_behavior(behavior);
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

    /// Returns how far along the range a value is, from 0 to 1.
    fn fraction(&self, value: f64) -> f64 {
        let span = self.span();

        if span > 0.0 {
            ((value - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Returns the frame of the bar, in the indicator's own coordinates.
    fn bar(&self) -> Rect {
        let bounds = self.get_size();
        let beside = if self.text_placement == TextPlacement::Beside && !self.text.is_empty() {
            BESIDE_WIDTH + BESIDE_GAP
        } else {
            0
        };

        Rect::new(
            MARGIN as i32,
            MARGIN as i32,
            bounds.w.saturating_sub(MARGIN * 2 + beside),
            bounds.h.saturating_sub(MARGIN * 2).min(BAR_HEIGHT),
        )
    }

    /// Returns where the fill goes, or `None` when the bar is too small to hold one.
    fn track(&self) -> Option<Rect> {
        let bar = self.bar();

        (bar.w > INSET * 2 && bar.h > INSET * 2).then(|| {
            Rect::new(
                bar.x + INSET as i32,
                bar.y + INSET as i32,
                bar.w - INSET * 2,
                bar.h - INSET * 2,
            )
        })
    }

    /// Returns how many pixels of a track `width` wide lie before a fraction of the range.
    fn pixels(width: u32, fraction: f64) -> u32 {
        (f64::from(width) * fraction + EPSILON) as u32
    }

    /// Draws the fill of a continuous bar: solid, hatched past the warning value, and dithered
    /// past the critical value.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `track` - Where the fill goes.
    /// * `ink` - The color of the fill.
    /// * `paper` - The color of the track, which the patterns are cut in.
    fn paint_continuous(&self, p: &mut dyn Painter, track: Rect, ink: Color, paper: Color) {
        let filled = Self::pixels(track.w, self.fraction(self.value));

        if filled == 0 {
            return;
        }

        p.fill_rect(Rect::new(track.x, track.y, filled, track.h), ink);

        if let Some(warning) = self.warning {
            let from = Self::pixels(track.w, self.fraction(warning));

            Self::hatch(
                p,
                Rect::new(
                    track.x + from as i32,
                    track.y,
                    filled.saturating_sub(from),
                    track.h,
                ),
                paper,
            );
        }

        if let Some(critical) = self.critical {
            let from = Self::pixels(track.w, self.fraction(critical));

            if filled > from {
                p.dither_overlay(
                    Rect::new(track.x + from as i32, track.y, filled - from, track.h),
                    paper,
                );
            }
        }
    }

    /// Draws vertical lines across a rectangle, one every [`HATCH`] pixels from its left.
    fn hatch(p: &mut dyn Painter, area: Rect, color: Color) {
        for x in (0..area.w).step_by(HATCH as usize) {
            p.fill_rect(Rect::new(area.x + x as i32, area.y, 1, area.h), color);
        }
    }

    /// Draws the segments of a discrete indicator: filled ones, patterned where they reach past
    /// a threshold, and framed empty ones.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `track` - Where the segments go.
    /// * `count` - How many segments.
    /// * `ink` - The color of a filled segment.
    /// * `paper` - The color of the track.
    fn paint_segments(
        &self,
        p: &mut dyn Painter,
        track: Rect,
        count: u32,
        ink: Color,
        paper: Color,
    ) {
        let pitch = f64::from(track.w) / f64::from(count);
        let width = (pitch as u32).saturating_sub(2).max(1);
        let level = self.fraction(self.value);

        for index in 0..count {
            let end = f64::from(index + 1) / f64::from(count);
            let past = |threshold: Option<f64>| {
                threshold.is_some_and(|t| end > self.fraction(t) + EPSILON)
            };
            let segment = Rect::new(
                track.x + (f64::from(index) * pitch) as i32 + 1,
                track.y,
                width,
                track.h,
            );

            if end > level + EPSILON {
                p.fill_rect(segment, paper);
                p.rect(segment, MID);
                continue;
            }

            p.fill_rect(segment, ink);

            if past(self.critical) {
                Self::hatch(p, segment, paper);
            }

            if past(self.warning) || past(self.critical) {
                p.dither_overlay(segment, paper);
            }
        }
    }

    /// Writes the text where [`TextPlacement`] puts it.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `paper` - The color of the plate behind text inside the bar.
    /// * `color` - The color of the text.
    fn paint_text(&self, p: &mut dyn Painter, paper: Color, color: Color) {
        let appearance = self.style();
        let font = appearance.font.as_ref().map_or_else(
            || Font::default().with_size(FONT_SIZE),
            |style| style.font.clone(),
        );
        let bar = self.bar();
        let (area, justify) = match self.text_placement {
            TextPlacement::Below => (
                Rect::new(bar.x, bar.y + TEXT_DROP, bar.w, TEXT_HEIGHT),
                TextJustify::Leading,
            ),
            TextPlacement::Beside => (
                Rect::new(
                    bar.x + bar.w as i32 + BESIDE_GAP as i32,
                    bar.y,
                    BESIDE_WIDTH,
                    bar.h,
                ),
                TextJustify::Leading,
            ),
            TextPlacement::Inside => {
                let Some(track) = self.track() else {
                    return;
                };
                let style = TextStyle::new(font.clone(), color, TextJustify::Center);
                let width = p
                    .text_width(&style, &self.text)
                    .saturating_add(4)
                    .min(track.w);
                // Keep the plate off the end of the fill, which is what shows the level.
                let filled = Self::pixels(track.w, self.fraction(self.value));
                let offset = if track.w - width >= filled {
                    track.w - width
                } else {
                    0
                };
                let plate = Rect::new(track.x + offset as i32, track.y, width, track.h);

                p.fill_rect(plate, paper);
                (plate, TextJustify::Center)
            }
        };
        let style = TextStyle::new(font, color, justify);

        paint::text(p, area, &style, color, &self.text, Truncate::End);
    }

    /// Returns the value for a click at `at`, which is on the bar.
    fn value_at(&self, at: Point, track: Rect) -> f64 {
        let offset = at.x - track.x;

        if offset < 0 {
            return self.min;
        }

        match self.level_style {
            LevelStyle::Continuous => {
                let last = f64::from(track.w.saturating_sub(1).max(1));
                let fraction = (f64::from(offset) / last).min(1.0);

                self.step_value((fraction * CONTINUOUS_STEPS).round(), CONTINUOUS_STEPS)
            }
            LevelStyle::Discrete(count) => {
                let pitch = f64::from(track.w) / f64::from(count);
                let index = (f64::from(offset) / pitch).floor() + 1.0;

                self.step_value(index.min(f64::from(count)), f64::from(count))
            }
        }
    }

    /// Returns the value `step` of `steps` equal steps up the range.
    fn step_value(&self, step: f64, steps: f64) -> f64 {
        if step >= steps {
            self.max
        } else {
            (self.min + self.span() * (step / steps)).clamp(self.min, self.max)
        }
    }

    /// Returns the value one arrow key away: the next segment's end, or a hundredth of the
    /// range further.
    ///
    /// # Arguments
    ///
    /// * `up` - `true` for more, `false` for less.
    fn stepped(&self, up: bool) -> f64 {
        match self.level_style {
            LevelStyle::Continuous => {
                let step = self.span() / CONTINUOUS_STEPS;

                (self.value + if up { step } else { -step }).clamp(self.min, self.max)
            }
            LevelStyle::Discrete(count) => {
                let steps = f64::from(count);
                let filled = self.fraction(self.value) * steps;
                let step = if up {
                    (filled + EPSILON).floor() + 1.0
                } else {
                    (filled - EPSILON).ceil() - 1.0
                };

                self.step_value(step.max(0.0), steps)
            }
        }
    }

    /// Moves to a value the user asked for, and announces a change.
    ///
    /// # Arguments
    ///
    /// * `target` - The value, within the range.
    /// * `ctx` - Emits `ValueChanged`.
    fn change_to(&mut self, target: f64, ctx: &mut EventCtx) {
        let before = self.value;

        self.set_value(target);

        if self.value != before {
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }
    }
}

impl Widget for LevelIndicator {
    /// Returns the indicator's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the indicator's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Returns the outline around the bar.
    ///
    /// # Returns
    ///
    /// The rectangle to outline.
    fn focus_rect(&self) -> Option<Rect> {
        let bar = self.bar();

        Some(Rect::new(bar.x - 2, bar.y - 2, bar.w + 4, bar.h + 4))
    }

    /// The area around the bar is never drawn inverted, so the focus outline stays black.
    ///
    /// # Returns
    ///
    /// Always `false`.
    fn focus_on_dark(&self) -> bool {
        false
    }

    /// Lists the widget's properties: the core properties, then its own.  `warning` and
    /// `critical` are listed only when set.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let segments = match self.level_style {
            LevelStyle::Continuous => 0,
            LevelStyle::Discrete(count) => count,
        };

        list.push(Property::float("min", self.min));
        list.push(Property::float("max", self.max));
        list.push(Property::float("value", self.value));

        if let Some(warning) = self.warning {
            list.push(Property::float("warning", warning));
        }

        if let Some(critical) = self.critical {
            list.push(Property::float("critical", critical));
        }

        list.push(Property::int("segments", i64::from(segments)));
        list.push(Property::text("text", &self.text));
        list.push(Property::text("text_placement", self.text_placement.name()));
        list.push(Property::bool("editable", self.editable));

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
    /// Returns [`Error::Property`] if there is no such property, it is read only, or the value
    /// is the wrong kind or out of range.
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
            "critical" => {
                let before = self.critical;

                self.set_critical(Some(expect_float(name, value)?));
                Ok(self.critical != before)
            }
            "segments" => {
                let n = expect_int(name, value)?.clamp(0, i64::from(MAX_SEGMENTS)) as u32;

                track(self, |w| w.set_level_style(LevelStyle::Discrete(n)))
            }
            "text" => {
                let text = expect_text(name, value)?.to_string();

                track(self, |w| w.set_text(&text))
            }
            "text_placement" => {
                let placement = TextPlacement::from_name(expect_text(name, value)?)?;

                track(self, |w| w.set_text_placement(placement))
            }
            "editable" => {
                let editable = expect_bool(name, value)?;

                track(self, |w| w.set_editable(editable))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// The level and its range, spoken as the text when there is one; a slider when editable.
    fn accessibility(&self) -> AccessInfo {
        let role = if self.editable {
            Role::Slider
        } else {
            Role::ProgressIndicator
        };
        let mut info = AccessInfo::of(self, role).with_numeric(NumericValue {
            value: self.value,
            min: self.min,
            max: self.max,
            step: None,
        });

        if !self.text.is_empty() {
            info = info.with_value(self.text.clone());
        }

        if self.editable {
            info = info.with_actions(AccessActions::FOCUS | AccessActions::SET_VALUE);
        }

        info
    }

    /// Draws the framed bar, its fill or segments, the threshold notches, and the text.  Colors
    /// set with [`Widget::set_style`] override the bar's background, its frame
    /// (`border_color`), and the fill (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the indicator.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let frame = appearance.border_color.unwrap_or(Color::BLACK);
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or(Color::WHITE);
        let bar = self.bar();

        paint::fill(p, self.get_color());

        if bar.w == 0 || bar.h == 0 {
            return;
        }

        p.fill_rect(bar, paper);
        paint::border_rect(p, bar, frame, 1);

        if let Some(track) = self.track() {
            match self.level_style {
                LevelStyle::Continuous => {
                    self.paint_continuous(p, track, ink, paper);

                    for threshold in [self.warning, self.critical].into_iter().flatten() {
                        if (self.min..=self.max).contains(&threshold) {
                            let x = Self::pixels(track.w, self.fraction(threshold));

                            p.fill_rect(
                                Rect::new(
                                    track.x + x as i32,
                                    bar.y + bar.h as i32,
                                    1,
                                    NOTCH_LENGTH,
                                ),
                                DARK,
                            );
                        }
                    }
                }
                LevelStyle::Discrete(count) => self.paint_segments(p, track, count, ink, paper),
            }
        }

        if !self.text.is_empty() {
            self.paint_text(p, paper, DARK);
        }
    }

    /// Sets the value of an editable indicator for clicks and keys.
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the indicator.
    /// * `ctx` - Emits `ValueChanged`, and gives the indicator's position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a click on the bar and the keys it handles; otherwise
    /// [`Propagation::Continue`].
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.editable || !self.is_enabled() {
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
                let bar = self.bar();
                let on_bar = (bar.x..bar.x + bar.w as i32).contains(&at.x)
                    && (bar.y..bar.y + bar.h as i32).contains(&at.y);

                match self.track() {
                    Some(track) if on_bar => self.change_to(self.value_at(at, track), ctx),
                    _ => return Propagation::Continue,
                }
            }
            Event::KeyPressed { key, .. } => match key {
                Key::Up | Key::Right => self.change_to(self.stepped(true), ctx),
                Key::Down | Key::Left => self.change_to(self.stepped(false), ctx),
                Key::Home => self.change_to(self.min, ctx),
                Key::End => self.change_to(self.max, ctx),
                _ => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        }

        Propagation::Stop
    }
}
