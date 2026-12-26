// Sparkline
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

//! # Sparkline
//!
//! A [`Sparkline`] is a trend the size of a word: a line, or bars, with no axes, to fit a table
//! cell or a line of text.  Use it beside a figure to show how it got there; for a chart with
//! axes and labels, use a chart.
//!
//! ```text
//!  Orders   __..--^^*   12        the last point is marked
//! ```
//!
//! Each line is scaled to its own smallest and largest values.  To compare several, give them one
//! scale with [`Sparkline::range`].  [`min_max`](Sparkline::min_max) puts an open square on the
//! smallest and largest values, [`reference`](Sparkline::reference) draws a dashed line at a
//! value such as a target, and [`bars`](Sparkline::bars) draws bars that stand on zero.
//!
//! It only displays: it takes no focus or input, and emits no events.
//!
//! # In a table
//!
//! [`Sparkline::cell_painter`] turns a sparkline's look into a painter for
//! [`TableView::cell_painter`](pushrod_widgets::table_view::TableView::cell_painter).  The
//! column's cells hold the values as text, such as `3, 5, 4, 6`.
//!
//! ```rust
//! use pushrod_extra_widgets::sparkline::Sparkline;
//! use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
//!
//! let table = TableView::new(VecTable::new([["Orders", "3, 5, 4, 6, 8"]]))
//!     .column(TableColumn::new("Name", 100))
//!     .column(TableColumn::new("Trend", 180).sortable(false))
//!     .cell_painter(1, Sparkline::new([]).range(0.0, 12.0).cell_painter());
//! ```

use std::panic::{RefUnwindSafe, UnwindSafe};

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::{Error, Result};
use pushrod::event::EventMask;
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::paint::{self, Painter};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_float, expect_text, set_core_property, track,
};
use pushrod::registry::PropertyValue;
use pushrod::widget::{Widget, WidgetCore};

/// The width of a new sparkline: eight points 24 pixels apart, as in the mockup.
const WIDTH: u32 = 175;

/// The height of a new sparkline, and the tallest one is drawn in a table cell.
const HEIGHT: u32 = 29;

/// The space around the line, so that a marker at its edge is whole.
const MARGIN: u32 = 3;

/// The color of the reference line.
const MID: Color = Color::RGBA(150, 150, 150, 255);

/// The length of a dash of the reference line, and of the gap after it.
const DASH: u32 = 2;

/// The properties a form file can give a sparkline.
pub(crate) const PROPERTY_NAMES: [&str; 5] = ["values", "bars", "min_max", "reference", "range"];

/// How a sparkline draws its values: everything about it but the values themselves.
#[derive(Debug, Clone, Copy, Default)]
struct Look {
    /// Bars instead of a line.
    bars: bool,
    /// Whether the smallest and largest values are marked.
    min_max: bool,
    /// The value the dashed line is drawn at.
    reference: Option<f64>,
    /// The bottom and top of the scale; `None` to fit the values.
    range: Option<(f64, f64)>,
}

