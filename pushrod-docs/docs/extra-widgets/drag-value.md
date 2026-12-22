---
sidebar_position: 8
title: Drag value
description: "A numeric scrubber: a number in a flat box that changes as you drag it sideways (Shift for fine steps, Ctrl for coarse) and becomes a text field, with arithmetic, when you click it."
---

# Drag value

`DragValue` (module `pushrod_extra_widgets::drag_value`, registered as `extra.drag_value`) is a number you change by dragging it. Inspectors are full of numbers (X, Y, width, height, spacing); a spin box for each is wide and slow, so tool applications let you drag the number itself. A click without dragging turns it into a text field.

It is drawn flat: a white box with a one-pixel black border, an optional gray label at the left (the **prefix**: `X`, `Opacity`), and the value right-aligned, with an optional **suffix** (`50 %`, `90°`). It is inverted while dragged, and typing shows a second inset border, the bare number, and a caret. No bevels or shadows.

![Four steps: an X box showing 120 and a Y box showing 48; the X box inverted while dragged right to 137 with a horizontal-resize pointer (ValueChanged, continuous); the box released (EditingFinished); and the X box as a text field holding 200 (Return commits, Escape cancels). Below, an Opacity box showing 50 % and an Angle box showing 90°](/img/screenshots/drag-value.png)

| Input | What happens |
|---|---|
| Drag left or right | The value changes by `speed` per pixel. The pointer is a horizontal-resize cursor. **Shift** makes the steps fine (a tenth), **Ctrl** coarse (ten times). |
| Click without dragging | The box becomes a text field showing the bare number. A move of a few pixels still counts as a click. |
| Return (focused) | The same: starts typing. While typing, Return commits. |
| Escape (typing) | Restores the old value. |
| Left / Down, Right / Up | Steps the value by `speed` (Shift and Ctrl scale it the same way; never less than the last decimal place). |
| Leaving the box (typing) | Commits what was typed. |

While typing you can enter arithmetic: `12*4+2`, `(3+5)/2`, `-2*3`. It understands `+`, `-`, `*`, `/`, signs, and parentheses; `,` counts as a decimal point. Text that is not a number (or divides by zero) leaves the old value. A typed number is clamped to the range and rounded to the decimals.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pressed: press
    Pressed --> Dragging: pointer moves past a few pixels
    Dragging --> Dragging: pointer moves (ValueChanged)
    Dragging --> Idle: release (EditingFinished)
    Pressed --> Typing: release without dragging, or Return
    Typing --> Idle: Return or focus lost (ValueChanged if changed, EditingFinished)
    Typing --> Idle: Escape (old value restored)
    Idle --> Idle: arrow keys (ValueChanged)
```

In the **outline** [drawing mode](../concepts/drawing.md) the value still shows live while dragging, but `ValueChanged` is posted once, on release, so whatever depends on the number is not recomputed for every pixel.

## Creating it

```rust checked title="src/inspector.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::drag_value::DragValue;

/// A shape's position and opacity.
#[derive(Debug, Default)]
pub struct Shape {
    /// The horizontal position.
    pub x: f64,
    /// The opacity, from 0 to 100.
    pub opacity: f64,
}

/// Adds an X box and an opacity box, and keeps the shape in step with them.
///
/// # Arguments
///
/// * `engine` - The engine to add the boxes to.
///
/// # Returns
///
/// The X box's and the opacity box's IDs.
pub fn build(engine: &mut Engine<Shape>) -> (WidgetId, WidgetId) {
    let x = engine.add_widget(DragValue::new(120.0).prefix("X").at(10, 10));
    let opacity = engine.add_widget(
        DragValue::new(50.0)
            .range(0.0, 100.0)
            .prefix("Opacity")
            .suffix(" %")
            .size(116, 24)
            .at(110, 10),
    );

    engine.on_value_change(x, move |shape, ui| {
        if let Some(box_) = ui.get::<DragValue>(x) {
            shape.x = box_.get_value();
        }
    });
    engine.on_value_change(opacity, move |shape, ui| {
        if let Some(box_) = ui.get::<DragValue>(opacity) {
            shape.opacity = box_.get_value();
        }
    });

    (x, opacity)
}
```

| Builder | What it sets | Default |
|---|---|---|
| `DragValue::new(value)` | The starting value. | (required) |
| `.range(min, max)` | The lowest and highest value. | −1 000 000 000 to 1 000 000 000 |
| `.speed(s)` | The change per pixel dragged (and per arrow key). A speed that is not a positive number becomes 1. | 1 |
| `.decimals(n)` | The decimal places the value is rounded to and shown with (0 to 10). | 0 |
| `.prefix(text)` | The gray label at the left. | none |
| `.suffix(text)` | The text after the number. | none |
| `.at(x, y)` / `.size(w, h)` | Where it is, and how big. | 0, 0 and 90 × 24 |

In a form file, `extra.drag_value` takes the common properties and `value`, `min`, `max`, `speed`, `decimals`, `prefix`, and `suffix`.

## Methods

| Method | What it does |
|---|---|
| `get_value()` / `set_value(v)` | Reads the value, or sets it (clamped and rounded; no event; cancels typing). |
| `get_range()` / `set_range(min, max)` | Reads or sets the range; the value stays inside it. |
| `get_speed()` / `set_speed(s)`, `get_decimals()` / `set_decimals(n)` | Reads or sets the speed and the decimals. |
| `get_prefix()` / `set_prefix(text)`, `get_suffix()` / `set_suffix(text)` | Reads or sets the label and the suffix. |
| `text()` | The text shown, such as `"50 %"`. |
| `is_dragging()`, `is_typing()`, `typed_text()` | What the box is doing now. |

The module also offers `evaluate(text)` (the arithmetic), `format_value(value, decimals)`, and `round_to(value, decimals)`. Every [common widget method](../widgets) works too. A screen reader hears a slider named by the prefix, with the shown text as its value.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | While dragging, stepping, or on commit (once, on release, in outline mode) | `on_value_change(id, \|state, ui\| ..)` |
| `EditingFinished { id }` | A drag is released, or typing is committed | `on_editing_finished(id, \|state, ui\| ..)` |

Both are the core's own events, so the callbacks are the engine's: read the new number with `get_value()` on the widget. Cancelling with Escape emits nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and every internal action emits an engine event.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Drag Value**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: egui's DragValue, Dear ImGui's drag fields, numeric fields in Blender, Figma, Unity, and Godot inspectors. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
- Chassis's typed property editors use it for numbers: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
