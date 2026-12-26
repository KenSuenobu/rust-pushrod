---
sidebar_position: 4.55
title: Stepper
description: "A pair of small up and down arrows that step a value, attachable to any field."
---

# Stepper

The spin box joins a number field and its arrows. Sometimes the arrows belong next to something else: the hours of a time, a page number, or a display of your own. `Stepper` (module `pushrod_extra_widgets::stepper`, registered as `extra.stepper`) is just the arrows: two stacked [glyph buttons](../widgets/glyph-button.md).

![Four steps: a level field showing 4 with up and down arrows; the up arrow held and inverted at 7; the up arrow dithered out at the maximum of 10; and a page number field followed by "of 12" and the arrows](/img/screenshots/stepper.png)

```mermaid
flowchart LR
    Step["Click or hold an arrow,<br/>press Up or Down,<br/>or turn the wheel"] --> Value["The value changes<br/>(ValueChanged)"]
    Value --> Buddy["The buddy shows it"]
    Typed["The user edits<br/>the buddy"] --> Follows["The stepper follows<br/>(no event)"]
```

## Creating one

```rust checked title="src/level.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::stepper::{Stepper, StepperBuddies};
use pushrod_widgets::text_field::TextField;

/// Adds a level field with its arrows.
///
/// # Arguments
///
/// * `engine` - The engine to add them to; its state is the level.
pub fn build(engine: &mut Engine<f64>) {
    let field = engine.add_widget(TextField::new().at(64, 13).size(40, 26));
    let level = engine.add_widget(Stepper::new(0.0, 10.0).value(4.0).at(108, 13));

    engine.buddy(level, field);
    engine.on_value_change(level, move |shown, ui| {
        if let Some(stepper) = ui.get::<Stepper>(level) {
            *shown = stepper.get_value();
        }
    });
}
```

| Method | What it does |
|---|---|
| `Stepper::new(min, max)` | A stepper at `min`, 14 by 27 pixels, with a step of 1. Reversed bounds are swapped. |
| `.step(n)`, `set_step(n)`, `get_step()` | How far one step goes. The sign is dropped; zero is ignored. |
| `.value(n)`, `set_value(n)`, `get_value()` | The value, kept within the range. Setting it emits no event. |
| `set_range(min, max)`, `range()` | The range. |
| `.wraps(true)`, `set_wraps(..)`, `get_wraps()` | Whether stepping past one end goes to the other. A step that would pass an end stops at it first. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

In a form file, `extra.stepper` takes the common properties, `min` (default 0), `max` (default 100), `step` (default 1), `value` (default `min`), and `wraps`. The arrows are the parts `up` and `down`.

## Buddies

`buddy(stepper, widget)`, from the `StepperBuddies` trait on `Engine` and on the `Ui` handle in callbacks, keeps another widget in step through a two-way [property binding](../events/property-bindings.md). It returns the binding's ID, for `unbind`.

| The buddy | What is shared |
|---|---|
| Has a numeric `value`, such as a slider or spin box | That value. A whole-number `value` gets the nearest whole number. |
| Has only `text`, such as a text field or a label | The number as text. Text that is not a number leaves the stepper as it is. |

The stepper limits what the buddy gives it to its own range, and leaves the buddy's text as typed until the next step. As with any binding, a value set by calling a setter from code is not seen: use `set_widget_property`.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click an arrow | Steps once. |
| Hold an arrow | Steps, then repeats after 400 ms and every 100 ms while the pointer stays over it. |
| Up / Down | Steps up or down, when the stepper has focus. |
| Page Up / Page Down | Steps ten times. |
| Mouse wheel | Steps up or down. |

An arrow is disabled while the value is at its limit, unless the stepper wraps. Disabling the stepper disables both arrows. The stepper takes keyboard focus, and a screen reader hears its value and range.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ValueChanged { id }` | Each step the user makes, repeats included | `on_value_change(id, \|state, ui\| ..)`; read the value with `ui.get::<Stepper>(id)` |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Stepper**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSStepper, the Mac OS 8 little arrows control, Win32 up-down control, Delphi TUpDown. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