impl Look {
    /// Returns the bottom and top of the scale for some values.
    fn scale(&self, values: &[f64]) -> (f64, f64) {
        if let Some(range) = self.range {
            return range;
        }

        // Bars stand on zero, so the scale has to hold it.
        let zero = self.bars.then_some(0.0);

        values
            .iter()
            .copied()
            .chain(self.reference)
            .chain(zero)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            })
    }

    /// Draws the values within a rectangle.  Nothing is drawn for no values, or in a rectangle
    /// too small to hold the margins.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `bounds` - Where to draw, including the room for the markers.
    /// * `ink` - The color of the line, bars, and markers.
    /// * `values` - The finite values, oldest first.
    fn paint(&self, p: &mut dyn Painter, bounds: Rect, ink: Color, values: &[f64]) {
        if values.is_empty() || bounds.w <= MARGIN * 2 || bounds.h <= MARGIN * 2 {
            return;
        }

        let area = Rect::new(
            bounds.x + MARGIN as i32,
            bounds.y + MARGIN as i32,
            bounds.w - MARGIN * 2,
            bounds.h - MARGIN * 2,
        );
        let (low, high) = self.scale(values);
        let y = |value: f64| {
            // Halved first, so that the widest scales stay finite.
            let span = high / 2.0 - low / 2.0;
            let fraction = if span > 0.0 {
                ((value / 2.0 - low / 2.0) / span).clamp(0.0, 1.0)
            } else {
                0.5
            };

            area.y + (area.h - 1) as i32 - (fraction * f64::from(area.h - 1)).round() as i32
        };

        if let Some(reference) = self.reference.filter(|r| (low..=high).contains(r)) {
            let line = y(reference);

            for x in (0..area.w).step_by(DASH as usize * 2) {
                let dash = DASH.min(area.w - x);

                p.fill_rect(Rect::new(area.x + x as i32, line, dash, 1), MID);
            }
        }

        let points = if self.bars {
            Self::paint_bars(p, area, ink, values, &y)
        } else {
            Self::paint_line(p, area, ink, values, &y)
        };

        if self.min_max {
            let smallest = values.iter().copied().fold(f64::INFINITY, f64::min);
            let largest = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);

            for extreme in [smallest, largest] {
                if let Some(at) = values.iter().position(|&v| v == extreme) {
                    let at = points[at];

                    p.rect(Rect::new(at.x - 3, at.y - 3, 7, 7), ink);
                }
            }
        }

        if let Some(&last) = points.last() {
            // A 4 pixel dot: a square without its corners.
            p.fill_rect(Rect::new(last.x - 1, last.y - 2, 2, 4), ink);
            p.fill_rect(Rect::new(last.x - 2, last.y - 1, 4, 2), ink);
        }
    }

    /// Draws the line, and returns where each value is on it.
    fn paint_line(
        p: &mut dyn Painter,
        area: Rect,
        ink: Color,
        values: &[f64],
        y: &dyn Fn(f64) -> i32,
    ) -> Vec<Point> {
        let steps = values.len() - 1;
        let width = f64::from(area.w - 1);
        let points: Vec<Point> = values
            .iter()
            .enumerate()
            .map(|(i, &value)| {
                // A single value is the last one, so it goes at the right.
                let along = if steps == 0 {
                    1.0
                } else {
                    i as f64 / steps as f64
                };

                point(area.x + (width * along).round() as i32, y(value))
            })
            .collect();

        for pair in points.windows(2) {
            p.line(pair[0], pair[1], ink);
        }

        points
    }

    /// Draws a bar for each value, from zero or the edge of the scale nearest it, and returns
    /// where each bar ends.
    fn paint_bars(
        p: &mut dyn Painter,
        area: Rect,
        ink: Color,
        values: &[f64],
        y: &dyn Fn(f64) -> i32,
    ) -> Vec<Point> {
        let pitch = f64::from(area.w) / values.len() as f64;
        let width = (pitch as u32).saturating_sub(2).max(1);
        // `y` keeps zero on the scale.
        let base = y(0.0);

        values
            .iter()
            .enumerate()
            .map(|(i, &value)| {
                let x = area.x + (pitch * i as f64) as i32;
                let end = y(value);
                let height = base.abs_diff(end) + 1;

                p.fill_rect(Rect::new(x, base.min(end), width, height), ink);
                point(x + (width / 2) as i32, end)
            })
            .collect()
    }
}

/// Returns the numbers in a text such as `3, 5.5 4`, and whether every entry was one.
fn parse(text: &str) -> (Vec<f64>, bool) {
    let mut all = true;
    let values = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|entry| !entry.is_empty())
        .filter_map(|entry| {
            let value = entry.parse::<f64>().ok().filter(|v| v.is_finite());

            all &= value.is_some();
            value
        })
        .collect();

    (values, all)
}

/// Orders a scale's ends, or returns `None` when either is not finite.
fn ordered((a, b): (f64, f64)) -> Option<(f64, f64)> {
    (a.is_finite() && b.is_finite()).then(|| (a.min(b), a.max(b)))
}

/// A word-sized trend line or bars.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::sparkline::Sparkline;
///
/// let orders = Sparkline::new([3.0, 5.0, 4.0, 6.0, 8.0]).min_max(true);
///
/// assert_eq!(orders.get_values().len(), 5);
/// ```
#[derive(Debug)]
pub struct Sparkline {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The finite values, oldest first.
    values: Vec<f64>,
    /// How they are drawn.
    look: Look,
}

impl Sparkline {
    /// Creates a line through some values, 175 by 29 pixels at the upper left-hand corner of its
    /// parent, scaled to fit them.
    ///
    /// # Arguments
    ///
    /// * `values` - The values, oldest first; see [`Sparkline::set_values`].
    ///
    /// # Returns
    ///
    /// The new sparkline.
    pub fn new(values: impl IntoIterator<Item = f64>) -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(EventMask::NONE);

