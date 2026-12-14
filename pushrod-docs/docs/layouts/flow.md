---
sidebar_position: 4
title: Flow
description: The Flow layout places children left to right and wraps them onto new rows when the width runs out, for tag lists, icon views, and wrapping toolbars.
---

# Flow

`Flow` in `pushrod::layout` places a container's children left to right, and starts a new row when the next child would pass the right edge. Narrowing the container makes more rows; widening it makes fewer. Use it for tag lists, icon views, and toolbars that wrap.

![A Flow tile: eight tags wrapped onto two rows](/img/screenshots/flow.png)

## Building a flow

| Call | Effect |
|---|---|
| `Flow::new()` | No spacing, no margins, rows at the start, and each child's own vertical alignment. |
| `.spacing(px)` | The same gap between children and between rows. |
| `.column_spacing(px)` | Pixels between neighboring children of a row. |
| `.row_spacing(px)` | Pixels between rows. |
| `.margins(Margin)` | Space kept inside the container's edges, such as `Margin::all(12)`. |
| `.align(Align)` | Places every child vertically in its row with `Align::Start`, `Center`, `End`, or `Fill`, in place of each child's own alignment. |
| `.row_align(Align)` | Places each row across the width: `Align::Start` (the default), `Center`, or `End`. `Fill` widens the row's children equally, up to their maximum, until the row is full. |

Every child keeps its **preferred** size, and its `LayoutParams::margin` is kept around it. A row is as tall as its tallest child. A child wider than the whole container gets a row of its own and shrinks toward its **minimum**. `LayoutParams::stretch` is not used by a flow.

## Height for width

The height a flow needs depends on its width. `Flow::height_for_width(children, width)` reports it, and `measure` uses it for the container's current width, so a [Column](./row-and-column.md) around a flow makes room for its rows.

A container is measured before its parent gives it a width. When that width turns out to be different, the layout pass measures the flow again and arranges its parents again, in the same frame.

```mermaid
flowchart TD
    A["Measure the flow at its current width"] --> B["Parent arranges and gives it a width"]
    B --> C{"Width changed?"}
    C -- no --> F["Arrange the flow's children"]
    C -- yes --> D["Measure the flow again"]
    D --> E{"Height changed?"}
    E -- yes --> B2["Measure and arrange the parents again"]
    B2 --> F
    E -- no --> F
```

A column gives a child its preferred width, and a flow prefers to be one row, so it wraps at the column's width. To center or end-align rows across the whole column, also give the flow `Align::Fill` horizontally, or it is only as wide as its content.

## Example

A list of tags that wraps when the window is narrowed, with a line below it that moves down as rows are added:

```rust checked
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::WidgetCache;
use pushrod::geometry::{point, size};
use pushrod::layout::{Align, Alignment, Column, Flow, LayoutParams};
use pushrod::root_widget::RootWidget;

fn main() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(400, 200))));

    let tags = cache.add_child(0, Box::new(RootWidget::new(size(0, 0))));
    let below = cache.add_child(0, Box::new(RootWidget::new(size(100, 20))));
    let boxes: Vec<_> = (0..5)
        .map(|_| cache.add_child(tags, Box::new(RootWidget::new(size(60, 24)))))
        .collect();
    let widget = cache.get_mut(tags).unwrap();

    widget.set_layout(Box::new(Flow::new().spacing(8)));
    widget.set_layout_params(LayoutParams {
        alignment: Alignment::new(Align::Fill, Align::Start),
        ..LayoutParams::default()
    });
    cache
        .get_mut(0)
        .unwrap()
        .set_layout(Box::new(Column::new()));

    // Wide enough for one row of five tags.
    cache.draw_loop(&mut HeadlessBackend::new(size(400, 200)));
    assert_eq!(cache.get(below).unwrap().get_origin(), point(0, 24));

    // Narrower: two tags on each row, so three rows.
    cache.get_mut(0).unwrap().set_size(size(140, 200));
    cache.draw_loop(&mut HeadlessBackend::new(size(400, 200)));
    assert_eq!(cache.get(boxes[2]).unwrap().get_origin(), point(0, 32));
    assert_eq!(cache.get(below).unwrap().get_origin(), point(0, 88));
}
```

`cargo run -p pushrod-sdl2 --example tag_list` shows a tag list in a window you can resize. **Add tag** and **Remove tag** change the list, and the line under it shows the tag list's `LayoutChanged` event. The Showcase has a **Flow Layout** page:

![The Flow Layout page of the Showcase: tags in a wide panel and a narrow one](/img/screenshots/showcase-page-flow-layout.png)

## Right to left

In a right-to-left container the rows run from the right. See [Right-to-left layout](../concepts/right-to-left.md).

## Form files

A form file cannot store a `Flow`; set it in code after the form is loaded.

## Engine event

`LayoutChanged { container }` is emitted each time a flow arranges its children, once for each layout pass. See [Engine events](../events/engine-events.md) and [Layouts Overview](./layouts-overview.md).
