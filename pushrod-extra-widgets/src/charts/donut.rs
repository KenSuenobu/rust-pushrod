// Charts: donut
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

//! The donut chart: shares of a whole as slices of a ring, with a legend.

use std::f64::consts::TAU;

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{VisualState, Widget, WidgetCore};

use super::SliceClicked;
use super::draw::{self, Fill, LEGEND_FONT, SWATCH};

/// The width of a new donut chart, as in the mockup.
const WIDTH: u32 = 330;

/// The height of a new donut chart, as in the mockup.
const HEIGHT: u32 = 210;

/// The space around the ring.
const MARGIN: u32 = 20;

/// The room kept for the legend, right of the ring.
const LEGEND_WIDTH: u32 = 120;

/// The space between the ring and the legend's swatches.
const LEGEND_GAP: i32 = 15;

/// The distance from one legend row to the next.
const LEGEND_PITCH: u32 = 26;

/// The radius of the hole, as a share of the ring's: 40 of 85 pixels in the mockup.
const HOLE: f64 = 40.0 / 85.0;

/// The smallest ring that is drawn.
const MIN_DIAMETER: u32 = 16;

/// The properties a form file can give a donut chart.
pub(crate) const DONUT_PROPERTY_NAMES: [&str; 3] = ["slices", "legend", "table"];

/// The events a donut chart emits, for the registry.
pub(crate) const DONUT_CHART_EVENTS: &[EventInfo] = &[EventInfo::new(
    "SliceClicked",
    "The user clicked a slice.",
    EventKind::Custom,
    &[
        PayloadField::new("id", "WidgetId"),
        PayloadField::new("index", "usize"),
    ],
)
.default_event()
.with_callback("on_slice_click")];

/// Where the ring is, in the chart's own coordinates.
#[derive(Debug, Clone, Copy)]
struct Ring {
    /// The left edge of the square around the ring.
    left: i32,
    /// The top edge of the square around the ring.
    top: i32,
    /// The side of that square.
    diameter: i32,
}

impl Ring {
    /// Returns the slice that owns a pixel, or `None` for a pixel off the ring or on the white
    /// line between two slices.
    ///
    /// # Arguments
    ///
    /// * `at` - The pixel.
    /// * `ends` - Where each slice ends, as a share of the turn from the top.
    /// * `rays` - The direction of each line between two slices.
    fn slice_at(&self, at: Point, ends: &[f64], rays: &[(f64, f64)]) -> Option<usize> {
        let outer = f64::from(self.diameter) / 2.0;
        let inner = outer * HOLE;
        let dx = f64::from(at.x - self.left) + 0.5 - outer;
        let dy = f64::from(at.y - self.top) + 0.5 - outer;
        let distance = dx * dx + dy * dy;

        if distance > outer * outer || distance < inner * inner {
            return None;
        }

        // The line between two slices is two pixels wide.
        if rays
            .iter()
            .any(|(ux, uy)| dx * ux + dy * uy > 0.0 && (dx * uy - dy * ux).abs() < 1.0)
        {
            return None;
        }

        // Clockwise from the top, where the first slice starts.
        let turn = dx.atan2(-dy).rem_euclid(TAU) / TAU;

        ends.iter()
            .position(|&end| turn < end)
            .or_else(|| ends.iter().rposition(|&end| end > 0.0))
    }
}

/// A ring of slices that shows the shares of a whole, with a legend.  See the
/// [module documentation](super).
///
/// Each slice gets a different fill (solid, dark, light, dithered), so they can be told apart
/// without color, and the legend gives each slice's label and its share in percent.
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::charts::DonutChart;
///
/// let sales = DonutChart::new()
///     .slice("Hardware", 45.0)
///     .slice("Software", 30.0)
///     .slice("Support", 25.0);
///
/// assert_eq!(sales.get_slices().len(), 3);
/// ```
#[derive(Debug)]
pub struct DonutChart {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// Each slice's label and value.
    slices: Vec<(String, f64)>,
    /// Whether the legend is drawn.
    legend: bool,
    /// Whether the values are shown as a table instead of the ring.
    table: bool,
    /// The slice under the pointer.
    hover: Option<usize>,
}

