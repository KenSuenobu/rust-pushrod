// Charts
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

//! # Charts
//!
//! A [`Chart`] draws series of values over a row of categories, for a dashboard, a report, or a
//! monitor: [`LineSeries`], [`BarSeries`] (side by side or stacked), and [`AreaSeries`], in any
//! mix, with a value axis, gridlines, category labels, and a legend.  A [`DonutChart`] draws the
//! shares of a whole.  For a trend the size of a word, with no axes, use a
//! [`Sparkline`](crate::sparkline::Sparkline).
//!
//! ```text
//!  30 |              ●           Oct: 30 orders
//!  20 |    ●       /   ●--□
//!  10 |  ●   ●--□-□
//!   0 +------------------------
//!      Jun Jul Aug Sep Oct Nov
//! ```
//!
//! # Told apart without color
//!
//! Each line gets its own [`Marker`], filled or hollow, and each bar series, area, and slice its
//! own [`Fill`]: solid, dark, light, dithered, or hollow.  A chart printed in black and white, or
//! read by somebody who does not see colors apart, still shows which series is which.  A series
//! can also be given a color; the marker or fill stays.
//!
//! # The value axis
//!
//! The axis fits the values and always holds zero.  Its ticks are 1, 2, or 5 times a power of
//! ten apart, so the labels read 0, 10, 20 and not 0, 7.5, 15.  [`Chart::range`] sets the values
//! it must hold instead.
//!
//! # Long series
//!
//! A series with more values than the plot has pixel columns is reduced to one entry per column,
//! which keeps the column's smallest and largest values: a spike one value wide still shows.
//! 100,000 values draw in well under a frame.
//!
//! # Events
//!
//! | Input | What it does |
//! |---|---|
//! | Pointer over a point or a bar | posts [`PointHovered`], and makes the value the tooltip |
//! | Click on a point or a bar | posts [`PointClicked`] |
//! | Pointer over a slice | makes the value the tooltip |
//! | Click on a slice | posts [`SliceClicked`] |
//!
//! Receive them with [`ChartCallbacks`].  The tooltip is the widget's own
//! ([`Widget::tooltip`]), so it appears once the engine has a tooltip box
//! (`Engine::set_tooltip_box`), after the pointer rests.
//!
//! # A picture file
//!
//! `Engine::render_to_image` renders a chart, like any widget, to an image that
//! `Image::save_png` writes as a PNG file.
//!
//! # For a screen reader
//!
//! The description lists every series and its values.  [`Chart::set_table`] shows the values as
//! a table instead of a drawing.
//!
//! # Examples
//!
//! ```rust
//! use pushrod::engine::Engine;
//! use pushrod::geometry::size;
//! use pushrod_extra_widgets::charts::{BarSeries, Chart, ChartCallbacks, LineSeries};
//!
//! let mut engine: Engine<Option<(usize, usize)>> = Engine::new(size(400, 260), 30);
//! let orders = engine.add_widget(
//!     Chart::new()
//!         .categories(["Jun", "Jul", "Aug"])
//!         .series(BarSeries::new("returns", [8.0, 10.0, 14.0]))
//!         .series(LineSeries::new("orders", [12.0, 18.0, 15.0]))
//!         .at(10, 10),
//! );
//!
//! engine.on_point_click(orders, |clicked, _ui, _id, series, index| {
//!     *clicked = Some((series, index));
//! });
//! ```

mod donut;
mod draw;
mod scale;

pub use donut::DonutChart;
pub(crate) use donut::{DONUT_CHART_EVENTS, DONUT_PROPERTY_NAMES};
pub use draw::{Fill, Marker};

use pushrod::accessibility::{AccessInfo, Role};
use pushrod::color::Color;
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::{Event, EventCtx, EventKind, EventMask, EventTarget, Propagation};
use pushrod::geometry::{Point, Rect, point, size};
use pushrod::input::MouseButton;
use pushrod::paint::{self, Painter, TextJustify, Truncate};
use pushrod::properties::{
    Property, core_properties, expect_bool, expect_text, set_core_property, track,
};
use pushrod::registry::{EventInfo, PayloadField, PropertyValue};
use pushrod::widget::{VisualState, Widget, WidgetCore, WidgetId};

use draw::{AXIS_FONT, GRID, LABEL, LEGEND_FONT, SWATCH};
use scale::Ticks;

/// The width of a new chart, as in the mockup.
const WIDTH: u32 = 330;

/// The height of a new chart, as in the mockup.
const HEIGHT: u32 = 210;

/// The space above the plot.
const TOP: u32 = 20;

/// The space right of the plot.
const RIGHT: u32 = 20;

/// The space under the plot, which holds the category labels.
const BOTTOM: u32 = 40;

/// The room the legend adds under the category labels.
const LEGEND_HEIGHT: u32 = 22;

/// The least space left of the plot, which holds the value labels.
const LEFT: u32 = 40;

/// The width kept for each character of a label, where no painter is at hand to measure it.
const CHARACTER: u32 = 7;

/// The height of the plot for each step of the value axis, at most.
const TICK_PITCH: u32 = 40;

/// The smallest plot that is drawn, on each side.
const MIN_PLOT: u32 = 8;

/// The least distance between two markers of a line.
const MARKER_PITCH: f64 = 12.0;

/// How far from a point, on each axis, the pointer still counts as on it.
const REACH: i32 = 5;

/// The most values of a series a screen reader is told one by one.
const SPOKEN: usize = 50;

/// The third line color, after black and the labels' dark gray.
const MID: Color = Color::RGB(150, 150, 150);

/// The properties a form file can give a chart.
pub(crate) const PROPERTY_NAMES: [&str; 8] = [
    "categories",
    "lines",
    "bars",
    "areas",
    "stacked",
    "legend",
    "table",
    "range",
];

/// The fields of [`PointClicked`] and [`PointHovered`], for the registry.
const POINT_FIELDS: &[PayloadField] = &[
    PayloadField::new("id", "WidgetId"),
    PayloadField::new("series", "usize"),
    PayloadField::new("index", "usize"),
];

/// The events a chart emits, for the registry.
pub(crate) const CHART_EVENTS: &[EventInfo] = &[
    EventInfo::new(
        "PointClicked",
        "The user clicked a point or a bar.",
        EventKind::Custom,
        POINT_FIELDS,
    )
    .default_event()
    .with_callback("on_point_click"),
    EventInfo::new(
        "PointHovered",
        "The pointer came over a point or a bar.",
        EventKind::Custom,
        POINT_FIELDS,
    )
    .with_callback("on_point_hover"),
];

/// Payload of the custom event posted when the user clicks a point or a bar of a [`Chart`].
/// Receive it with [`ChartCallbacks::on_point_click`], or with
/// `Engine::on_custom::<PointClicked, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointClicked {
    /// The chart.
    pub id: WidgetId,
    /// The series, counted from 0 in the order they were added.
    pub series: usize,
    /// The value within the series, counted from 0.
    pub index: usize,
}

/// Payload of the custom event posted when the pointer comes over a point or a bar of a
/// [`Chart`]; it is not posted again until the pointer is over another one.  Receive it with
/// [`ChartCallbacks::on_point_hover`], or with `Engine::on_custom::<PointHovered, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointHovered {
    /// The chart.
    pub id: WidgetId,
    /// The series, counted from 0 in the order they were added.
    pub series: usize,
    /// The value within the series, counted from 0.
    pub index: usize,
}

