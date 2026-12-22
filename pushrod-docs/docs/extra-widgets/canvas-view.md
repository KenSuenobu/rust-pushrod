---
sidebar_position: 7
title: Canvas view
description: "A scrollable, zoomable surface holding positioned items, with a grid, snapping, click and rubber-band selection, moving, z-order, and connectors between items."
---

# Canvas view

`CanvasView` (module `pushrod_extra_widgets::canvas_view`, registered as `extra.canvas_view`) is a scrollable, zoomable surface holding positioned items: the base of a diagram editor, a node graph, a floor plan, or a form designer. It has a content area of its own size and shows part of it, scaled by a zoom factor. The canvas owns hit-testing, selection, moving, and z-order; what an item means is the application's.

Each item is a widget placed at a rectangle in **content coordinates**: any widget, or a `CanvasItem`, a shape drawn by a closure. `CanvasItem::labeled("Load")` is the gray labelled box of a node graph.

It is drawn flat: a white surface with a one-pixel black border, an optional grid of gray dots or lines, black connectors, a small black handle at each corner of a selected item, and a dotted rubber band. No bevels or shadows.

![Four steps: a canvas with a dotted grid holding Load, Filter, Sort, and Save boxes joined by right-angled connectors; Filter clicked and selected, with a handle at each corner (SelectionChanged); a dotted rubber band dragged around Filter and Sort, selecting both; and the two dragged to the right, snapping to the grid, with the connectors following (ItemsMoved)](/img/screenshots/canvas-view.png)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Moving: press on an item (SelectionChanged if it was not selected)
    Idle --> Banding: press on empty space
    Idle --> Panning: middle button, or Space and the left button
    Moving --> Idle: release (ItemsMoved if it moved), or Escape
    Banding --> Idle: release (SelectionChanged if it changed), or Escape
    Panning --> Idle: release (ViewChanged as it pans)
    Idle --> Idle: wheel scrolls, Ctrl+wheel zooms (ViewChanged), arrow keys nudge (ItemsMoved)
```

## Creating it

```rust checked title="src/pipeline.rs"
use pushrod::engine::Engine;
use pushrod::geometry::{Point, rect, size};
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::canvas_view::{
    CanvasGrid, CanvasItem, CanvasView, CanvasViewCallbacks, ConnectorStyle,
};

/// What the application remembers about its pipeline diagram.
#[derive(Debug, Default)]
pub struct Diagram {
    /// How many steps are selected.
    pub selected: usize,
    /// The distance of the last move.
    pub last_move: Point,
}

