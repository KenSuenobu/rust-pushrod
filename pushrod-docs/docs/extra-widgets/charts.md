---
sidebar_position: 10.05
title: Charts
description: "Line, bar, area, and donut charts with axes, a legend, tooltips, and series told apart without color."
---

# Charts: line, bar, area, and donut

Dashboards, reports, and monitors need charts. `Chart` (module `pushrod_extra_widgets::charts`, registered as `extra.charts`) draws line, bar, and area series over a row of categories, with a value axis, gridlines, and a legend. `DonutChart` (registered as `extra.donut_chart`) draws the shares of a whole. For a trend the size of a word, with no axes, use a [Sparkline](sparkline.md).

![A line chart of two series with a dot and a hollow square as markers and a tooltip reading Oct: 30 orders; a bar chart of the same series as dark and hollow bars; and a donut of three slices with a legend](/img/screenshots/charts.png)

```mermaid
flowchart LR
    Series["LineSeries, BarSeries,<br/>AreaSeries"] --> Chart["Chart"]
    Chart --> Hover["Pointer over a value:<br/>tooltip, PointHovered"]
    Chart --> Click["Click a value:<br/>PointClicked"]
    Slices["Slices"] --> Donut["DonutChart"]
    Donut --> Slice["Click a slice:<br/>SliceClicked"]
    Chart --> Image["Engine::render_to_image<br/>then save_png"]
    Donut --> Image
```

## Creating a chart

```rust checked title="src/orders.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::charts::{BarSeries, Chart, ChartCallbacks, LineSeries};

/// Adds a chart of the orders and returns of three months, and notes the value clicked.
///
/// # Arguments
///
/// * `engine` - The engine to add it to; its state is the series and index clicked.
pub fn build(engine: &mut Engine<Option<(usize, usize)>>) {
    let chart = engine.add_widget(
        Chart::new()
            .categories(["Jun", "Jul", "Aug"])
            .series(BarSeries::new("returns", [8.0, 10.0, 14.0]))
            .series(LineSeries::new("orders", [12.0, 18.0, 15.0]))
            .legend(true)
            .at(20, 20),
    );

    engine.on_point_click(chart, |clicked, _ui, _id, series, index| {
        *clicked = Some((series, index));
    });
}
```

A series has a name and its values, the first category's first. Values that are not finite are left out.

| Series | What it draws |
|---|---|
| `LineSeries::new(name, values)` | The values joined by a line two pixels wide, with a marker on each. |
| `BarSeries::new(name, values)` | A bar for each value, standing on zero. Several bar series stand side by side, or on top of each other with `Chart::stacked(true)`. |
| `AreaSeries::new(name, values)` | A line with the area between it and zero filled. |

Areas are drawn first, then bars, then lines; within a kind, in the order they were added.

| Method | What it does |
|---|---|
| `Chart::new()` | An empty chart, 330 by 210 pixels. |
| `.categories(labels)`, `set_categories(..)`, `get_categories()` | The label under each value. Labels that would run into each other are thinned out. |
| `.series(s)`, `add_series(s)`, `get_series()`, `clear_series()` | Adds, reads, or removes series. `add_series` returns the number of the series, which the events give. |
| `set_values(series, values)` | Replaces one series' values, such as when new measurements arrive. |
| `.stacked(true)`, `set_stacked(..)`, `is_stacked()` | Stacks the bar series instead of setting them side by side. |
| `.legend(true)`, `set_legend(..)`, `has_legend()` | A legend under the category labels: each series' marker or fill, and its name. |
| `.range(low, high)`, `set_range(..)`, `get_range()` | The values the axis must hold. `set_range(None)` fits the axis to the series again. |
| `.table(true)`, `set_table(..)`, `is_table()` | Shows the values as a table instead of the plot. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The plot fills the size, less the room for the labels. |

Setting these from code emits no event.

## Told apart without color

A chart must still read when it is printed in black and white, and for somebody who does not see colors apart. So each series differs by shape or by fill, not by hue:

| What | How it differs | In order |
|---|---|---|
| Lines | A `Marker` on each point | `Dot`, `HollowSquare`, `Diamond`, `HollowDot`, `Square`, `HollowDiamond` |
| Bar series | A `Fill` | `Dark`, `Hollow`, `Solid`, `Light`, `Dithered` |
| Areas | A `Fill` | `Light`, `Dithered`, `Dark`, `Hollow`, `Solid` |
| Slices | A `Fill` | `Solid`, `Dark`, `Light`, `Dithered` |

`Solid` is the series' color, `Dark` and `Light` are that color at about two thirds and a fifth of its strength, `Dithered` is a checkerboard of the color and white, and `Hollow` is white with an outline.

The chart hands these out by itself. `.marker(..)` on a `LineSeries` and `.fill(..)` on a `BarSeries` or `AreaSeries` choose one. `.color(..)` on a series gives it a color; the marker or fill stays, so the chart never depends on the color. Without a color, the first line is black and the next ones gray, and bars, areas, and slices are black.

A style's `foreground` colors the axes and the series without a color of their own, `background` the chart, and `border_color` its border.

## The value axis

