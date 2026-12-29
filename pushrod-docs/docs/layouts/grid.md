---
sidebar_position: 6
title: Grid
description: The Grid layout places children in cells of rows and columns, with spans, per-row and per-column minimum sizes and stretch, spacing, and cell alignment, for keypads, property sheets, and dashboards.
---

# Grid

`Grid` in `pushrod::layout` places a container's children in cells of rows and columns, so they line up in both directions. A cell can span several rows and columns. Use it for calculator keypads, property sheets, and dashboards.

![A Grid tile: a calculator keypad with a display across the top and a 0 key two columns wide](/img/screenshots/grid.png)

## Building a grid

| Call | Effect |
|---|---|
| `Grid::new()` | No spacing, no margins, no stretch, and each child's own alignment in its cell. |
| `.spacing(px)` | The same gap between rows and between columns. |
| `.row_spacing(px)` | Pixels between rows. |
| `.column_spacing(px)` | Pixels between columns. |
| `.margins(Margin)` | Space kept inside the container's edges, such as `Margin::all(12)`. |
| `.align(Alignment)` | Places every child in its cell, in place of each child's own alignment. `Alignment::new(Align::Fill, Align::Fill)` makes keys fill their cells. |
| `.row_min(row, px)` | Keeps a row at least that tall, even when it is empty. |
| `.column_min(column, px)` | Keeps a column at least that wide, even when it is empty. |
| `.row_stretch(row, factor)` | The row's share of extra height; `0` (the default) keeps its preferred height. |
| `.column_stretch(column, factor)` | The column's share of extra width; `0` (the default) keeps its preferred width. |
| `.place(child, row, column, row_span, column_span)` | Puts a child in a cell, from row and column `0` at the upper left. A span of `0` counts as `1`. Placing a child again moves it. |

Rows and columns are counted from `0`. A grid has at most 1024 rows and 1024 columns: a cell placed past them is moved inside, and settings past them are ignored.

## How the cells are sized

```mermaid
flowchart TD
    A["Each row and column starts at its row_min or column_min"] --> B["Children in one cell raise their row and column to their size"]
    B --> C["Spanning children, shortest spans first, add what their rows or columns lack together"]
    C --> D["Measure: rows and columns, spacing, and margins give the minimum and preferred size"]
    D --> E{"Container larger than preferred?"}
    E -- yes --> F["Rows and columns with stretch share the extra"]
    E -- no --> G["Rows and columns shrink toward their minimum"]
    F --> H["Each child is placed in its cell, with its margin and alignment"]
    G --> H
```

- A column is as wide as the widest **preferred** width of the children in it, and a row as tall as its tallest child; the grid's minimum size uses each child's **minimum** size the same way. A child's `LayoutParams::margin` counts as part of its size.
- A spanning child, such as a display across four columns, widens its columns only when they are too small for it together, spacing included. The missing pixels go to the spanned columns that stretch, in proportion to their factors, or to all of them equally when none stretches.
- With room to spare and no stretch, the grid keeps its preferred size at the upper left-hand corner. `LayoutParams::stretch` is not used by a grid: the factors belong to rows and columns.
- A hidden child is not placed, and leaves its row or column empty. An empty row or column has no size unless it has a minimum, but keeps its spacing.
- A visible child that was never placed gets a cell of its own in column `0`, in a new row below the others, so nothing goes missing.

## Example

A small keypad: a display across the top, and a `0` key two columns wide.

```rust checked
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::geometry::{point, size};
use pushrod::layout::{Align, Alignment, Grid, Margin};
use pushrod::root_widget::RootWidget;

fn main() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(220, 200))));

    let display = cache.add_child(0, Box::new(RootWidget::new(size(100, 28))));
    let one = cache.add_child(0, Box::new(RootWidget::new(size(40, 30))));
    let two = cache.add_child(0, Box::new(RootWidget::new(size(40, 30))));
    let zero = cache.add_child(0, Box::new(RootWidget::new(size(40, 30))));
    let mut grid = Grid::new()
        .spacing(6)
        .margins(Margin::all(12))
        .align(Alignment::new(Align::Fill, Align::Fill))
        .column_stretch(0, 1)
        .column_stretch(1, 1);

    grid.place(display, 0, 0, 1, 2)
        .place(one, 1, 0, 1, 1)
        .place(two, 1, 1, 1, 1)
        .place(zero, 2, 0, 1, 2);
    cache.get_mut(0).unwrap().set_layout(Box::new(grid));
    cache.draw_loop(&mut HeadlessBackend::new(size(220, 200)));

    // 196 pixels inside the margins, less the 6 pixel gap: two columns of 95.
    assert_eq!(cache.get(two).unwrap().get_origin(), point(113, 46));
    assert_eq!(cache.get(zero).unwrap().get_size(), size(196, 30));

    // Wider: both columns stretch, and the 0 key still spans both.
    cache.get_mut(0).unwrap().set_size(size(320, 200));
    cache.draw_loop(&mut HeadlessBackend::new(size(320, 200)));
    assert_eq!(cache.get(two).unwrap().get_origin(), point(163, 46));
    assert_eq!(cache.get(zero).unwrap().get_size(), size(296, 30));
}
```

`cargo run -p pushrod-sdl2 --example calculator` shows a working calculator keypad. **Wider** and **Narrower** switch between the two widths of the design mockup, and the line under it shows the keypad's `LayoutChanged` event. The Showcase has a **Grid Layout** page:

![The Grid Layout page of the Showcase: a calculator keypad at 220 and 320 pixels wide](/img/screenshots/showcase-page-grid-layout.png)

## Right to left

In a right-to-left container, column `0` is at the right. See [Right-to-left layout](../concepts/right-to-left.md).

## Form files

A form file cannot store a `Grid`; set it in code after the form is loaded.

## Engine event

`LayoutChanged { container }` is emitted each time a grid arranges its children, once for each layout pass. See [Engine events](../events/engine-events.md) and [Layouts Overview](./layouts-overview.md).

## Design credits

Inspired by: Grid layouts in Qt and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