/// Payload of the custom event posted when the user clicks a slice of a [`DonutChart`].  Receive
/// it with [`ChartCallbacks::on_slice_click`], or with `Engine::on_custom::<SliceClicked, _>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceClicked {
    /// The donut chart.
    pub id: WidgetId,
    /// The slice, counted from 0 in the order they were added.
    pub index: usize,
}

/// Registers chart callbacks, which get the point or slice, on an [`Engine`].
pub trait ChartCallbacks<S> {
    /// Registers a callback that runs each time the user clicks a point or a bar of a chart.
    ///
    /// # Arguments
    ///
    /// * `id` - The chart.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the chart's ID, the
    ///   series, and the value's index within it.
    fn on_point_click<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static;

    /// Registers a callback that runs each time the pointer comes over a point or a bar of a
    /// chart: use it to show the value somewhere else, such as a status bar.
    ///
    /// # Arguments
    ///
    /// * `id` - The chart.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the chart's ID, the
    ///   series, and the value's index within it.
    fn on_point_hover<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static;

    /// Registers a callback that runs each time the user clicks a slice of a donut chart.
    ///
    /// # Arguments
    ///
    /// * `id` - The donut chart.
    /// * `callback` - Called with the application state, a [`Ui`] handle, the chart's ID, and
    ///   the slice.
    fn on_slice_click<F>(&mut self, id: WidgetId, callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static;
}

impl<S: 'static> ChartCallbacks<S> for Engine<S> {
    /// See [`ChartCallbacks::on_point_click`].
    ///
    /// # Arguments
    ///
    /// * `id` - The chart.
    /// * `callback` - The callback.
    fn on_point_click<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static,
    {
        self.on_custom::<PointClicked, _>(move |state, ui, _source, clicked| {
            if clicked.id == id {
                callback(state, ui, id, clicked.series, clicked.index);
            }
        });
    }

    /// See [`ChartCallbacks::on_point_hover`].
    ///
    /// # Arguments
    ///
    /// * `id` - The chart.
    /// * `callback` - The callback.
    fn on_point_hover<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize, usize) + 'static,
    {
        self.on_custom::<PointHovered, _>(move |state, ui, _source, hovered| {
            if hovered.id == id {
                callback(state, ui, id, hovered.series, hovered.index);
            }
        });
    }

    /// See [`ChartCallbacks::on_slice_click`].
    ///
    /// # Arguments
    ///
    /// * `id` - The donut chart.
    /// * `callback` - The callback.
    fn on_slice_click<F>(&mut self, id: WidgetId, mut callback: F)
    where
        F: FnMut(&mut S, &mut Ui<S>, WidgetId, usize) + 'static,
    {
        self.on_custom::<SliceClicked, _>(move |state, ui, _source, clicked| {
            if clicked.id == id {
                callback(state, ui, id, clicked.index);
            }
        });
    }
}

/// Keeps the values that are finite.
fn finite(values: impl IntoIterator<Item = f64>) -> Vec<f64> {
    values.into_iter().filter(|v| v.is_finite()).collect()
}

/// Values joined by a line, with a [`Marker`] on each.  Add it to a [`Chart`] with
/// [`Chart::series`].
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::charts::{LineSeries, Marker};
///
/// let orders = LineSeries::new("orders", [12.0, 18.0, 15.0]).marker(Marker::Diamond);
///
/// assert_eq!(orders.values(), [12.0, 18.0, 15.0]);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct LineSeries {
    /// The name, for the legend, the tooltip, and a screen reader.
    name: String,
    /// The finite values, the first category's first.
    values: Vec<f64>,
    /// The color of the line and its markers; `None` for the chart's own.
    color: Option<Color>,
    /// The marker; `None` for the one the chart gives it.
    marker: Option<Marker>,
}

impl LineSeries {
    /// Creates a line.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, for the legend, the tooltip (`Oct: 30 orders`), and a screen reader.
    /// * `values` - The values, the first category's first.  Those that are not finite are left
    ///   out.
    ///
    /// # Returns
    ///
    /// The new series.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: name.into(),
            values: finite(values),
            color: None,
            marker: None,
        }
    }

    /// Sets the color of the line and its markers.  Without one, the first line is black and the
    /// next ones gray.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The series, for chaining.
    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the marker drawn on each point.  Without one, the chart gives each line a different
    /// marker.
    ///
    /// # Arguments
    ///
    /// * `marker` - The marker.
    ///
    /// # Returns
    ///
    /// The series, for chaining.
    #[must_use]
    pub fn marker(mut self, marker: Marker) -> Self {
        self.marker = Some(marker);
        self
    }

    /// Returns the name.
    ///
    /// # Returns
    ///
    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the values.
    ///
    /// # Returns
    ///
    /// The values, the first category's first.
    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

/// Values drawn as bars that stand on zero, beside the bars of the chart's other bar series, or
/// on top of them in a [stacked](Chart::stacked) chart.  Add it to a [`Chart`] with
/// [`Chart::series`].
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::charts::{BarSeries, Fill};
///
/// let returns = BarSeries::new("returns", [8.0, 10.0, 14.0]).fill(Fill::Dithered);
///
/// assert_eq!(returns.name(), "returns");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct BarSeries {
    /// The name, for the legend, the tooltip, and a screen reader.
    name: String,
    /// The finite values, the first category's first.
    values: Vec<f64>,
    /// The color of the bars; `None` for the chart's own.
    color: Option<Color>,
    /// The fill; `None` for the one the chart gives it.
    fill: Option<Fill>,
}

impl BarSeries {
    /// Creates a series of bars.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, for the legend, the tooltip, and a screen reader.
    /// * `values` - The values, the first category's first.  Those that are not finite are left
    ///   out.
    ///
    /// # Returns
    ///
    /// The new series.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: name.into(),
            values: finite(values),
            color: None,
            fill: None,
        }
    }

    /// Sets the color of the bars and their outline, black without one.  The [`Fill`] says how
    /// much of it the inside of a bar gets.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The series, for chaining.
    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets how the bars are filled.  Without one, the chart gives each bar series a different
    /// fill.
    ///
    /// # Arguments
    ///
    /// * `fill` - The fill.
    ///
    /// # Returns
    ///
    /// The series, for chaining.
    #[must_use]
    pub fn fill(mut self, fill: Fill) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Returns the name.
    ///
    /// # Returns
    ///
    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the values.
    ///
    /// # Returns
    ///
    /// The values, the first category's first.
    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

/// Values joined by a line, with the area between the line and zero filled.  Add it to a
/// [`Chart`] with [`Chart::series`].
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::charts::AreaSeries;
///
/// let load = AreaSeries::new("load", [0.4, 0.7, 0.5]);
///
/// assert_eq!(load.values().len(), 3);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct AreaSeries {
    /// The name, for the legend, the tooltip, and a screen reader.
    name: String,
    /// The finite values, the first category's first.
    values: Vec<f64>,
    /// The color of the area and its line; `None` for the chart's own.
    color: Option<Color>,
    /// The fill; `None` for the one the chart gives it.
    fill: Option<Fill>,
}