impl Default for DonutChart {
    /// Creates a donut chart with no slices; see [`DonutChart::new`].
    ///
    /// # Returns
    ///
    /// The new chart.
    fn default() -> Self {
        Self::new()
    }
}

impl DonutChart {
    /// Creates a donut chart with no slices and a legend, 330 by 210 pixels at the upper
    /// left-hand corner of its parent.
    ///
    /// # Returns
    ///
    /// The new chart.
    pub fn new() -> Self {
        let mut core = WidgetCore::new(point(0, 0), size(WIDTH, HEIGHT));

        core.set_event_mask(
            EventMask::POINTER_BUTTONS | EventMask::POINTER_MOTION | EventMask::HOVER,
        );

        let mut chart = Self {
            core,
            slices: Vec::new(),
            legend: true,
            table: false,
            hover: None,
        };

        chart.set_color(Color::WHITE);
        chart
    }

    /// Adds a slice after those there are.
    ///
    /// # Arguments
    ///
    /// * `label` - The slice's name, shown in the legend.
    /// * `value` - The slice's value; see [`DonutChart::add_slice`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn slice(mut self, label: impl Into<String>, value: f64) -> Self {
        self.add_slice(label, value);
        self
    }

    /// Sets whether the legend is drawn.
    ///
    /// # Arguments
    ///
    /// * `legend` - `true` to draw it; see [`DonutChart::set_legend`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn legend(mut self, legend: bool) -> Self {
        self.set_legend(legend);
        self
    }

    /// Sets whether the values are shown as a table.
    ///
    /// # Arguments
    ///
    /// * `table` - `true` for the table; see [`DonutChart::set_table`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn table(mut self, table: bool) -> Self {
        self.set_table(table);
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
    /// The chart, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The ring is as large as the height allows, with the legend
    /// on its right.
    ///
    /// # Arguments
    ///
    /// * `width` - Width in pixels.
    /// * `height` - Height in pixels.
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.set_size(size(width, height));
        self
    }

    /// Returns the slices.
    ///
    /// # Returns
    ///
    /// Each slice's label and value, the first slice first.
    pub fn get_slices(&self) -> &[(String, f64)] {
        &self.slices
    }

    /// Adds a slice after those there are.  The first slice starts at the top, and the others
    /// follow clockwise.
    ///
    /// # Arguments
    ///
    /// * `label` - The slice's name, shown in the legend.
    /// * `value` - The slice's value.  One that is negative or not finite counts as zero, and
    ///   has no slice.
    pub fn add_slice(&mut self, label: impl Into<String>, value: f64) {
        let value = if value.is_finite() {
            value.max(0.0)
        } else {
            0.0
        };

        self.slices.push((label.into(), value));
        self.forget_hover();
        self.set_invalidated(true);
    }

    /// Removes every slice.
    pub fn clear_slices(&mut self) {
        self.slices.clear();
        self.forget_hover();
        self.set_invalidated(true);
    }

    /// Returns whether the legend is drawn.
    ///
    /// # Returns
    ///
    /// `true` when it is.
    pub fn has_legend(&self) -> bool {
        self.legend
    }

    /// Sets whether the legend is drawn: a swatch of each slice's fill, with its label and its
    /// share in percent.  Without it, the ring is in the middle of the chart.
    ///
    /// # Arguments
    ///
    /// * `legend` - `true` to draw it.
    pub fn set_legend(&mut self, legend: bool) {
        self.legend = legend;
        self.forget_hover();
        self.set_invalidated(true);
    }

    /// Returns whether the values are shown as a table.
    ///
    /// # Returns
    ///
    /// `true` for the table, `false` for the ring.
    pub fn is_table(&self) -> bool {
        self.table
    }

    /// Sets whether the values are shown as a table instead of the ring: a row for each slice,
    /// with its label, value, and share.  Use it for users who read values better than shapes.
    ///
    /// # Arguments
    ///
    /// * `table` - `true` for the table.
    pub fn set_table(&mut self, table: bool) {
        self.table = table;
        self.forget_hover();
        self.set_invalidated(true);
    }

    /// Forgets the slice under the pointer, and its tooltip.
    fn forget_hover(&mut self) {
        if self.hover.take().is_some() {
            self.set_tooltip("");
        }
    }

    /// Returns the sum of the values.
    fn total(&self) -> f64 {
        self.slices.iter().map(|(_, value)| value).sum()
    }

    /// Returns a slice's share as text, such as `45%`.
    fn percent(&self, index: usize) -> String {
        let total = self.total();
        let share = match self.slices.get(index) {
            Some((_, value)) if total > 0.0 => value / total * 100.0,
            _ => 0.0,
        };

        format!("{share:.0}%")
    }

    /// Returns where each slice ends, as a share of the turn from the top, or `None` when there
    /// is nothing to draw.
    fn ends(&self) -> Option<Vec<f64>> {
        let total = self.total();
        let mut sum = 0.0;

        (total > 0.0 && total.is_finite()).then(|| {
            self.slices
                .iter()
                .map(|(_, value)| {
                    sum += value;
                    sum / total
                })
                .collect()
        })
    }

    /// Returns the direction of the line at the start of each slice, or none for a single slice,
    /// which has no neighbor.
    fn rays(&self, ends: &[f64]) -> Vec<(f64, f64)> {
        let mut start = 0.0;
        let rays: Vec<(f64, f64)> = ends
            .iter()
            .filter_map(|&end| {
                let angle = start * TAU;
                let ray = (end > start).then(|| (angle.sin(), -angle.cos()));

                start = end;
                ray
            })
            .collect();

        if rays.len() > 1 { rays } else { Vec::new() }
    }

    /// Returns where the ring goes, or `None` when the chart is too small for one.
    fn ring(&self) -> Option<Ring> {
        let bounds = self.get_size();
        let legend = if self.legend { LEGEND_WIDTH } else { 0 };
        let diameter = bounds
            .h
            .saturating_sub(MARGIN * 2)
            .min(bounds.w.saturating_sub(MARGIN * 2 + legend));

        (diameter >= MIN_DIAMETER).then(|| Ring {
            left: if self.legend {
                MARGIN as i32
            } else {
                ((bounds.w - diameter) / 2) as i32
            },
            top: ((bounds.h - diameter) / 2) as i32,
            diameter: diameter as i32,
        })
    }

    /// Returns the slice at a point of the chart, or `None` off the ring or in the table.
    fn slice_at(&self, at: Point) -> Option<usize> {
        if self.table {
            return None;
        }

        let ends = self.ends()?;

        self.ring()?.slice_at(at, &ends, &self.rays(&ends))
    }

    /// Returns what the tooltip says of a slice, such as `Hardware: 45 (45%)`.
    fn tip(&self, index: usize) -> String {
        self.slices
            .get(index)
            .map(|(label, value)| format!("{label}: {value} ({})", self.percent(index)))
            .unwrap_or_default()
    }

    /// Notes the slice under the pointer, and makes its value the tooltip.
    fn set_hover(&mut self, hover: Option<usize>) {
        if hover != self.hover {
            self.hover = hover;

            let tip = hover.map(|index| self.tip(index)).unwrap_or_default();

            self.set_tooltip(&tip);
        }
    }

    /// Returns what a screen reader says of the chart: every slice's label, value, and share.
    fn summary(&self) -> String {
        if self.slices.is_empty() {
            return "Donut chart: no values".to_string();
        }

        let slices: Vec<String> = self
            .slices
            .iter()
            .enumerate()
            .map(|(index, (label, value))| format!("{label} {value} ({})", self.percent(index)))
            .collect();

        format!("Donut chart: {}", slices.join(", "))
    }

    /// Draws the ring, a row of pixels at a time.
    fn paint_ring(&self, p: &mut dyn Painter, ring: &Ring, ink: Color, paper: Color) {
        let Some(ends) = self.ends() else {
            return;
        };
        let rays = self.rays(&ends);
        let count = self.slices.len();
        let right = ring.left + ring.diameter;

        for y in ring.top..ring.top + ring.diameter {
            // The slice of the pixels not drawn yet, and where they start.
            let mut run: Option<(i32, usize)> = None;

            // One column more than the ring has, to draw the last run.
            for x in ring.left..=right {
                let here = (x < right)
                    .then(|| ring.slice_at(point(x, y), &ends, &rays))
                    .flatten();

                if run.map(|(_, slice)| slice) == here {
                    continue;
                }

                if let Some((start, slice)) = run {
                    let pixels = Rect::new(start, y, (x - start) as u32, 1);

                    Fill::for_slices(slice, count).paint(p, pixels, ink, paper);
                }

                run = here.map(|slice| (x, slice));
            }
        }
    }

    /// Draws the legend: a swatch, the label, and the share of each slice, right of the ring.
    fn paint_legend(&self, p: &mut dyn Painter, ring: &Ring, ink: Color, paper: Color) {
        let bounds = self.get_size();
        let appearance = self.style();
        let style = draw::text_style(&appearance, LEGEND_FONT, ink, TextJustify::Left);
        let count = self.slices.len();
        let height = (count as u32 * LEGEND_PITCH).saturating_sub(LEGEND_PITCH - SWATCH);
        let top = (bounds.h.saturating_sub(height) / 2) as i32;
        let left = ring.left + ring.diameter + LEGEND_GAP;
        let text_left = left + SWATCH as i32 + 7;

        for (index, (label, _)) in self.slices.iter().enumerate() {
            let y = top + (index as u32 * LEGEND_PITCH) as i32;
            let area = Rect::new(
                text_left,
                y - 2,
                (bounds.w as i32 - text_left - 4).max(0) as u32,
                SWATCH + 4,
            );
            let entry = format!("{label} {}", self.percent(index));

            draw::swatch(
                p,
                point(left, y),
                Fill::for_slices(index, count),
                ink,
                paper,
            );
            paint::text(p, area, &style, ink, &entry, Truncate::End);
        }
    }

    /// Returns the table's rows: each slice's label, value, and share.
    fn table_rows(&self) -> Vec<Vec<String>> {
        self.slices
            .iter()
            .enumerate()
            .map(|(index, (label, value))| {
                vec![label.clone(), value.to_string(), self.percent(index)]
            })
            .collect()
    }
}