The axis fits the values and always holds zero. Its ticks are 1, 2, or 5 times a power of ten apart, so the labels read 0, 10, 20, 30 and not 0, 7.5, 15, 22.5. `.range(low, high)` sets the values the axis must hold instead, for example to compare two charts; the axis still ends on ticks, and a value outside it is drawn at its edge.

## Long series

A series with more values than the plot has pixel columns is reduced to one entry for each column, which keeps the column's smallest and largest values. A spike one value wide still shows, and 100,000 values draw in well under a frame of 16 milliseconds. Markers are thinned out, and the tooltip and the events give the value nearest the pointer in its column.

## A donut chart

```rust checked title="src/sales.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::charts::{ChartCallbacks, DonutChart};

/// Adds a donut of the sales by department, and notes the slice clicked.
///
/// # Arguments
///
/// * `engine` - The engine to add it to; its state is the slice clicked.
pub fn build(engine: &mut Engine<Option<usize>>) {
    let sales = engine.add_widget(
        DonutChart::new()
            .slice("Hardware", 45.0)
            .slice("Software", 30.0)
            .slice("Support", 25.0)
            .at(20, 20),
    );

    engine.on_slice_click(sales, |clicked, _ui, _id, index| *clicked = Some(index));
}
```

The first slice starts at the top and the others follow clockwise, with a white line between two slices. The legend, on the right, gives each slice's label and its share in percent.

| Method | What it does |
|---|---|
| `DonutChart::new()` | A donut with no slices and a legend, 330 by 210 pixels. |
| `.slice(label, value)`, `add_slice(..)`, `get_slices()`, `clear_slices()` | Adds, reads, or removes slices. A value that is negative or not finite counts as zero, and has no slice. |
| `.legend(false)`, `set_legend(..)`, `has_legend()` | Without the legend, the ring is in the middle. |
| `.table(true)`, `set_table(..)`, `is_table()` | Shows each slice's label, value, and share as a table instead of the ring. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The ring is as large as the height allows. |

## Tooltips

While the pointer is over a point, a bar, or a slice, the widget's tooltip is its value: `Oct: 30 orders` (the category, the value, and the series' name) or `Hardware: 45 (45%)`. The engine shows it once the pointer rests, if [tooltips](../widgets/tooltip.md) are on (`engine.enable_tooltips()`). Without categories, the values are numbered from 1.

The charts take no keyboard focus.

## Saving a chart as a PNG file

A chart is exported like any widget, with [render-to-image](../guides/rendering-to-images.md): `Engine::render_to_image` gives an `Image`, and `save_png` writes it. A scale of 2 doubles the resolution, for print.

```rust checked title="src/export.rs"
use std::path::Path;

use pushrod::backend::Backend;
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::widget::WidgetId;

/// Saves a chart as a PNG file, at twice the resolution of the window.
///
/// # Arguments
///
/// * `engine` - The engine that holds the chart.
/// * `backend` - The backend that draws the window.
/// * `chart` - The chart or donut chart.
/// * `path` - The file to write.
///
/// # Returns
///
/// `Ok(())` once the file is written.
///
/// # Errors
///
/// Returns an error if the backend cannot render to an image, or the file cannot be written.
pub fn export<S>(
    engine: &mut Engine<S>,
    backend: &mut dyn Backend,
    chart: WidgetId,
    path: &Path,
) -> Result<()> {
    engine.render_to_image(backend, chart, 2.0)?.save_png(path)
}
```

Render the chart itself, by its own ID, as above. In a picture of a parent that holds the chart, a `Dithered` fill is left out.

## Accessibility

A screen reader hears a picture whose description lists every series and its values: `Chart: orders, line: Jun 12, Jul 18, Aug 15; returns, bars: Jun 8, Jul 10, Aug 14`, or `Donut chart: Hardware 45 (45%), Software 30 (30%), Support 25 (25%)`. After 50 values, a series is summed up: how many more there are, and its smallest and largest values.

`set_table(true)` shows the values as a table instead of a drawing, for users who read numbers better than shapes: a row for each category and a column for each series. Rows that do not fit are counted on the last line. Offer it with a check box or a menu item.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PointClicked { id, series, index }` | A point or a bar is clicked | `on_point_click(id, \|state, ui, id, series, index\| ..)` |
| `PointHovered { id, series, index }` | The pointer comes over a point or a bar; not again until it is over another | `on_point_hover(id, \|state, ui, id, series, index\| ..)` |
| `SliceClicked { id, index }` | A donut's slice is clicked | `on_slice_click(id, \|state, ui, id, index\| ..)` |

`series` and `index` count from 0: the series in the order they were added, and the value within its series. Where a line crosses a bar, the line's point is found first.

These are [custom events](../events/custom-events.md); their callbacks come from the `ChartCallbacks` trait, implemented for `Engine`. A disabled chart reports nothing.

## In a form file

`extra.charts` takes the common properties, `categories` (text, one label on each line), `lines`, `bars`, and `areas` (text, one series on each line: a name, a colon, and the values, such as `orders: 12, 18, 15`), `stacked`, `legend`, `table`, and `range` (text such as `0, 100`; empty to fit the values).

`extra.donut_chart` takes the common properties, `slices` (text, one slice on each line, such as `Hardware: 45`), `legend`, and `table`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Charts**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt Charts, Swift Charts, Excel's chart types, Edward Tufte's data-ink guidance. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