impl AreaSeries {
    /// Creates an area.
    ///
    /// # Arguments
    ///
    /// * `name` - The name, for the legend, the tooltip, and a screen reader.
    /// * `values` - The values, the first category's first.  Those that are not finite are left
    ///   out.
    ///
    /// # Returns
    ///
    /// The new series.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        Self {
            name: name.into(),
            values: finite(values),
            color: None,
            fill: None,
        }
    }

    /// Sets the color of the area and the line above it, black without one.  The [`Fill`] says
    /// how much of it the area gets.
    ///
    /// # Arguments
    ///
    /// * `color` - The color.
    ///
    /// # Returns
    ///
    /// The series, for chaining.
    #[must_use]
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets how the area is filled.  Without one, the chart gives each area a different fill.
    ///
    /// # Arguments
    ///
    /// * `fill` - The fill.
    ///
    /// # Returns
    ///
    /// The series, for chaining.
    #[must_use]
    pub fn fill(mut self, fill: Fill) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Returns the name.
    ///
    /// # Returns
    ///
    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the values.
    ///
    /// # Returns
    ///
    /// The values, the first category's first.
    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

/// One series of a [`Chart`]: a line, bars, or an area.  [`Chart::series`] takes any of the
/// three, so this is only needed to read a chart's series back.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Series {
    /// Values joined by a line.
    Line(LineSeries),
    /// Values drawn as bars.
    Bar(BarSeries),
    /// Values joined by a line over a filled area.
    Area(AreaSeries),
}

impl From<LineSeries> for Series {
    /// Wraps a line.
    ///
    /// # Arguments
    ///
    /// * `series` - The line.
    ///
    /// # Returns
    ///
    /// [`Series::Line`].
    fn from(series: LineSeries) -> Self {
        Series::Line(series)
    }
}

impl From<BarSeries> for Series {
    /// Wraps a series of bars.
    ///
    /// # Arguments
    ///
    /// * `series` - The bars.
    ///
    /// # Returns
    ///
    /// [`Series::Bar`].
    fn from(series: BarSeries) -> Self {
        Series::Bar(series)
    }
}

impl From<AreaSeries> for Series {
    /// Wraps an area.
    ///
    /// # Arguments
    ///
    /// * `series` - The area.
    ///
    /// # Returns
    ///
    /// [`Series::Area`].
    fn from(series: AreaSeries) -> Self {
        Series::Area(series)
    }
}

impl Series {
    /// Returns the name.
    ///
    /// # Returns
    ///
    /// The name the series was created with.
    pub fn name(&self) -> &str {
        match self {
            Series::Line(series) => &series.name,
            Series::Bar(series) => &series.name,
            Series::Area(series) => &series.name,
        }
    }

    /// Returns the values.
    ///
    /// # Returns
    ///
    /// The values, the first category's first.
    pub fn values(&self) -> &[f64] {
        match self {
            Series::Line(series) => &series.values,
            Series::Bar(series) => &series.values,
            Series::Area(series) => &series.values,
        }
    }

    /// Returns the values for modification.
    fn values_mut(&mut self) -> &mut Vec<f64> {
        match self {
            Series::Line(series) => &mut series.values,
            Series::Bar(series) => &mut series.values,
            Series::Area(series) => &mut series.values,
        }
    }

    /// Returns the color the series was given.
    fn color(&self) -> Option<Color> {
        match self {
            Series::Line(series) => series.color,
            Series::Bar(series) => series.color,
            Series::Area(series) => series.color,
        }
    }

    /// Returns what a screen reader calls the kind of series.
    fn kind(&self) -> &'static str {
        match self {
            Series::Line(_) => "line",
            Series::Bar(_) => "bars",
            Series::Area(_) => "area",
        }
    }

    /// Returns whether two series are of one kind.
    fn same_kind(&self, other: &Series) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// Where a chart's plot is, and how values map to it.
#[derive(Debug, Clone, Copy)]
struct Layout {
    /// The area between the axes.
    plot: Rect,
    /// The value axis.
    ticks: Ticks,
    /// How many values the plot's width is divided among; at least 1.
    slots: usize,
}

impl Layout {
    /// Returns the row of pixels a value is drawn on.
    fn y(&self, value: f64) -> i32 {
        let height = f64::from(self.plot.h);

        self.plot.y + self.plot.h as i32 - (self.ticks.fraction(value) * height).round() as i32
    }

    /// Returns the width each value has.
    fn slot(&self) -> f64 {
        f64::from(self.plot.w) / self.slots as f64
    }

    /// Returns the column of pixels in the middle of a value's slot.
    fn x(&self, index: usize) -> i32 {
        self.plot.x + ((index as f64 + 0.5) * self.slot()) as i32
    }

    /// Returns whether there are more values than pixel columns, so that each column stands for
    /// several.
    fn reduced(&self) -> bool {
        self.slots > self.plot.w as usize
    }

    /// Returns the slot a column of pixels is in, or `None` outside the plot.
    fn slot_at(&self, x: i32) -> Option<usize> {
        let offset = x - self.plot.x;

        (0..self.plot.w as i32)
            .contains(&offset)
            .then(|| ((f64::from(offset) / self.slot()) as usize).min(self.slots - 1))
    }
}

/// Line, bar, and area series over a row of categories, with a value axis, gridlines, and a
/// legend.  See the [module documentation](self).
///
/// # Examples
///
/// ```rust
/// use pushrod_extra_widgets::charts::{Chart, LineSeries};
///
/// let chart = Chart::new()
///     .categories(["Jun", "Jul", "Aug"])
///     .series(LineSeries::new("orders", [12.0, 18.0, 15.0]))
///     .series(LineSeries::new("returns", [8.0, 10.0, 14.0]))
///     .legend(true);
///
/// assert_eq!(chart.get_series().len(), 2);
/// ```
#[derive(Debug)]
pub struct Chart {
    /// Position, size, flags, and state.
    core: WidgetCore,
    /// The label under each value, the first value's first.
    categories: Vec<String>,
    /// The series, in the order they are drawn within their kind.
    series: Vec<Series>,
    /// Whether the bar series are stacked instead of side by side.
    stacked: bool,
    /// Whether the legend is drawn.
    legend: bool,
    /// Whether the values are shown as a table instead of the plot.
    table: bool,
    /// The values the axis must hold; `None` to fit the series.
    range: Option<(f64, f64)>,
    /// The series and index of the value under the pointer.
    hover: Option<(usize, usize)>,
}

impl Default for Chart {
    /// Creates a chart with no series; see [`Chart::new`].
    ///
    /// # Returns
    ///
    /// The new chart.
    fn default() -> Self {
        Self::new()
    }
}