        let mut sparkline = Self {
            core,
            values: Vec::new(),
            look: Look::default(),
        };

        sparkline.set_values(values);
        sparkline
    }

    /// Sets whether the values are bars instead of a line.
    ///
    /// # Arguments
    ///
    /// * `bars` - `true` for bars; see [`Sparkline::set_bars`].
    ///
    /// # Returns
    ///
    /// The sparkline, for chaining.
    #[must_use]
    pub fn bars(mut self, bars: bool) -> Self {
        self.set_bars(bars);
        self
    }

    /// Sets whether the smallest and largest values are marked.
    ///
    /// # Arguments
    ///
    /// * `min_max` - `true` to mark them.
    ///
    /// # Returns
    ///
    /// The sparkline, for chaining.
    #[must_use]
    pub fn min_max(mut self, min_max: bool) -> Self {
        self.set_min_max(min_max);
        self
    }

    /// Draws a dashed line at a value, such as a target or an average.
    ///
    /// # Arguments
    ///
    /// * `reference` - The value; see [`Sparkline::set_reference`].
    ///
    /// # Returns
    ///
    /// The sparkline, for chaining.
    #[must_use]
    pub fn reference(mut self, reference: f64) -> Self {
        self.set_reference(Some(reference));
        self
    }

    /// Sets a fixed scale, so that several sparklines can be compared.
    ///
    /// # Arguments
    ///
    /// * `low` - The value at the bottom.
    /// * `high` - The value at the top.
    ///
    /// # Returns
    ///
    /// The sparkline, for chaining.
    #[must_use]
    pub fn range(mut self, low: f64, high: f64) -> Self {
        self.set_range(Some((low, high)));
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
    /// The sparkline, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height, which the line fills.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The sparkline, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the values.
    ///
    /// # Returns
    ///
    /// The values, oldest first.
    pub fn get_values(&self) -> &[f64] {
        &self.values
    }

    /// Replaces the values.  Those that are not finite are left out.
    ///
    /// # Arguments
    ///
    /// * `values` - The values, oldest first.
    pub fn set_values(&mut self, values: impl IntoIterator<Item = f64>) {
        self.values = values.into_iter().filter(|v| v.is_finite()).collect();
        self.set_invalidated(true);
    }

    /// Returns whether the values are bars.
    ///
    /// # Returns
    ///
    /// `true` for bars, `false` for a line.
    pub fn is_bars(&self) -> bool {
        self.look.bars
    }

    /// Sets whether the values are bars instead of a line.  Bars stand on zero, or on the edge
    /// of a [range](Sparkline::set_range) that does not hold it.
    ///
    /// # Arguments
    ///
    /// * `bars` - `true` for bars.
    pub fn set_bars(&mut self, bars: bool) {
        self.look.bars = bars;
        self.set_invalidated(true);
    }

    /// Returns whether the smallest and largest values are marked.
    ///
    /// # Returns
    ///
    /// `true` when they are.
    pub fn has_min_max(&self) -> bool {
        self.look.min_max
    }

    /// Sets whether the first smallest and the first largest value are marked with an open
    /// square.
    ///
    /// # Arguments
    ///
    /// * `min_max` - `true` to mark them.
    pub fn set_min_max(&mut self, min_max: bool) {
        self.look.min_max = min_max;
        self.set_invalidated(true);
    }

    /// Returns the value of the dashed line.
    ///
    /// # Returns
    ///
    /// The value, or `None` when there is no line.
    pub fn get_reference(&self) -> Option<f64> {
        self.look.reference
    }

    /// Sets the value of the dashed line.  A scale that fits the values also fits it; a
    /// [fixed one](Sparkline::set_range) that does not hold it leaves the line out.  `None`, or
    /// a value that is not finite, removes it.
    ///
    /// # Arguments
    ///
    /// * `reference` - The value.
    pub fn set_reference(&mut self, reference: Option<f64>) {
        self.look.reference = reference.filter(|r| r.is_finite());
        self.set_invalidated(true);
    }

    /// Returns the fixed scale.
    ///
    /// # Returns
    ///
    /// The values at the bottom and top, or `None` when the scale fits the values.
    pub fn get_range(&self) -> Option<(f64, f64)> {
        self.look.range
    }

    /// Sets a fixed scale.  Values outside it are drawn at its edge.  Ends given in the wrong
    /// order are swapped; `None`, or an end that is not finite, fits the scale to the values.
    ///
    /// # Arguments
    ///
    /// * `range` - The values at the bottom and top.
    pub fn set_range(&mut self, range: Option<(f64, f64)>) {
        self.look.range = range.and_then(ordered);
        self.set_invalidated(true);
    }

    /// Makes a painter that draws a table's cells the way this sparkline looks, for
    /// [`TableView::cell_painter`](pushrod_widgets::table_view::TableView::cell_painter).  It
    /// takes each cell's values from its text, numbers separated by commas or spaces, and
    /// ignores this sparkline's own values, position, and size.  Entries that are not numbers
    /// are left out.  In a row taller than 29 pixels the line is 29 high, in the middle.
    ///
    /// # Returns
    ///
    /// The painter.
    pub fn cell_painter(
        &self,
    ) -> impl Fn(&mut dyn Painter, Rect, &str, Color) + Send + Sync + UnwindSafe + RefUnwindSafe + use<>
    {
        let look = self.look;

        move |p, area, text, ink| {
            let height = area.h.min(HEIGHT);
            let middle = Rect::new(
                area.x,
                area.y + ((area.h - height) / 2) as i32,
                area.w,
                height,
            );

            look.paint(p, middle, ink, &parse(text).0);
        }
    }

    /// Returns what a screen reader says of the values.
    fn summary(&self) -> String {
        let (Some(first), Some(last)) = (self.values.first(), self.values.last()) else {
            return "no values".to_string();
        };
        let smallest = self.values.iter().copied().fold(f64::INFINITY, f64::min);
        let largest = self
            .values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);

        format!("first {first}, last {last}, minimum {smallest}, maximum {largest}")
    }
}

