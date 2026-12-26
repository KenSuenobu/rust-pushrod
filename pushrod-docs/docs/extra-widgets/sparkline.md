---
sidebar_position: 4.75
title: Sparkline
description: "A word-sized trend line or bars for a table cell or a line of text."
---

# Sparkline

A table of figures hides trends, and a full chart for every row is too big. `Sparkline` (module `pushrod_extra_widgets::sparkline`, registered as `extra.sparkline`) is a tiny line, or bars, with no axes. The last point is marked. It only displays: it takes no focus or input.

![Three table rows, Orders, Returns, and Signups, each with a small trend line ending in a dot, and the last value beside it](/img/screenshots/sparkline.png)

```mermaid
flowchart LR
    Values["Values"] --> Widget["Sparkline widget"]
    Text["A cell's text<br/>3, 5, 4, 6"] --> Painter["Sparkline cell painter"]
    Painter --> Table["TableView::cell_painter"]
```

## Creating one

```rust checked title="src/orders.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::sparkline::Sparkline;

/// Adds a trend of the week's orders, with a dashed line at the target of 8.
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
pub fn build(engine: &mut Engine<()>) {
    engine.add_widget(
        Sparkline::new([3.0, 5.0, 4.0, 6.0, 8.0, 7.0, 9.0, 12.0])
            .reference(8.0)
            .min_max(true)
            .at(20, 20),
    );
}
```

| Method | What it does |
|---|---|
| `Sparkline::new(values)` | A line through the values, 175 by 29 pixels, scaled to fit them. Values that are not finite are left out. |
| `set_values(..)`, `get_values()` | Replaces or reads the values. |
| `.bars(true)`, `set_bars(..)`, `is_bars()` | Bars instead of a line. They stand on zero. |
| `.min_max(true)`, `set_min_max(..)`, `has_min_max()` | An open square on the first smallest and first largest value. |
| `.reference(n)`, `set_reference(..)`, `get_reference()` | A dashed line at a value. `set_reference(None)` removes it. |
| `.range(low, high)`, `set_range(..)`, `get_range()` | A fixed scale. `set_range(None)` fits the scale to the values again. |
| `cell_painter()` | A painter with this look for a table's cells. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The line fills the size. |

In a form file, `extra.sparkline` takes the common properties, `values` (text, numbers separated by commas or spaces), `bars`, `min_max`, `reference`, and `range` (text such as `0, 12`; empty to fit the values).

## Scales

Each sparkline is scaled to its own values, which shows its shape. To compare several, such as the rows of a table, give them the same `range`. Values outside a fixed range are drawn at its edge, and a reference line outside it is left out.

## In a table

`TableView::cell_painter(column, painter)` draws a column's cells with a callback in place of their text. `Sparkline::cell_painter()` returns such a callback: it reads the values from each cell's text. It is white on a selected row, like the text. A row of 38 pixels draws as in the picture above; in a taller row the line stays 29 pixels high, in the middle.

```rust checked
use pushrod_extra_widgets::sparkline::Sparkline;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// Returns a table whose second column is drawn as trend lines on one scale.
pub fn trends() -> TableView {
    TableView::new(VecTable::new([
        ["Orders", "3, 5, 4, 6, 8, 7, 9, 12"],
        ["Returns", "4, 3, 3, 2, 3, 2, 1, 1"],
    ]))
    .row_height(38)
    .column(TableColumn::new("Name", 108))
    .column(TableColumn::new("Trend", 183).sortable(false))
    .cell_painter(1, Sparkline::new([]).range(0.0, 12.0).cell_painter())
}
```

The text stays in the model, so a screen reader hears every value in the cell, and a click on a sortable header would sort by that text: make the column not sortable.

## Accessibility

A screen reader hears a picture whose description is `first 3, last 12, minimum 3, maximum 12`, after your own description if you set one.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| (none) | It only displays | (none) |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Sparkline**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Edward Tufte's sparklines, Excel sparklines. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