/// Adds a canvas with three connected steps on a dotted grid that items snap to.
///
/// # Arguments
///
/// * `engine` - The engine to add the canvas to.
///
/// # Returns
///
/// The canvas's ID.
pub fn build(engine: &mut Engine<Diagram>) -> WidgetId {
    let mut canvas = CanvasView::new(size(800, 600))
        .grid(CanvasGrid::Dots { spacing: 20 })
        .snap(true)
        .at(10, 10)
        .size(400, 240);

    let load = canvas.add_item(rect(20, 20, 80, 30), CanvasItem::labeled("Load"));
    let filter = canvas.add_item(rect(160, 20, 80, 30), CanvasItem::labeled("Filter"));
    let save = canvas.add_item(rect(300, 60, 80, 30), CanvasItem::labeled("Save"));

    canvas.add_connector(load, filter, ConnectorStyle::RightAngle);
    canvas.add_connector(filter, save, ConnectorStyle::RightAngle);

    let canvas = engine.add_widget(canvas);

    engine.on_selection_change(canvas, move |diagram, ui| {
        diagram.selected = ui
            .get::<CanvasView>(canvas)
            .map_or(0, |view| view.selection().len());
    });
    engine.on_items_move(canvas, |diagram, _ui, _id, delta| diagram.last_move = delta);
    canvas
}
```

| Builder | What it sets | Default |
|---|---|---|
| `CanvasView::new(content_size)` | An empty canvas whose content area is `content_size` pixels at actual size. | |
| `.zoom(factor)` | The zoom factor, from 0.1 to 8. | 1 |
| `.grid(grid)` | `CanvasGrid::None`, `Dots { spacing }`, or `Lines { spacing }`; the spacing is in content pixels. | `None` |
| `.snap(bool)` | Whether moved items snap to the grid. | `false` |
| `.scroll_bars(bars)` | The container's `ScrollBars`: `Never`, `Auto`, or `Always`. | `Never` |
| `.item(bounds, widget)` | Adds an item at a rectangle in content coordinates. | |
| `.connector(from, to, style)` | Joins two items (by item ID) with a `ConnectorStyle::Straight` or `RightAngle` line. | |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, border included. | 400 by 300 |

An item ID is the number `add_item` returns: 0 for the first item, 1 for the next, and so on. A removed item's ID is not used again. Items added with `.item` take IDs in the same order.

In a form file, `extra.canvas_view` takes the common properties and `content_width` (int), `content_height` (int), `zoom` (float), `grid` (text: `none`, `dots`, or `lines`), `grid_spacing` (int), and `snap` (bool). Any other `grid` is refused when the form loads. The application adds the items.

### Painting your own items

`CanvasItem::new` takes a closure that paints the item. It is given the painter, the item's size on screen (already scaled), and the zoom, so the drawing can scale its own line widths and text:

```rust
use pushrod::color::Color;
use pushrod::geometry::{rect, size};
use pushrod_extra_widgets::canvas_view::{CanvasItem, CanvasView};

fn add_marker(canvas: &mut CanvasView) -> usize {
    canvas.add_item(
        rect(40, 40, 24, 24),
        CanvasItem::new(|p, size, _zoom| {
            p.fill_rect(rect(0, 0, size.w, size.h), Color::BLACK);
        }),
    )
}

let mut canvas = CanvasView::new(size(800, 600));

