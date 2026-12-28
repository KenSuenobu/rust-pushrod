---
sidebar_position: 4.6
title: Dial
description: "A rotary knob turned by dragging, the wheel, or the keyboard, for values like volume, pan, or angle."
---

# Dial

Some values are naturally turned: volume, pan, gain, an angle. A dial takes less room than a slider. `Dial` (module `pushrod_extra_widgets::dial`, registered as `extra.dial`) is a circle with an indicator line, notch marks around the rim, and the value below if you want it.

![Five steps: a volume dial at 30; dragged up to 65; released; focused, with a dotted square around the dial; and disabled, dithered](/img/screenshots/dial.png)

```mermaid
flowchart LR
    Turn["Drag, turn the wheel,<br/>or press a key"] --> Value["The value changes<br/>(ValueChanged)"]
    Release["Release a drag<br/>that turned it"] --> Done["EditingFinished"]
    Value --> Release
```

## Creating one

```rust checked title="src/volume.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::dial::Dial;

/// Adds a volume dial.
///
/// # Arguments
///
/// * `engine` - The engine to add it to; its state is the volume.
pub fn build(engine: &mut Engine<f64>) {
    let volume = engine.add_widget(
        Dial::new(0.0, 100.0)
            .value(30.0)
            .show_value(true)
            .prefix("Volume")
            .at(20, 20),
    );

    engine.on_value_change(volume, move |level, ui| {
        if let Some(dial) = ui.get::<Dial>(volume) {
            *level = dial.get_value();
        }
    });
}
```

| Method | What it does |
|---|---|
| `Dial::new(min, max)` | A dial at `min`, 89 by 106 pixels, with a step of 1 and 11 notches. Reversed bounds are swapped. |
| `.value(n)`, `set_value(n)`, `get_value()` | The value, on the step and within the range. Setting it emits no event. |
| `set_range(min, max)`, `range()` | The range. |
| `.step(n)`, `set_step(n)`, `get_step()` | What values are multiples of, counted from `min`; `max` can always be reached. 0 turns snapping off. |
| `.wrapping(true)`, `set_wrapping(..)`, `is_wrapping()` | Whether the value rolls over. |
| `.notches(n)`, `set_notches(n)`, `get_notches()` | The marks around the rim, at most 360; 0 draws none. They don't change the step. |
| `.show_value(true)`, `set_show_value(..)`, `shows_value()` | Whether the value is written below. |
| `.prefix("Volume")`, `set_prefix(..)`, `get_prefix()` | The label before the value, which also names the dial to a screen reader. |
| `.at(x, y)`, `.size(w, h)` | Position and size. The circle grows or shrinks to fit. |

In a form file, `extra.dial` takes the common properties, `min` (default 0), `max` (default 100), `step` (default 1), `value` (default `min`), `wrapping`, `notches` (default 11), `show_value`, and `prefix`.

## Wrapping

A dial that doesn't wrap turns three quarters of a circle, from the lower left to the lower right. A wrapping dial turns all the way round, starting at the top, and rolls over: its largest value is the same place as its smallest, and it reports the smallest. From 0 to 360, 360 reads as 0, and stepping down from 0 by 15 gives 345.

```rust checked
use pushrod_extra_widgets::dial::Dial;

/// Returns a compass heading that steps by 15 degrees.
pub fn heading() -> Dial {
    // 375 degrees is 15 degrees past a full turn.
    Dial::new(0.0, 360.0).wrapping(true).step(15.0).value(375.0)
}
```

## Mouse and keyboard

| Input | What it does |
|---|---|
| Drag from inside the circle | Up raises the value, down lowers it. 200 pixels is the whole range. |
| Drag from around the rim | Turns the dial as the pointer goes round its center. |
| Mouse wheel | Steps up or down. |
| Up, Right / Down, Left | Steps up or down, when the dial has focus. |
| Page Up / Page Down | Steps ten times. |
| Home / End | The smallest or largest value. A wrapping dial's End stops one step short of the largest. |

With no step, the wheel and keys move a hundredth of the range. The dial takes keyboard focus, and a screen reader hears its value and range.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | Each change the user makes, continuously while dragging | `on_value_change(id, \|state, ui\| ..)`; read the value with `ui.get::<Dial>(id)` |
| `EditingFinished { id }` | A drag that turned the dial is released | `on_editing_finished(id, \|state, ui\| ..)` |

In the outline [drawing mode](../platforms/drawing-modes.md) the indicator still follows the pointer, but `ValueChanged` is emitted once, on release.

## Showing a value

To show a measurement the user can't change, use the dial's read-only style, the [Gauge](gauge.md).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Dial**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QDial, MUI Knob, macOS circular NSSlider, and audio software. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
