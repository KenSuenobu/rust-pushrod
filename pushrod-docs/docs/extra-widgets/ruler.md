---
sidebar_position: 4.9
title: Ruler
description: "A horizontal or vertical scale with a pointer line and draggable markers."
---

# Ruler

Layout tools, image editors, and text editors show a ruler along the edge of their work area, with the pointer's position and draggable markers such as margins, tab stops, and guides. `Ruler` (module `pushrod_extra_widgets::ruler`, registered as `extra.ruler`) is that scale, horizontal or vertical.

![Two steps: a horizontal ruler in inches and a vertical one beside a work area, with a pointer line and two markers; and the left marker dragged, with a guide line below it](/img/screenshots/ruler.png)

```mermaid
flowchart LR
    View["Container or CanvasView"] -->|scroll and zoom| Ruler
    Pointer["Pointer over the view"] -->|pointer line| Ruler
    Ruler -->|drag a marker| Event["MarkerMoved"]
```

## Creating one

A ruler follows a view once you name the view and call `install_rulers` once. Line the two up: a horizontal ruler starts at the view's left edge, a vertical one at its top edge.

```rust checked title="src/layout.rs"
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod_extra_widgets::ruler::{Ruler, RulerCallbacks, RulerOrientation, RulerUnit};
use pushrod_widgets::container::Container;

/// Adds a page view with a ruler above it and one beside it.
///
/// # Arguments
///
/// * `engine` - The engine to add them to, whose state is the left margin in inches.
pub fn build(engine: &mut Engine<f64>) {
    let view = engine.add_widget(Container::new(
        point(40, 34),
        size(400, 200),
        size(900, 700),
    ));
    let top = engine.add_widget(
        Ruler::new(RulerOrientation::Horizontal)
            .unit(RulerUnit::Inches)
            .markers([0.6, 3.4])
            .view(view)
            .at(40, 12),
    );

    engine.add_widget(
        Ruler::new(RulerOrientation::Vertical)
            .unit(RulerUnit::Inches)
            .view(view)
            .at(12, 34)
            .size(28, 200),
    );
    engine.install_rulers();
    engine.on_marker_move(top, |margin, _ui, _id, index, position| {
        if index == 0 {
            *margin = position;
        }
    });
}
```

| Method | What it does |
|---|---|
| `Ruler::new(orientation)` | `RulerOrientation::Horizontal` (400 by 22 pixels) or `Vertical` (28 by 400), in pixels, with no markers. |
| `.unit(u)`, `set_unit(..)`, `get_unit()` | `RulerUnit::Pixels`, `Points`, `Millimeters`, or `Inches`, at 96 pixels to the inch. Markers stay in place when the unit changes. |
| `.zero(px)`, `set_zero(..)`, `get_zero()` | Where the number 0 is, in unzoomed pixels, such as a page's margin. |
| `.scale(n)`, `set_scale(..)`, `get_scale()` | The zoom factor, from 0.001 to 1000. |
| `set_offset(px)`, `get_offset()` | How far the content is scrolled, in zoomed pixels. |
| `.markers(list)`, `set_markers(..)`, `get_markers()` | The draggable markers, in the ruler's unit. |
| `.view(id)`, `set_view(..)`, `get_view()` | The view the ruler measures. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

The numbers step by 1, 2, or 5 times a power of ten, so they stay readable at any zoom, with ten, five, or two ticks to each.

## Following a view

After `engine.install_rulers()`, every ruler with a view shows a line where the pointer is over that view. It also takes:

- the scroll offset of a `Container`;
- the scroll offset and zoom of a [`CanvasView`](canvas-view.md), allowing for its 1-pixel frame so that the ticks line up with the content.

It reads them when the view reports a change and when the pointer moves. For any other view, call `set_offset` and `set_scale` yourself.

## Mouse

Drag a marker to move it; it stops at the ends of the ruler. While you drag, a gray guide line runs from the marker across the view (26 pixels long when the ruler follows no view). A ruler takes no keyboard focus.

In a form file, `extra.ruler` takes the common properties, `orientation` (`horizontal` or `vertical`), `unit` (`pixels`, `points`, `millimeters`, or `inches`), `zero`, `scale`, and `markers` (numbers separated by commas). Colors set with `set_style` change the background, the ticks, markers, and frame (`border_color`), and the numbers (`foreground`). A ruler is not mirrored right to left.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `MarkerMoved { id, index, position }` (a custom event) | A marker is dragged | `on_marker_move(id, \|state, ui, id, index, position\| ..)`, from `RulerCallbacks` |

In the outline drawing mode a drag posts `MarkerMoved` once, on release, and shows no guide line.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Ruler**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSRulerView, KDE KRuler, MUI Scale, word-processor and layout-program rulers. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