assert_eq!(add_marker(&mut canvas), 0);
```

## Methods

| Method | What it does |
|---|---|
| `add_item(bounds, widget)` / `remove_item(id)` | Adds an item (returning its ID) or removes one, with its connectors. |
| `items()` / `len()` / `is_empty()` | The item IDs from back to front, and how many there are. |
| `item_bounds(id)` / `set_item_bounds(id, bounds)` | Reads or sets an item's rectangle, in content coordinates. |
| `item_widget(id)` | The ID of the item's widget, once the canvas is in a window: use it with `ui.get_mut` to change the item. |
| `item_at(point)` | The front-most item at a point in content coordinates. |
| `bring_to_front(id)` / `send_to_back(id)` | Change the z-order. |
| `add_connector(from, to, style)` / `remove_connector(index)` / `connectors()` | Add, remove, and read the connectors. |
| `connector_path(index)` | The points a connector is drawn through, in content coordinates. |
| `selection()` / `is_selected(id)` / `set_selection(&[ids])` | Read or set the selected items. Setting it posts no event. Set from `on_selection_change` while an item is pressed, the drag that follows moves the new selection, as long as the pressed item is still in it. |
| `move_selection(delta)` | Moves the selected items, kept inside the content area (unless they already overhang it); returns the distance they moved. Posts no event. |
| `get_zoom()` / `set_zoom(factor)` / `zoom_at(factor, anchor)` | Read or set the zoom. `zoom_at` keeps the content under `anchor` (a point in the canvas) where it is. |
| `offset()` / `scroll_to(offset)` | Read or set the scroll offset, in zoomed pixels. |
| `viewport_size()` / `visible_content()` | The size of the visible area, and the part of the content it shows. |
| `to_content(point)` / `to_view(point)` | Convert between a point in the canvas and a point in the content. |
| `content_size()` / `set_content_size(size)` | Read or set the size of the content area. |
| `get_grid()` / `set_grid(grid)`, `snaps()` / `set_snap(bool)`, `get_scroll_bars()` / `set_scroll_bars(bars)` | Change the grid, snapping, and scroll bars after creating it. |
| `snap_point(point)` | The nearest grid point (the point itself when not snapping). |

## Mouse and keyboard

| Action | What it does |
|---|---|
| **Click** an item | Selects it alone. |
| **Shift-click** or **Ctrl-click** an item | Adds it to the selection, or removes it. |
| **Click** empty space | Clears the selection. |
| **Drag** on empty space | Draws a dotted rubber band; the items it touches are selected (added to the selection with Shift or Ctrl). |
| **Drag** an item | Moves the whole selection. With snapping, the dragged item's top left corner lands on the grid. |
| **Wheel** / **Shift+wheel** | Scrolls up and down, or sideways. |
| **Ctrl+wheel** | Zooms in or out by a quarter per notch, around the pointer. |
| **Middle-button drag**, or **Space** and drag | Pans. |
| **Arrow keys** | Nudge the selection by one pixel, or by one grid step while snapping. |
| **Escape** | Cancels the drag in progress: the items go back, or the selection is restored. |

A move is **live** (the items follow the pointer) or shows **dotted outlines** that the items jump to on release, following the canvas's own [drawing mode](../platforms/drawing-modes.md) or, without one, the engine's.

## Events

| Event | When | Callback |
|---|---|---|
| `SelectionChanged { id }` | The selection changed | the core `engine.on_selection_change(id, \|state, ui\| ..)`; read `selection()` |
| `ItemsMoved { id, delta }` | A drag or a nudge finished, having moved the selection by `delta` content pixels | `on_items_move(id, \|state, ui, id, delta\| ..)` |
| `ViewChanged { id, zoom, offset }` | The view zoomed, scrolled, or panned | `on_view_change(id, \|state, ui, id, zoom, offset\| ..)` |

`SelectionChanged` is the standard event. `ItemsMoved` and `ViewChanged` are [custom events](../events/custom-events.md) whose payloads are the structs of the same names; `engine.on_custom::<ItemsMoved, _>(..)` receives every canvas's. Their callbacks come from the `CanvasViewCallbacks` trait, implemented for `Engine`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and adding, removing, and restacking items emit the usual engine events.

## Notes

- **Items are not operated.** The canvas takes every press, so a button placed as an item is selected and moved, not clicked: the canvas is a surface for arranging things. The keyboard does not operate items either: the canvas clears `FOCUSABLE`, `DEFAULT_ACTION`, and `CANCEL_ACTION` (the `OPERATED` constant) on every widget of an item, so none is a Tab stop, is typed into, or answers Return or Escape. A mnemonic in an item's label (`"_Run"`) is still activated by the core, so give item widgets labels without one. Change an item through `item_widget(id)`.
- **Zooming widgets.** Every item's rectangle is scaled by the zoom. A `CanvasItem` is told the zoom and scales its drawing (`labeled` scales its text); any other widget is resized but draws its text at its usual size.
- **Only visible items are painted.** An item outside the visible area is hidden, so it costs nothing to paint; the grid and connectors are drawn for the visible part only. A grid finer than four pixels on screen is not drawn.
- **Scroll bars** are off by default, since the wheel and panning reach everything; turn them on with `.scroll_bars(ScrollBars::Auto)`. While a scroll bar is held (an arrow repeating, the thumb dragged), the grid, connectors, handles, and `ViewChanged` follow on every frame.
- **Moves stay inside the content.** Items stop at the edges of the content area; make it larger with `set_content_size`. A selection that already overhangs an edge (placed there, or left there when the content shrank) is not held back along that axis: it moves the way it is pushed.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Canvas View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Tk's Canvas, Qt's Graphics View, JavaFX's scene graph, the node canvases of egui and Dear ImGui add-ons. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's form designer and the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md)'s node graph build on it.