/// Reads slices from a text with one `label: value` on each line.
///
/// # Errors
///
/// Returns [`Error::Property`] for a line without a colon, or whose value is not a number.
fn parse_slices(text: &str) -> Result<Vec<(String, f64)>> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (label, value) = line
                .rsplit_once(':')
                .ok_or_else(|| Error::property("slices", "each line must be `label: value`"))?;
            let value = value
                .trim()
                .parse::<f64>()
                .map_err(|_| Error::property("slices", "each value must be a number"))?;

            Ok((label.trim().to_string(), value))
        })
        .collect()
}

impl Widget for DonutChart {
    /// Returns the chart's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the chart's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Enables or disables the chart, and forgets the slice under the pointer: the pointer may
    /// leave while it hears nothing.
    ///
    /// # Arguments
    ///
    /// * `enabled` - `true` to enable it, `false` to disable it.
    fn set_enabled(&mut self, enabled: bool) {
        let mut state = self.state();

        state.set(VisualState::DISABLED, !enabled);
        self.forget_hover();
        self.set_state(state);
    }

    /// Lists the core properties, `slices`, `legend`, and `table`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let slices: Vec<String> = self
            .slices
            .iter()
            .map(|(label, value)| format!("{label}: {value}"))
            .collect();

        list.extend([
            Property::text("slices", slices.join("\n")),
            Property::bool("legend", self.legend),
            Property::bool("table", self.table),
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
    /// Returns [`Error::Property`] if there is no such property, the value is the wrong kind, or
    /// a line of `slices` is not `label: value`.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "slices" => {
                let slices = parse_slices(expect_text(name, value)?)?;

                track(self, |w| {
                    w.clear_slices();

                    for (label, value) in slices {
                        w.add_slice(label, value);
                    }
                })
            }
            "legend" => {
                let legend = expect_bool(name, value)?;

                track(self, |w| w.set_legend(legend))
            }
            "table" => {
                let table = expect_bool(name, value)?;

                track(self, |w| w.set_table(table))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the chart to a screen reader.
    ///
    /// # Returns
    ///
    /// A picture whose description lists every slice's label, value, and share.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Image);

        // The tooltip is the slice under the pointer, which the list already holds.
        info.description = self.summary();
        info
    }

    /// The chart takes no keyboard focus, so it has no focus outline.
    ///
    /// # Returns
    ///
    /// Always `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }

    /// Draws the background and border, then the ring and its legend, or the table.  Colors set
    /// with [`Widget::set_style`] override the background, the slices and text (`foreground`),
    /// and the border (`border_color`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the chart.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or_else(|| self.get_color());
        let bounds = self.get_size();

        paint::fill(p, paper);

        if self.table {
            let headings = ["Slice", "Value", "Share"].map(String::from);
            let area = Rect::new(0, 0, bounds.w, bounds.h);

            let rows = self.table_rows();

            draw::table(p, area, &appearance, ink, &headings, rows.len(), &|row| {
                rows[row].clone()
            });
        } else if let Some(ring) = self.ring() {
            self.paint_ring(p, &ring, ink, paper);

            if self.legend {
                self.paint_legend(p, &ring, ink, paper);
            }
        }

        paint::border(p, bounds, appearance.border_color.unwrap_or(ink), 1);
    }

