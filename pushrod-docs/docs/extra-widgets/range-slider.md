---
sidebar_position: 4.8
title: Range slider
description: "A slider with two thumbs selecting a lower and an upper value."
---

# Range slider

Filters such as a price from and to, a span of years, or a trim range need two bounds on one scale, and two separate sliders don't show the span. `RangeSlider` (module `pushrod_extra_widgets::range_slider`, registered as `extra.range_slider`) has two thumbs on one track with the span between them filled. For a single value, use the [slider](../widgets/slider.md).

![Four steps: thumbs at 20 and 70; the upper thumb dragged to 55; the span dragged to 40 and 75; and two thumbs held apart at 50 and 55](/img/screenshots/range-slider.png)

```mermaid
flowchart LR
    Thumb["Drag a thumb"] --> Limit["Stops at the other<br/>thumb, less min_gap"]
    Span["Drag the span"] --> Both["Both move,<br/>same distance apart"]
    Keys["Tab to a thumb,<br/>arrow keys"] --> Limit
    Limit --> Event["RangeChanged"]
    Both --> Event
```

## Creating one

```rust checked title="src/price.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::range_slider::{RangeSlider, RangeSliderCallbacks};

/// Adds a price filter.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen range.
pub fn build(engine: &mut Engine<(f64, f64)>) {
    let price = engine.add_widget(
        RangeSlider::new(0.0, 100.0)
            .step(1.0)
            .values(20.0, 70.0)
            .show_value(true)
            .at(20, 20),
    );

    engine.on_range_change(price, |chosen, _ui, _id, low, high| *chosen = (low, high));
}
```

| Method | What it does |
|---|---|
| `RangeSlider::new(min, max)` | A slider with the thumbs at the two ends, 200 by 24 pixels. Reversed bounds are swapped. |
| `.values(low, high)`, `set_values(..)`, `get_values()` | The two values, limited to the range, snapped, and kept in order. Setting them emits no event. |
| `set_range(min, max)`, `range()` | The range. |
| `.step(n)`, `set_step(..)`, `get_step()` | Values are multiples of the step, counted from `min`. The maximum is always reachable. |
| `.min_gap(n)`, `set_min_gap(..)`, `get_min_gap()` | The least distance between the values. |
| `.ticks(n)` | A mark under the track every `n` units. Give the slider a height of 32. |
| `.show_value(true)` | Writes `20 to 70` beside the track. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

In a form file, `extra.range_slider` takes the common properties, `min` (default 0), `max` (default 100), `low` (default `min`), `high` (default `max`), `step` (default 0, no snapping), `min_gap`, `ticks`, and `show_value`. Setting the `low` or `high` property stops at the other value, as a dragged thumb does.

The thumbs never cross. Right to left, the minimum is at the right. Colors set with `set_style` change the track, span, and frames (`border_color`), the text (`foreground`), and the background for each visual state.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Drag a thumb | Moves it, up to the other one. |
| Drag the filled span | Moves both, keeping the distance between them. |
| Press the track outside the span | Moves the nearer thumb there, and drags it. |
| Tab / Shift+Tab | Goes from one thumb to the other, then on to the next control. |
| Right, Up / Left, Down | Steps the focused thumb (by a hundredth of the range without a step). |
| Page Up / Page Down | Ten steps. |
| Home / End | As far down or up as the focused thumb can go. |

A screen reader hears the slider's two values.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `RangeChanged { id, low, high }` (a custom event) | While dragging or stepping | `on_range_change(id, \|state, ui, id, low, high\| ..)`, from `RangeSliderCallbacks` |
| `EditingFinished { id }` | A drag is released | `on_editing_finished(id, \|state, ui\| ..)` |

In the outline drawing mode a drag posts `RangeChanged` once, on release.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Range Slider**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt Quick's RangeSlider, Flutter's RangeSlider, Material and Ant Design sliders in range mode. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