impl Chart {
    /// Creates a chart with no series, categories, or legend, 330 by 210 pixels at the upper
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
            categories: Vec::new(),
            series: Vec::new(),
            stacked: false,
            legend: false,
            table: false,
            range: None,
            hover: None,
        };

        chart.set_color(Color::WHITE);
        chart
    }

    /// Sets the label under each value.
    ///
    /// # Arguments
    ///
    /// * `categories` - The labels; see [`Chart::set_categories`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn categories<T: Into<String>>(mut self, categories: impl IntoIterator<Item = T>) -> Self {
        self.set_categories(categories);
        self
    }

    /// Adds a series after those there are.
    ///
    /// # Arguments
    ///
    /// * `series` - A [`LineSeries`], [`BarSeries`], or [`AreaSeries`]; see
    ///   [`Chart::add_series`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn series(mut self, series: impl Into<Series>) -> Self {
        self.add_series(series);
        self
    }

    /// Sets whether the bar series are stacked.
    ///
    /// # Arguments
    ///
    /// * `stacked` - `true` to stack them; see [`Chart::set_stacked`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.set_stacked(stacked);
        self
    }

    /// Sets whether the legend is drawn.
    ///
    /// # Arguments
    ///
    /// * `legend` - `true` to draw it; see [`Chart::set_legend`].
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
    /// * `table` - `true` for the table; see [`Chart::set_table`].
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
    #[must_use]
    pub fn table(mut self, table: bool) -> Self {
        self.set_table(table);
        self
    }

    /// Sets the values the axis must hold, so that several charts can be compared.
    ///
    /// # Arguments
    ///
    /// * `low` - The value at the bottom.
    /// * `high` - The value at the top.
    ///
    /// # Returns
    ///
    /// The chart, for chaining.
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
    /// The chart, for chaining.
    #[must_use]
    pub fn at(mut self, x: i32, y: i32) -> Self {
        self.set_origin(point(x, y));
        self
    }

    /// Sets the width and height.  The plot fills it, less the room for the labels.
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

    /// Returns the label under each value.
    ///
    /// # Returns
    ///
    /// The labels, the first value's first.
    pub fn get_categories(&self) -> &[String] {
        &self.categories
    }

    /// Sets the label under each value: the first label goes under each series' first value.
    /// Where the labels would run into each other, only every second, third, or later one is
    /// drawn.  With none, the values are numbered from 1 in the tooltip and for a screen reader.
    ///
    /// # Arguments
    ///
    /// * `categories` - The labels.
    pub fn set_categories<T: Into<String>>(&mut self, categories: impl IntoIterator<Item = T>) {
        self.categories = categories.into_iter().map(Into::into).collect();
        self.changed();
    }

    /// Returns the series.
    ///
    /// # Returns
    ///
    /// The series, in the order they were added.
    pub fn get_series(&self) -> &[Series] {
        &self.series
    }

    /// Adds a series after those there are.  Areas are drawn first, then bars, then lines, and
    /// within a kind in the order they were added.
    ///
    /// # Arguments
    ///
    /// * `series` - A [`LineSeries`], [`BarSeries`], or [`AreaSeries`].
    ///
    /// # Returns
    ///
    /// The number of the new series, which the events give.
    pub fn add_series(&mut self, series: impl Into<Series>) -> usize {
        self.series.push(series.into());
        self.changed();
        self.series.len() - 1
    }

    /// Removes every series.
    pub fn clear_series(&mut self) {
        self.series.clear();
        self.changed();
    }

    /// Replaces the values of one series, such as when new measurements arrive.
    ///
    /// # Arguments
    ///
    /// * `series` - The number of the series, from 0.
    /// * `values` - The values, the first category's first.  Those that are not finite are left
    ///   out.
    ///
    /// # Returns
    ///
    /// `false` if there is no such series.
    pub fn set_values(&mut self, series: usize, values: impl IntoIterator<Item = f64>) -> bool {
        let Some(found) = self.series.get_mut(series) else {
            return false;
        };

        *found.values_mut() = finite(values);
        self.changed();
        true
    }

    /// Returns whether the bar series are stacked.
    ///
    /// # Returns
    ///
    /// `true` for stacked bars, `false` for bars side by side.
    pub fn is_stacked(&self) -> bool {
        self.stacked
    }

    /// Sets whether the bar series are stacked: one bar for each category, with each series'
    /// share on top of the one before, instead of a bar for each series side by side.  Use it
    /// when the sum matters more than the comparison.
    ///
    /// # Arguments
    ///
    /// * `stacked` - `true` to stack them.
    pub fn set_stacked(&mut self, stacked: bool) {
        self.stacked = stacked;
        self.changed();
    }

    /// Returns whether the legend is drawn.
    ///
    /// # Returns
    ///
    /// `true` when it is.
    pub fn has_legend(&self) -> bool {
        self.legend
    }

    /// Sets whether the legend is drawn under the category labels: each series' marker or fill,
    /// with its name.
    ///
    /// # Arguments
    ///
    /// * `legend` - `true` to draw it.
    pub fn set_legend(&mut self, legend: bool) {
        self.legend = legend;
        self.changed();
    }

    /// Returns whether the values are shown as a table.
    ///
    /// # Returns
    ///
    /// `true` for the table, `false` for the plot.
    pub fn is_table(&self) -> bool {
        self.table
    }

    /// Sets whether the values are shown as a table instead of the plot: a row for each
    /// category and a column for each series.  Use it for users who read values better than
    /// shapes.
    ///
    /// # Arguments
    ///
    /// * `table` - `true` for the table.
    pub fn set_table(&mut self, table: bool) {
        self.table = table;
        self.changed();
    }

    /// Returns the values the axis must hold.
    ///
    /// # Returns
    ///
    /// The values at the bottom and top, or `None` when the axis fits the series.
    pub fn get_range(&self) -> Option<(f64, f64)> {
        self.range
    }

    /// Sets the values the axis must hold.  The axis still ends on ticks, so it may reach
    /// further; values outside it are drawn at its edge.  Ends given in the wrong order are
    /// swapped; `None`, or an end that is not finite, fits the axis to the series and zero.
    ///
    /// # Arguments
    ///
    /// * `range` - The values at the bottom and top.
    pub fn set_range(&mut self, range: Option<(f64, f64)>) {
        self.range = range
            .filter(|(a, b)| a.is_finite() && b.is_finite())
            .map(|(a, b)| (a.min(b), a.max(b)));
        self.changed();
    }

    /// Notes that what the chart shows changed: the value under the pointer may be another, and
    /// the chart is drawn again.
    fn changed(&mut self) {
        self.forget_hover();
        self.set_invalidated(true);
    }

    /// Forgets the value under the pointer, and its tooltip.
    fn forget_hover(&mut self) {
        if self.hover.take().is_some() {
            self.set_tooltip("");
        }
    }

    /// Returns how many series of its own kind come before a series: the first line is 0, as
    /// is the first area.
    fn ordinal(&self, series: usize) -> usize {
        self.series[..series]
            .iter()
            .filter(|other| other.same_kind(&self.series[series]))
            .count()
    }

    /// Returns the bar series, with their numbers.
    fn bars(&self) -> impl Iterator<Item = (usize, &BarSeries)> {
        self.series
            .iter()
            .enumerate()
            .filter_map(|(number, series)| match series {
                Series::Bar(bars) => Some((number, bars)),
                _ => None,
            })
    }

    /// Returns where a stacked bar starts and ends on the value axis: on top of the bars of the
    /// series before it, or under them for a negative value.
    fn stack(&self, series: usize, index: usize) -> Option<(f64, f64)> {
        let value = *self.series.get(series)?.values().get(index)?;
        let below: f64 = self
            .bars()
            .take_while(|(number, _)| *number < series)
            .filter_map(|(_, bars)| bars.values.get(index))
            .filter(|other| (**other >= 0.0) == (value >= 0.0))
            .sum();

        Some((below, below + value))
    }

    /// Returns the smallest and largest values the axis has to hold: zero, every value, and in
    /// a stacked chart the top and bottom of every stack.
    fn extent(&self) -> (f64, f64) {
        let mut extent = (0.0_f64, 0.0_f64);
        let mut hold = |value: f64| extent = (extent.0.min(value), extent.1.max(value));

        for (number, series) in self.series.iter().enumerate() {
            let stacked = self.stacked && matches!(series, Series::Bar(_));

            for (index, &value) in series.values().iter().enumerate() {
                let end = stacked.then(|| self.stack(number, index)).flatten();

                hold(end.map_or(value, |(_, end)| end));
            }
        }

        extent
    }

    /// Returns how many values the plot's width is divided among: the categories, or the
    /// longest series if that is more.
    fn slots(&self) -> usize {
        self.series
            .iter()
            .map(|series| series.values().len())
            .chain([self.categories.len(), 1])
            .max()
            .unwrap_or(1)
    }

    /// Returns where the plot goes and how values map to it, or `None` when the chart is too
    /// small for one.
    fn layout(&self) -> Option<Layout> {
        let bounds = self.get_size();
        let bottom = BOTTOM + if self.legend { LEGEND_HEIGHT } else { 0 };
        let height = bounds.h.checked_sub(TOP + bottom)?;
        let (low, high) = self.range.unwrap_or_else(|| self.extent());
        let ticks = Ticks::fit(low, high, (height / TICK_PITCH).max(1));
        let widest = ticks
            .values()
            .iter()
            .map(|&value| ticks.label(value).chars().count() as u32)
            .max()
            .unwrap_or(1);
        let left = LEFT.max(widest * CHARACTER + 16);
        let width = bounds.w.checked_sub(left + RIGHT)?;

        (width >= MIN_PLOT && height >= MIN_PLOT).then(|| Layout {
            plot: Rect::new(left as i32, TOP as i32, width, height),
            ticks,
            slots: self.slots(),
        })
    }

    /// Returns the rectangle of a bar, or `None` for a series that has no bar there.  It is not
    /// used where each pixel column stands for several values.
    fn bar_rect(&self, layout: &Layout, series: usize, index: usize) -> Option<Rect> {
        let Series::Bar(bars) = self.series.get(series)? else {
            return None;
        };
        let value = *bars.values.get(index)?;
        let slot = layout.slot();
        // The bars of a category fill seven ninths of its slot, as in the mockup.
        let gap = slot / 9.0;
        let side_by_side = if self.stacked { 1 } else { self.bars().count() };
        let width = ((slot - gap * 2.0) / side_by_side as f64).floor().max(1.0);
        let position = if self.stacked {
            0
        } else {
            self.ordinal(series)
        };
        let x = layout.plot.x + (slot * index as f64 + gap + width * position as f64) as i32;
        let (from, to) = if self.stacked {
            self.stack(series, index)?
        } else {
            (0.0, value)
        };
        let (from, to) = (layout.y(from), layout.y(to));

        Some(Rect::new(
            x,
            from.min(to),
            width as u32,
            from.abs_diff(to) + 1,
        ))
    }

    /// Returns the value of a series nearest a point, if it is within reach of the point.
    fn near(&self, layout: &Layout, values: &[f64], at: Point) -> Option<usize> {
        let slot = layout.slot_at(at.x)?;
        let candidates = if layout.reduced() {
            let column = (at.x - layout.plot.x) as usize;
            let (start, end) = scale::column_range(column, layout.slots, layout.plot.w as usize);

            start..end
        } else {
            slot.saturating_sub(1)..slot + 2
        };

        candidates
            .filter_map(|index| {
                let x = if layout.reduced() {
                    at.x
                } else {
                    layout.x(index)
                };
                let (dx, dy) = (
                    (x - at.x).abs(),
                    (layout.y(*values.get(index)?) - at.y).abs(),
                );

                (dx <= REACH && dy <= REACH).then_some((dx * dx + dy * dy, index))
            })
            .min()
            .map(|(_, index)| index)
    }

    /// Returns the bar of a series under a point.
    fn bar_at(&self, layout: &Layout, series: usize, at: Point) -> Option<usize> {
        let slot = layout.slot_at(at.x)?;

        if !layout.reduced() {
            return self
                .bar_rect(layout, series, slot)?
                .contains(at.x, at.y)
                .then_some(slot);
        }

        // The column shows its tallest bar.
        let values = self.series.get(series)?.values();
        let column = (at.x - layout.plot.x) as usize;
        let (start, end) = scale::column_range(column, layout.slots, layout.plot.w as usize);
        let index = (start..end.min(values.len()))
            .max_by(|&a, &b| values[a].abs().total_cmp(&values[b].abs()))?;
        let (base, tip) = (layout.y(0.0), layout.y(values[index]));

        (base.min(tip)..=base.max(tip))
            .contains(&at.y)
            .then_some(index)
    }

    /// Returns the series and index of the value at a point of the chart: a line's point first,
    /// since lines are drawn on top, then an area's, then a bar.
    fn point_at(&self, at: Point) -> Option<(usize, usize)> {
        if self.table {
            return None;
        }

        let layout = self.layout()?;
        let numbered = || self.series.iter().enumerate().rev();
        let on_line = |line: bool| {
            numbered()
                .filter(move |(_, series)| match series {
                    Series::Line(_) => line,
                    Series::Area(_) => !line,
                    Series::Bar(_) => false,
                })
                .find_map(|(number, series)| {
                    Some((number, self.near(&layout, series.values(), at)?))
                })
        };

        on_line(true).or_else(|| on_line(false)).or_else(|| {
            numbered().find_map(|(number, _)| Some((number, self.bar_at(&layout, number, at)?)))
        })
    }

    /// Returns what a value's category is called: its label, or its number from 1.
    fn category(&self, index: usize) -> String {
        self.categories
            .get(index)
            .cloned()
            .unwrap_or_else(|| (index + 1).to_string())
    }

    /// Returns what the tooltip says of a value, such as `Oct: 30 orders`.
    fn tip(&self, series: usize, index: usize) -> String {
        let Some(found) = self.series.get(series) else {
            return String::new();
        };
        let Some(value) = found.values().get(index) else {
            return String::new();
        };

        format!("{}: {value} {}", self.category(index), found.name())
            .trim_end()
            .to_string()
    }

    /// Notes the value under the pointer, makes it the tooltip, and reports it.
    fn set_hover(&mut self, hover: Option<(usize, usize)>, ctx: &mut EventCtx) {
        if hover == self.hover {
            return;
        }

        self.hover = hover;

        let tip = hover
            .map(|(series, index)| self.tip(series, index))
            .unwrap_or_default();

        self.set_tooltip(&tip);

        if let Some((series, index)) = hover {
            let hovered = PointHovered {
                id: self.get_id(),
                series,
                index,
            };

            ctx.post(EventTarget::ApplicationOnly, hovered);
        }
    }

    /// Returns what a screen reader says of the chart: every series, with its values by
    /// category.  A long series is cut short, and summed up by its smallest and largest values.
    fn summary(&self) -> String {
        if self.series.is_empty() {
            return "Chart: no values".to_string();
        }

        let series: Vec<String> = self
            .series
            .iter()
            .map(|series| {
                let values = series.values();
                let mut spoken: Vec<String> = values
                    .iter()
                    .take(SPOKEN)
                    .enumerate()
                    .map(|(index, value)| format!("{} {value}", self.category(index)))
                    .collect();

                if values.len() > SPOKEN {
                    let (low, high) = values
                        .iter()
                        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &v| {
                            (low.min(v), high.max(v))
                        });

                    spoken.push(format!(
                        "and {} more, minimum {low}, maximum {high}",
                        values.len() - SPOKEN
                    ));
                } else if values.is_empty() {
                    spoken.push("no values".to_string());
                }

                format!(
                    "{}, {}: {}",
                    series.name(),
                    series.kind(),
                    spoken.join(", ")
                )
            })
            .collect();

        format!("Chart: {}", series.join("; "))
    }

    /// Returns a series' color, marker (for a line), and fill (for bars and an area).
    ///
    /// # Arguments
    ///
    /// * `series` - The number of the series.
    /// * `ink` - The chart's own color.
    fn look(&self, series: usize, ink: Color) -> (Color, Marker, Fill) {
        let ordinal = self.ordinal(series);
        let found = &self.series[series];
        // Lines after the first are gray, as in the mockup; bars and areas differ by fill.
        let own = match found {
            Series::Line(_) => [ink, LABEL, MID][ordinal % 3],
            _ => ink,
        };
        let (marker, fill) = match found {
            Series::Line(line) => (line.marker, None),
            Series::Bar(bars) => (None, bars.fill.or(Some(Fill::for_bars(ordinal)))),
            Series::Area(area) => (None, area.fill.or(Some(Fill::for_areas(ordinal)))),
        };

        (
            found.color().unwrap_or(own),
            marker.unwrap_or(Marker::for_series(ordinal)),
            fill.unwrap_or_default(),
        )
    }

    /// Draws the gridlines and the value labels.
    fn paint_grid(&self, p: &mut dyn Painter, layout: &Layout) {
        let appearance = self.style();
        let style = draw::text_style(&appearance, AXIS_FONT, LABEL, TextJustify::Right);
        let plot = layout.plot;

        for value in layout.ticks.values() {
            let y = layout.y(value);
            let area = Rect::new(0, y - 8, (plot.x - 8).max(0) as u32, 16);

            p.fill_rect(Rect::new(plot.x, y, plot.w, 1), GRID);
            paint::text(
                p,
                area,
                &style,
                LABEL,
                &layout.ticks.label(value),
                Truncate::End,
            );
        }
    }

    /// Draws the two axes, and a line at zero when the value axis goes below it.
    fn paint_axes(&self, p: &mut dyn Painter, layout: &Layout, ink: Color) {
        let plot = layout.plot;
        let bottom = plot.y + plot.h as i32;

        p.fill_rect(Rect::new(plot.x, plot.y, 1, plot.h + 1), ink);
        p.fill_rect(Rect::new(plot.x, bottom, plot.w, 1), ink);

        if layout.ticks.low < 0.0 && layout.ticks.high > 0.0 {
            p.fill_rect(Rect::new(plot.x, layout.y(0.0), plot.w, 1), ink);
        }
    }

    /// Draws the category labels under the plot, leaving out those that would run into the one
    /// before.
    fn paint_categories(&self, p: &mut dyn Painter, layout: &Layout) {
        let appearance = self.style();
        let style = draw::text_style(&appearance, AXIS_FONT, LABEL, TextJustify::Center);
        let widest = self
            .categories
            .iter()
            .map(|label| label.chars().count() as u32)
            .max()
            .unwrap_or(0);
        let width = widest * CHARACTER + 8;
        let every = (f64::from(width) / layout.slot()).ceil().max(1.0) as usize;
        let top = layout.plot.y + layout.plot.h as i32 + 4;

        for (index, label) in self.categories.iter().enumerate().step_by(every) {
            let area = Rect::new(layout.x(index) - (width / 2) as i32, top, width, 16);

            paint::text(p, area, &style, LABEL, label, Truncate::End);
        }
    }

    /// Returns where each value of a series is drawn, where every value has its own column.
    fn points(layout: &Layout, values: &[f64]) -> Vec<Point> {
        values
            .iter()
            .enumerate()
            .map(|(index, &value)| point(layout.x(index), layout.y(value)))
            .collect()
    }

    /// Draws a series reduced to one entry per pixel column: each column's smallest to largest
    /// value, joined to the column before.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter.
    /// * `layout` - Where the plot is.
    /// * `values` - The series' values.
    /// * `color` - The line color.
    /// * `column` - Called for each column, before its line, with the column of pixels and the
    ///   rows of its largest and smallest values.
    fn paint_reduced(
        p: &mut dyn Painter,
        layout: &Layout,
        values: &[f64],
        color: Color,
        column: &mut dyn FnMut(&mut dyn Painter, i32, i32, i32),
    ) {
        let mut before: Option<Point> = None;

        for (number, entry) in scale::columns(values, layout.slots, layout.plot.w as usize) {
            let x = layout.plot.x + number as i32;
            let (top, bottom) = (layout.y(entry.max), layout.y(entry.min));

            column(p, x, top, bottom);

            if let Some(before) = before {
                p.line(before, point(x, layout.y(entry.first)), color);
            }

            p.line(point(x, top), point(x, bottom), color);
            before = Some(point(x, layout.y(entry.last)));
        }
    }

    /// Draws a line and its markers.  Markers that would run into each other are thinned out.
    fn paint_line(
        &self,
        p: &mut dyn Painter,
        layout: &Layout,
        values: &[f64],
        (color, marker, paper): (Color, Marker, Color),
    ) {
        if layout.reduced() {
            let mut since = 0;

            Self::paint_reduced(p, layout, values, color, &mut |_, _, _, _| {});

            // A marker now and then still tells the lines apart.
            for (number, entry) in scale::columns(values, layout.slots, layout.plot.w as usize) {
                if number >= since {
                    let at = point(layout.plot.x + number as i32, layout.y(entry.last));

                    marker.paint(p, at, color, paper);
                    since = number + MARKER_PITCH as usize * 4;
                }
            }

            return;
        }

        let points = Self::points(layout, values);
        let every = (MARKER_PITCH / layout.slot()).ceil().max(1.0) as usize;

        for pair in points.windows(2) {
            draw::thick_line(p, pair[0], pair[1], color);
        }

        for &at in points.iter().step_by(every) {
            marker.paint(p, at, color, paper);
        }
    }

    /// Draws an area: the fill between the line and zero, a column of pixels at a time, then
    /// the line.
    fn paint_area(
        &self,
        p: &mut dyn Painter,
        layout: &Layout,
        values: &[f64],
        (color, fill, paper): (Color, Fill, Color),
    ) {
        let base = layout.y(0.0);
        let mut column = |p: &mut dyn Painter, x: i32, top: i32, bottom: i32| {
            let (top, bottom) = (top.min(base), bottom.max(base));

            fill.paint(
                p,
                Rect::new(x, top, 1, top.abs_diff(bottom) + 1),
                color,
                paper,
            );
        };

        if layout.reduced() {
            Self::paint_reduced(p, layout, values, color, &mut column);
            return;
        }

        let points = Self::points(layout, values);

        for pair in points.windows(2) {
            let (from, to) = (pair[0], pair[1]);

            for x in from.x..to.x {
                let y = from.y + (to.y - from.y) * (x - from.x) / (to.x - from.x).max(1);

                column(p, x, y, y);
            }
        }

        if let Some(last) = points.last() {
            column(p, last.x, last.y, last.y);
        }

        for pair in points.windows(2) {
            p.line(pair[0], pair[1], color);
        }
    }

    /// Draws a series of bars, each filled and outlined.
    fn paint_bars(
        &self,
        p: &mut dyn Painter,
        layout: &Layout,
        series: usize,
        (color, fill, paper): (Color, Fill, Color),
    ) {
        let values = self.series[series].values();

        if layout.reduced() {
            let base = layout.y(0.0);

            // One column of pixels shows the tallest of the bars it stands for.
            for (number, entry) in scale::columns(values, layout.slots, layout.plot.w as usize) {
                let (top, bottom) = (layout.y(entry.max).min(base), layout.y(entry.min).max(base));
                let x = layout.plot.x + number as i32;

                fill.paint(
                    p,
                    Rect::new(x, top, 1, top.abs_diff(bottom) + 1),
                    color,
                    paper,
                );
            }

            return;
        }

        for index in 0..values.len() {
            if let Some(bar) = self.bar_rect(layout, series, index) {
                fill.paint(p, bar, color, paper);
                p.rect(bar, color);
            }
        }
    }

    /// Draws the legend under the category labels: each series' marker or fill, then its name.
    /// Entries that do not fit the chart's width are left out.
    fn paint_legend(&self, p: &mut dyn Painter, layout: &Layout, ink: Color, paper: Color) {
        let appearance = self.style();
        let style = draw::text_style(&appearance, LEGEND_FONT, ink, TextJustify::Left);
        let top = layout.plot.y + layout.plot.h as i32 + 26;
        let right = self.get_size().w as i32 - 4;
        let mut x = layout.plot.x;

        for (number, series) in self.series.iter().enumerate() {
            let (color, marker, fill) = self.look(number, ink);
            let width = p.text_width(&style, series.name());
            let text_left = x + SWATCH as i32 + 6;

            if text_left + width as i32 > right {
                break;
            }

            if matches!(series, Series::Line(_)) {
                let middle = top + SWATCH as i32 / 2;

                draw::thick_line(p, point(x, middle), point(x + SWATCH as i32, middle), color);
                marker.paint(p, point(x + SWATCH as i32 / 2, middle), color, paper);
            } else {
                draw::swatch(p, point(x, top), fill, color, paper);
            }

            paint::text(
                p,
                Rect::new(text_left, top - 2, width + 2, SWATCH + 4),
                &style,
                ink,
                series.name(),
                Truncate::End,
            );
            x = text_left + width as i32 + 16;
        }
    }

    /// Draws the values as a table: a row for each category, a column for each series.
    fn paint_table(&self, p: &mut dyn Painter, ink: Color) {
        let bounds = self.get_size();
        let headings: Vec<String> = std::iter::once(String::new())
            .chain(self.series.iter().map(|series| series.name().to_string()))
            .collect();
        let rows = if self.series.is_empty() {
            0
        } else {
            self.slots()
        };
        let row = |index: usize| -> Vec<String> {
            std::iter::once(self.category(index))
                .chain(self.series.iter().map(|series| {
                    series
                        .values()
                        .get(index)
                        .map(f64::to_string)
                        .unwrap_or_default()
                }))
                .collect()
        };

        draw::table(
            p,
            Rect::new(0, 0, bounds.w, bounds.h),
            &self.style(),
            ink,
            &headings,
            rows,
            &row,
        );
    }
}