    /// Makes the value of the slice under the pointer the tooltip, and reports a click on a
    /// slice.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the events and gives the chart's window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a click on a slice.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerMoved { position, .. } => {
                self.set_hover(self.slice_at(local(*position)));
                Propagation::Continue
            }
            Event::PointerExited { id } if *id == self.get_id() => {
                self.set_hover(None);
                Propagation::Continue
            }
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let Some(index) = self.slice_at(local(*position)) else {
                    return Propagation::Continue;
                };
                let clicked = SliceClicked {
                    id: self.get_id(),
                    index,
                };

                ctx.post(EventTarget::ApplicationOnly, clicked);
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mockup's donut: 45, 30, and 25 percent.
    fn sales() -> DonutChart {
        DonutChart::new()
            .slice("Hardware", 45.0)
            .slice("Software", 30.0)
            .slice("Support", 25.0)
    }

    #[test]
    fn the_ring_is_where_the_mockup_has_it() {
        let ring = sales().ring().unwrap();

        assert_eq!((ring.left, ring.top, ring.diameter), (20, 20, 170));
        assert_eq!(sales().legend(false).ring().unwrap().left, 80);
        assert!(DonutChart::new().size(30, 30).ring().is_none());
    }

    #[test]
    fn slices_start_at_the_top_and_go_clockwise() {
        let chart = sales();

        // Right of the top, right of the bottom, and left of the top.
        assert_eq!(chart.slice_at(point(150, 50)), Some(0));
        assert_eq!(chart.slice_at(point(90, 180)), Some(1));
        assert_eq!(chart.slice_at(point(40, 80)), Some(2));
        // The hole, a corner, the line where the first slice starts, and the legend.
        assert_eq!(chart.slice_at(point(105, 105)), None);
        assert_eq!(chart.slice_at(point(22, 22)), None);
        assert_eq!(chart.slice_at(point(105, 30)), None);
        assert_eq!(chart.slice_at(point(250, 100)), None);
    }

    #[test]
    fn a_single_slice_has_no_line_and_no_values_have_no_ring() {
        let whole = DonutChart::new().slice("All", 3.0);

        assert_eq!(whole.slice_at(point(105, 30)), Some(0));
        assert_eq!(whole.percent(0), "100%");

        let empty = DonutChart::new().slice("None", 0.0).slice("Bad", f64::NAN);

        assert_eq!(empty.slice_at(point(150, 50)), None);
        assert_eq!(empty.percent(0), "0%");
    }

    #[test]
    fn a_slice_of_nothing_is_skipped() {
        let chart = DonutChart::new()
            .slice("A", 1.0)
            .slice("Nothing", 0.0)
            .slice("B", 1.0);

        assert_eq!(chart.slice_at(point(150, 105)), Some(0));
        assert_eq!(chart.slice_at(point(60, 105)), Some(2));
        assert_eq!(chart.rays(&chart.ends().unwrap()).len(), 2);
    }

    #[test]
    fn slices_are_read_from_lines() {
        assert_eq!(
            parse_slices("Hardware: 45\n\nRatio 2:1: 3.5").unwrap(),
            [
                ("Hardware".to_string(), 45.0),
                ("Ratio 2:1".to_string(), 3.5)
            ]
        );
        assert!(parse_slices("Hardware").is_err());
        assert!(parse_slices("Hardware: many").is_err());
    }
}
