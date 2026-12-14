---
sidebar_position: 8
title: Pointer shapes
description: Pushrod's own pointer set, a shape per region of a widget, drag feedback, busy states, hiding the pointer while typing, and system pointers.
---

# Pointer shapes

The pointer's shape tells the user what will happen: text can be selected, a divider can be dragged, a link can be followed, a drop will be refused. Pushrod **draws its own pointer set**, so the pointer looks the same on Linux, macOS, and Windows.

![Pushrod's pointer set at 2x: arrow, text, link, wait, progress, crosshair, move, the four resize arrows, column, row, not allowed, no drop, copy, grab, grabbing, zoom in, zoom out, help, and cell](/img/screenshots/pointer-set.png)

Each shape is drawn in the flat style, black with a one-pixel white outline, at the display's scale factor (1x, 2x, ...). The backend shows it as a hardware cursor, so it moves as smoothly as a system cursor. It is drawn again when the window moves to a display with another scale factor.

## Shapes

`PointerShape` (in `pushrod::pointer`) names a shape. The `cursor` property stores the name in the second column.

| Shape | Name | Use |
|---|---|---|
| `Arrow` | `arrow` | The normal pointer. |
| `Text` | `text` | Text can be selected or typed. |
| `Link` | `link` | A link can be followed. |
| `Wait` | `wait` | Busy; input is blocked. |
| `Progress` | `progress` | Busy, but input still works. |
| `Crosshair` | `crosshair` | Precise selection. |
| `Move` | `move` | The item can be moved. |
| `ResizeEW`, `ResizeNS` | `ew_resize`, `ns_resize` | Resize horizontally or vertically. |
| `ResizeNWSE`, `ResizeNESW` | `nwse_resize`, `nesw_resize` | Resize diagonally. |
| `ColumnResize`, `RowResize` | `col_resize`, `row_resize` | Resize a column or row, or move a divider. |
| `NotAllowed` | `not_allowed` | The action is not allowed. |
| `NoDrop` | `no_drop` | The dragged item cannot be dropped here. |
| `Copy` | `copy` | Dropping copies the dragged item. |
| `Grab`, `Grabbing` | `grab`, `grabbing` | Content can be grabbed, or is being dragged. |
| `ZoomIn`, `ZoomOut` | `zoom_in`, `zoom_out` | Magnify or reduce. |
| `Help` | `help` | Help is available. |
| `Cell` | `cell` | Select cells. |
| `Custom(ImageId)` | `custom:<id>` | An image resource; see [Custom shapes](#custom-shapes). |

`pushrod::pointer::artwork(shape, scale)` returns the drawn image (RGBA pixels and the hotspot), the same on every system.

## Which shape shows

```mermaid
flowchart TD
    A[Pointer moves or a button is pressed] --> B{Busy Wait here?}
    B -- yes --> W[Wait]
    B -- no --> C{Drag in progress?}
    C -- yes --> D{Target under the pointer accepts?}
    D -- yes --> CM[Copy, or Move for a moving source]
    D -- no --> ND[NoDrop]
    C -- no --> E{A widget holds the pointer?}
    E -- yes --> K[The shape from the press]
    E -- no --> F{Busy Progress here?}
    F -- yes --> P[Progress]
    F -- no --> G[Widget under the pointer]
    G --> H{Disabled, or outside the open dialog?}
    H -- yes --> AR[Arrow]
    H -- no --> I{pointer_shape answers?}
    I -- yes --> S[That shape]
    I -- no --> J{cursor property set?}
    J -- yes --> S2[That shape]
    J -- no --> L[Ask the parent; the root shows Arrow]
```

### A shape per region

A widget whose regions want different shapes implements `Widget::pointer_shape`. It gets the pointer position relative to the widget and returns a shape, or `None` to fall back to the widget's `cursor` property, then to its parent.

```rust checked title="src/main.rs"
use pushrod::geometry::{Point, point, size};
use pushrod::paint::{self, Painter};
use pushrod::pointer::PointerShape;
use pushrod::widget::{Widget, WidgetCore};

/// A ruler: the left half resizes, the right half shows the parent's shape.
struct Ruler {
    core: WidgetCore,
}

impl Widget for Ruler {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, pushrod::color::Color::WHITE);
    }

    fn pointer_shape(&self, at: Point) -> Option<PointerShape> {
        (at.x < self.get_size().w as i32 / 2).then_some(PointerShape::ResizeEW)
    }
}

fn main() {
    let ruler = Ruler {
        core: WidgetCore::new(point(0, 0), size(200, 20)),
    };

    assert_eq!(ruler.pointer_shape(point(10, 5)), Some(PointerShape::ResizeEW));
    assert_eq!(ruler.pointer_shape(point(150, 5)), None);
}
```

For one shape over the whole widget, set its `cursor` property instead, in code or in a form file:

```rust
widget.set_cursor(Some(PointerShape::Link));
engine.set_widget_property(id, "cursor", &PropertyValue::Text("link".into()))?;
```

An empty `cursor` (the default) shows the parent's shape. Form files store the property only when it is set.

### Holding the pointer

While a button is held on a widget (dragging a divider or a slider thumb), the shape it had at the press stays until the release, even when the pointer leaves the widget.

### The standard widgets

| Widget | Shape |
|---|---|
| [Text field](../widgets/text-field.md) | `Text` over the edit area, `Arrow` over a shown accessory (the clear button, the search magnifier). |
| [Split view](../widgets/split-view.md) | `ColumnResize` over a divider between panes side by side, `RowResize` between stacked panes; the arrow over the panes. |
| [Table view](../widgets/table-view.md) | `ColumnResize` over the right edge of a header, where a press resizes the column. |
| Any disabled widget | `Arrow`. |

## Drag feedback

During a [drag](./drag-and-drop-within-the-application.md) the pointer shows `Copy` over a target that accepts the payload, `Move` instead for a source made with `DragSource::moves(true)`, and `NoDrop` everywhere else, including over a target that refuses the payload.

```rust
engine.set_drag_source(row, DragSource::new(|| DragPayload::new(Row(3))).moves(true));
```

## Busy

```rust
ui.set_busy(Busy::Wait); // blocks input, shows Wait
ui.set_busy(Busy::Progress); // keeps input, shows Progress
ui.set_busy(Busy::Idle); // back to normal
ui.set_busy_subtree(panel, Busy::Wait); // only over one widget and its descendants
```

`Busy::Wait` drops pointer input over the busy widgets, and key input while the focused widget is busy; a button already held can still be released. The nearest busy subtree around a widget decides its state; a widget in no busy subtree follows the window's state. Every change emits `BusyChanged { scope, busy }`, where `scope` is the subtree's root or `None` for the window. The same calls are on `engine.widgets()`.

## Hiding the pointer while typing

As on macOS and Windows, the pointer hides when text is typed into a text field and comes back when the mouse moves or a button is pressed. Turn it off with `engine.set_hide_pointer_while_typing(false)` (or `ui.widgets().set_hide_pointer_while_typing(false)` from a callback). Each change emits `PointerVisibilityChanged { visible }`.

## System pointers

`engine.set_pointer_style(PointerStyle::System)` (or `ui.set_pointer_style(..)` at run time) shows the platform's closest cursor for each shape instead of Pushrod's artwork, for applications that prefer native pointers. SDL2 has twelve system cursors, so several shapes share one: `ColumnResize` shows the horizontal resize cursor, `Copy` and `Help` show the arrow. `PointerStyle::Pushrod` is the default. A change emits `PointerStyleChanged { style }`.

## Custom shapes

`PointerShape::Custom(image)` shows an image resource from the application's [resources](../forms/resources.md). Register its hotspot, the point of the image that is the pointer's position, and optionally an image drawn at twice the size:

```rust
engine.set_custom_pointer(PEN, CustomPointer::new(point(2, 21)).with_2x(PEN_2X));
widget.set_cursor(Some(PointerShape::Custom(PEN)));
```

At scale factors of 1.5 and above the 2x image is used; without one, the 1x image is scaled. A custom shape whose image is not in the resources shows the arrow.

## Engine events

| Event | When |
|---|---|
| `PointerShapeChanged { shape }` | The pointer's shape changed. |
| `PointerVisibilityChanged { visible }` | The pointer was hidden while typing, or shown again. |
| `PointerStyleChanged { style }` | The pointer style changed. |
| `BusyChanged { scope, busy }` | The window or a subtree became busy or idle. |

See [Engine events](./engine-events.md).

## Backends

The engine gives the backend what to show with `Backend::set_pointer(&PointerRequest)`: `Hidden`, `System(SystemPointer)`, `Bitmap(PointerBitmap)` (Pushrod's artwork), or `Image { data, hotspot, scale }` (a custom image). It asks only when the shape, visibility, style, or scale changed. `Backend::pointer_scale` says which scale the artwork is drawn at: the window's scale factor by default. SDL2 on macOS sizes color cursors in points, so `pushrod-sdl2` draws the artwork at 1x there. `HeadlessBackend` records the last request in `backend.pointer`.

## Try it

The Showcase's **Pointer Shapes** page (`cargo run -p pushrod-showcase`) shows the whole set: hover each shape, the split view's divider, and the search field's clear button, drag `a.prsc` over **Trash** and **Read-only**, and use the check boxes to switch to system pointers, turn hiding off, or make the window or the split view busy.

![The Showcase's Pointer Shapes page: the pointer set, a split view, and a search field holding Jane Doe](/img/screenshots/pointer-shapes-showcase.png)

Rustdoc: the `pushrod::pointer` module, `Widget::pointer_shape`, `Engine::set_pointer_style`, and `Ui::set_busy`.