/// Reads series from a text with one series on each line: a name, a colon, and the values,
/// separated by commas or spaces.  A line without a colon is a series without a name.
///
/// # Errors
///
/// Returns [`Error::Property`] for a value that is not a number.
fn parse_series(name: &str, text: &str) -> Result<Vec<(String, Vec<f64>)>> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let (label, values) = line.rsplit_once(':').unwrap_or(("", line));
            let values = values
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|entry| !entry.is_empty())
                .map(|entry| {
                    entry
                        .parse::<f64>()
                        .ok()
                        .filter(|value| value.is_finite())
                        .ok_or_else(|| Error::property(name, "each value must be a number"))
                })
                .collect::<Result<Vec<f64>>>()?;

            Ok((label.trim().to_string(), values))
        })
        .collect()
}

/// Writes series as [`parse_series`] reads them.
fn write_series<'a>(series: impl Iterator<Item = &'a Series>) -> String {
    let lines: Vec<String> = series
        .map(|series| {
            let values: Vec<String> = series.values().iter().map(f64::to_string).collect();

            format!("{}: {}", series.name(), values.join(", "))
        })
        .collect();

    lines.join("\n")
}

impl Widget for Chart {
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

    /// Enables or disables the chart, and forgets the value under the pointer: the pointer may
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