impl Widget for Sparkline {
    /// Returns the sparkline's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the sparkline's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Lists the widget's properties: the core properties, then its own.  `reference` is listed
    /// only when set.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let values: Vec<String> = self.values.iter().map(f64::to_string).collect();
        let range = self
            .look
            .range
            .map_or_else(String::new, |(low, high)| format!("{low}, {high}"));

        list.push(Property::text("values", values.join(", ")));
        list.push(Property::bool("bars", self.look.bars));
        list.push(Property::bool("min_max", self.look.min_max));

        if let Some(reference) = self.look.reference {
            list.push(Property::float("reference", reference));
        }

        list.push(Property::text("range", range));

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
    /// Returns [`Error::Property`] if there is no such property, or the value is the wrong kind,
    /// `values` holds something that is not a number, or `range` is neither empty nor two
    /// numbers.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "values" => {
                let (values, all) = parse(expect_text(name, value)?);

                if !all {
                    return Err(Error::property("values", "must be numbers"));
                }

                track(self, |w| w.set_values(values))
            }
            "bars" => {
                let bars = expect_bool(name, value)?;

                track(self, |w| w.set_bars(bars))
            }
            "min_max" => {
                let min_max = expect_bool(name, value)?;

                track(self, |w| w.set_min_max(min_max))
            }
            // Not listed until set, so `track` can't tell whether it changed.
            "reference" => {
                let before = self.look.reference;

                self.set_reference(Some(expect_float(name, value)?));
                Ok(self.look.reference != before)
            }
            "range" => {
                let range = match parse(expect_text(name, value)?) {
                    (ends, true) if ends.is_empty() => None,
                    (ends, true) if ends.len() == 2 => Some((ends[0], ends[1])),
                    _ => return Err(Error::property("range", "must be empty or two numbers")),
                };

                track(self, |w| w.set_range(range))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the widget to a screen reader.
    ///
    /// # Returns
    ///
    /// A picture whose description ends with the first, last, smallest, and largest values.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Image);
        let summary = self.summary();

        info.description = if info.description.is_empty() {
            summary
        } else {
            format!("{}: {summary}", info.description)
        };

        info
    }

    /// Draws the background, then the reference line, the line or bars, and the markers.  Colors
    /// set with [`Widget::set_style`] override the background and the line (`foreground`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the sparkline.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let bounds = self.get_size();

        paint::fill(p, appearance.background.unwrap_or_else(|| self.get_color()));
        self.look
            .paint(p, Rect::new(0, 0, bounds.w, bounds.h), ink, &self.values);
    }
}