    /// Lists the core properties, then `categories`, `lines`, `bars`, `areas`, `stacked`,
    /// `legend`, `table`, and `range`.
    ///
    /// # Returns
    ///
    /// The properties.
    fn properties(&self) -> Vec<Property> {
        let mut list = core_properties(self);
        let of_kind = |kind: fn(&Series) -> bool| {
            write_series(self.series.iter().filter(move |series| kind(series)))
        };
        let range = self
            .range
            .map_or_else(String::new, |(low, high)| format!("{low}, {high}"));

        list.extend([
            Property::text("categories", self.categories.join("\n")),
            Property::text("lines", of_kind(|s| matches!(s, Series::Line(_)))),
            Property::text("bars", of_kind(|s| matches!(s, Series::Bar(_)))),
            Property::text("areas", of_kind(|s| matches!(s, Series::Area(_)))),
            Property::bool("stacked", self.stacked),
            Property::bool("legend", self.legend),
            Property::bool("table", self.table),
            Property::text("range", range),
        ]);
        list
    }

    /// Sets a property by name; the widget's own, or else a core property.  `lines`, `bars`,
    /// and `areas` each replace the series of that kind, with one series on each line of the
    /// text: `name: 1, 2, 3`.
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
    /// Returns [`Error::Property`] if there is no such property, the value is the wrong kind, a
    /// series holds something that is not a number, or `range` is neither empty nor two
    /// numbers.
    fn set_property(&mut self, name: &str, value: &PropertyValue) -> Result<bool> {
        match name {
            "categories" => {
                let categories: Vec<String> = expect_text(name, value)?
                    .lines()
                    .map(str::to_string)
                    .collect();

                track(self, |w| w.set_categories(categories))
            }
            "lines" | "bars" | "areas" => {
                let parsed = parse_series(name, expect_text(name, value)?)?;
                let make = |(label, values): (String, Vec<f64>)| -> Series {
                    match name {
                        "lines" => LineSeries::new(label, values).into(),
                        "bars" => BarSeries::new(label, values).into(),
                        _ => AreaSeries::new(label, values).into(),
                    }
                };
                let replaced = make((String::new(), Vec::new()));

                track(self, |w| {
                    w.series.retain(|series| !series.same_kind(&replaced));
                    w.series.extend(parsed.into_iter().map(make));
                    w.changed();
                })
            }
            "stacked" => {
                let stacked = expect_bool(name, value)?;

                track(self, |w| w.set_stacked(stacked))
            }
            "legend" => {
                let legend = expect_bool(name, value)?;

                track(self, |w| w.set_legend(legend))
            }
            "table" => {
                let table = expect_bool(name, value)?;

                track(self, |w| w.set_table(table))
            }
            "range" => {
                let ends = parse_series(name, expect_text(name, value)?)?;
                let range = match ends.as_slice() {
                    [] => None,
                    [(_, ends)] if ends.len() == 2 => Some((ends[0], ends[1])),
                    _ => return Err(Error::property(name, "must be empty or two numbers")),
                };

                track(self, |w| w.set_range(range))
            }
            _ => set_core_property(self, name, value),
        }
    }

    /// Describes the chart to a screen reader.
    ///
    /// # Returns
    ///
    /// A picture whose description lists every series and its values.
    fn accessibility(&self) -> AccessInfo {
        let mut info = AccessInfo::of(self, Role::Image);

        // The tooltip is the value under the pointer, which the list already holds.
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

    /// Draws the background and border, then the gridlines, areas, bars, axes, lines, labels,
    /// and legend, or the table.  Colors set with [`Widget::set_style`] override the background,
    /// the axes and series without a color of their own (`foreground`), and the border
    /// (`border_color`).
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the chart.
    fn paint(&self, p: &mut dyn Painter) {
        let appearance = self.style();
        let ink = appearance.foreground.unwrap_or(Color::BLACK);
        let paper = appearance.background.unwrap_or_else(|| self.get_color());
        let border = appearance.border_color.unwrap_or(ink);

        paint::fill(p, paper);

        if self.table {
            self.paint_table(p, ink);
            paint::border(p, self.get_size(), border, 1);
            return;
        }

        let Some(layout) = self.layout() else {
            paint::border(p, self.get_size(), border, 1);
            return;
        };

        self.paint_grid(p, &layout);

        for (number, series) in self.series.iter().enumerate() {
            if matches!(series, Series::Area(_)) {
                let (color, _, fill) = self.look(number, ink);

                self.paint_area(p, &layout, series.values(), (color, fill, paper));
            }
        }

        for (number, _) in self.bars() {
            let (color, _, fill) = self.look(number, ink);

            self.paint_bars(p, &layout, number, (color, fill, paper));
        }

        self.paint_axes(p, &layout, ink);

        for (number, series) in self.series.iter().enumerate() {
            if matches!(series, Series::Line(_)) {
                let (color, marker, _) = self.look(number, ink);

                self.paint_line(p, &layout, series.values(), (color, marker, paper));
            }
        }

        self.paint_categories(p, &layout);

        if self.legend {
            self.paint_legend(p, &layout, ink, paper);
        }

        paint::border(p, self.get_size(), border, 1);
    }

    /// Makes the value under the pointer the tooltip and reports it, and reports a click on a
    /// point or a bar.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - Posts the events and gives the chart's window position.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for a click on a point or a bar.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if !self.is_enabled() {
            return Propagation::Continue;
        }

        let origin = ctx.origin();
        let local = |at: Point| point(at.x - origin.x, at.y - origin.y);

        match event {
            Event::PointerMoved { position, .. } => {
                self.set_hover(self.point_at(local(*position)), ctx);
                Propagation::Continue
            }
            Event::PointerExited { id } if *id == self.get_id() => {
                self.set_hover(None, ctx);
                Propagation::Continue
            }
            Event::PointerPressed {
                button: MouseButton::Left,
                position,
                ..
            } => {
                let Some((series, index)) = self.point_at(local(*position)) else {
                    return Propagation::Continue;
                };
                let clicked = PointClicked {
                    id: self.get_id(),
                    series,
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

    /// The mockup's line chart: orders and returns for six months.
    fn orders() -> Chart {
        Chart::new()
            .categories(["Jun", "Jul", "Aug", "Sep", "Oct", "Nov"])
            .series(LineSeries::new(
                "orders",
                [12.0, 18.0, 15.0, 24.0, 30.0, 27.0],
            ))
            .series(LineSeries::new(
                "returns",
                [8.0, 10.0, 14.0, 13.0, 19.0, 22.0],
            ))
    }

    #[test]
    fn the_plot_and_its_points_are_where_the_mockup_has_them() {
        let chart = orders();
        let layout = chart.layout().unwrap();

        assert_eq!(layout.plot, Rect::new(40, 20, 270, 150));
        assert_eq!(layout.ticks.values(), [0.0, 10.0, 20.0, 30.0]);
        // October's 30 orders: the fifth of six slots, at the top.
        assert_eq!((layout.x(4), layout.y(30.0)), (242, 20));
        assert_eq!((layout.x(0), layout.y(12.0)), (62, 110));
        assert_eq!(layout.y(0.0), 170);
    }

    #[test]
    fn the_pointer_finds_the_nearest_point_within_reach() {
        let chart = orders();

        assert_eq!(chart.point_at(point(242, 20)), Some((0, 4)));
        assert_eq!(chart.point_at(point(245, 24)), Some((0, 4)));
        assert_eq!(chart.point_at(point(242, 75)), Some((1, 4)));
        assert_eq!(chart.point_at(point(242, 50)), None);
        assert_eq!(chart.point_at(point(10, 110)), None);
        assert_eq!(chart.tip(0, 4), "Oct: 30 orders");
        assert_eq!(orders().table(true).point_at(point(242, 20)), None);
    }

    #[test]
    fn bars_stand_side_by_side_or_on_top_of_each_other() {
        let mut chart = Chart::new()
            .series(BarSeries::new("a", [10.0, 20.0]))
            .series(BarSeries::new("b", [5.0, -5.0]));
        let layout = chart.layout().unwrap();
        let first = chart.bar_rect(&layout, 0, 0).unwrap();
        let second = chart.bar_rect(&layout, 1, 0).unwrap();

        assert_eq!(first.x + first.w as i32, second.x);
        assert_eq!(first.w, second.w);
        assert_eq!(first.y + first.h as i32, second.y + second.h as i32);
        assert_eq!(
            chart.point_at(point(first.x + 2, first.y + 2)),
            Some((0, 0))
        );
        assert_eq!(
            chart.point_at(point(second.x + 2, second.y + 2)),
            Some((1, 0))
        );

        chart.set_stacked(true);

        let layout = chart.layout().unwrap();
        let below = chart.bar_rect(&layout, 0, 0).unwrap();
        let above = chart.bar_rect(&layout, 1, 0).unwrap();

        assert_eq!(chart.extent(), (-5.0, 20.0));
        assert_eq!(chart.stack(1, 0), Some((10.0, 15.0)));
        assert_eq!(chart.stack(1, 1), Some((0.0, -5.0)));
        assert_eq!((below.x, below.w), (above.x, above.w));
        assert_eq!(above.y + above.h as i32 - 1, below.y);
    }

    #[test]
    fn the_axis_holds_zero_and_a_range_overrides_it() {
        let chart = Chart::new().series(LineSeries::new("t", [105.0, 118.0]));

        assert_eq!(chart.layout().unwrap().ticks.low, 0.0);

        let ranged = chart.range(120.0, 100.0);
        let ticks = ranged.layout().unwrap().ticks;

        assert_eq!(ranged.get_range(), Some((100.0, 120.0)));
        assert_eq!((ticks.low, ticks.high), (100.0, 120.0));
        assert_eq!(Chart::new().range(f64::NAN, 1.0).get_range(), None);
    }

    #[test]
    fn a_chart_too_small_for_a_plot_has_none() {
        assert!(Chart::new().size(50, 50).layout().is_none());
        assert_eq!(orders().size(50, 50).point_at(point(25, 25)), None);
    }

    #[test]
    fn a_long_series_is_found_by_its_column() {
        let mut values = vec![1.0; 100_000];

        values[50_000] = 9.0;

        let chart = Chart::new().series(LineSeries::new("load", values));
        let layout = chart.layout().unwrap();
        let column = layout.plot.x + (layout.plot.w / 2) as i32;

        assert!(layout.reduced());
        assert_eq!(
            chart.point_at(point(column, layout.y(9.0))),
            Some((0, 50_000))
        );
        assert_eq!(chart.tip(0, 50_000), "50001: 9 load");
    }

    #[test]
    fn series_are_read_from_lines_and_written_back() {
        let parsed = parse_series("lines", "orders: 12, 18 15\n\n7.5").unwrap();

        assert_eq!(
            parsed,
            [
                ("orders".to_string(), vec![12.0, 18.0, 15.0]),
                (String::new(), vec![7.5])
            ]
        );
        assert!(parse_series("lines", "orders: many").is_err());
        assert_eq!(
            write_series(orders().get_series().iter().take(1)),
            "orders: 12, 18, 15, 24, 30, 27"
        );
    }
}
