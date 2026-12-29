---
sidebar_position: 14.5
title: Spin Box
description: A numeric field with up and down arrows, a range, and a step, adjusted by arrows, keys, or the wheel, with typed values clamped.
---

# Spin Box

`SpinBox` (module `pushrod_widgets::spin_box`): a number within a range, adjusted with two small arrows or typed into a field. It is a [composite](../guides/composite-widgets.md) of a [Text Field](text-field.md) and two [Glyph Buttons](glyph-button.md) that repeat while held.

![A Spin Box shown idle at 3, with the up arrow held at 7, after typing 99 (maximum 50), clamped to 50 after Return, and disabled](/img/screenshots/spin-box.png)

## Creating it

```rust checked title="src/copies.rs"
use pushrod_widgets::spin_box::SpinBox;

/// A fictional "Copies" box (1 to 50) and a price box with two decimals.
pub fn boxes() -> (SpinBox, SpinBox) {
    let copies = SpinBox::new(1.0, 50.0).at(80, 20).size(80, 24).value(3.0);
    let price = SpinBox::new(0.0, 9.99).step(0.25).decimals(2).at(80, 60).size(90, 24).value(1.5);
    (copies, price)
}
```

Listen for changes with the engine, and read the value from the spin box:

```rust checked title="src/listen_spin.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::spin_box::SpinBox;

/// The application state: how many times the value changed.
#[derive(Default)]
pub struct Settings {
    pub changes: u32,
    pub copies: f64,
}

/// Counts the changes and remembers the latest value.
pub fn listen() -> Engine<Settings> {
    let mut engine: Engine<Settings> = Engine::new(size(300, 100), 30);
    let id = engine.add_widget(SpinBox::new(1.0, 50.0).at(20, 20));

    engine.on_value_change(id, move |settings, ui| {
        settings.changes += 1;
        if let Some(spin) = ui.get::<SpinBox>(id) {
            settings.copies = spin.get_value();
        }
    });
    engine
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `SpinBox::new(min, max)` | `f64`, `f64` | required | The range. Reversed bounds are swapped; a bound that is not a finite number becomes `0` (min) or `100` (max). It starts at `min`. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `80, 24` | Width and height in pixels; the arrows take the right-hand 16 pixels. |
| `value(n)` | `f64` | `min` | Starting value, clamped. |
| `step(n)` | `f64` | `1` | How far one arrow press, key press, or wheel step moves the value. A value that is not positive and finite becomes `1`. |
| `decimals(n)` | `usize` | `0` | Digits shown after the decimal point, at most 9. |
| `accepts_expressions(on)` | `bool` | `false` | Work out a typed calculation when editing finishes. See [Calculations](#calculations). |

## Methods

| Method | Does |
|---|---|
| `get_value()` / `set_value(f64)` | The value. `set_value` clamps it, updates the field, and emits no event. |
| `range()` / `set_range(min, max)` | The range; the value is kept inside it. |
| `get_step()` / `set_step(f64)` | The step. |
| `get_decimals()` / `set_decimals(usize)` | The digits shown after the decimal point. |
| `value_text()` | The value as the field shows it. |
| `clamp(f64)` | The value a given number would become: clamped to the range. |
| `typed_parts()` | The parts as a `SpinBoxParts { field, up, down }` (needs `pushrod::composite::TypedParts`). |

## Parts

Each part is an ordinary widget with its own ID, so it can be retrieved and restyled with the normal API:

| Part name | Type | Role |
|---|---|---|
| `field` | `TextField` | Shows and takes the number. |
| `up` | `GlyphButton` | Raises the value; repeats while held. |
| `down` | `GlyphButton` | Lowers the value; repeats while held. |

```rust checked title="src/restyle_spin.rs"
use pushrod::composite::TypedParts;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::widget::Widget;
use pushrod_widgets::glyph_button::GlyphButton;
use pushrod_widgets::spin_box::SpinBox;

/// Makes the up arrow a plus sign.
pub fn plus_sign() -> Engine<()> {
    let mut engine: Engine<()> = Engine::new(size(300, 100), 30);
    let id = engine.add_widget(SpinBox::new(0.0, 10.0).at(20, 20));
    let parts = engine.widgets().get_as::<SpinBox>(id).map(|spin| spin.typed_parts());

    if let Some(parts) = parts
        && let Some(up) = engine.widgets().get_as_mut::<GlyphButton>(parts.up)
    {
        up.set_glyph('+');
    }
    engine
}
```

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::ValueChanged { id }` | The value actually changes: on each arrow press and repeat, key press, wheel step, and when a typed value is accepted. Read it with `ui.get::<SpinBox>(id)`. | `engine.on_value_change(id, ..)` |

The parts emit their own events too (`TextChanged` and `EditingFinished` from the field, `Clicked` from the arrows), so callbacks can also be registered on a part's ID.

## Keys, wheel, and typing

| Input | Does |
|---|---|
| Up, Down (the field has the focus) | Up or down by one step. |
| Page Up, Page Down | Up or down by ten steps. |
| Wheel over the spin box | One step per wheel step. |
| Typing, then Return or leaving the field | The text is read as a number and **clamped** to the range. Text that is not a number is replaced by the current value. |

## Calculations

With `accepts_expressions(true)`, the field takes a calculation. On Return or when the field loses the focus, text such as `730/2`, `48+12`, or `(16+4)*3` is worked out (`+`, `-`, `*`, `/`, parentheses, and decimals, with the usual precedence) and replaced by the result, which is then rounded to the decimals and clamped to the range like any typed number. `ValueChanged` is sent if the value changed.

```rust checked title="src/width_box.rs"
use pushrod_widgets::spin_box::SpinBox;

/// A fictional "Width" box where `730/2` becomes `365`.
pub fn width() -> SpinBox {
    SpinBox::new(0.0, 2000.0).accepts_expressions(true).at(80, 20).size(90, 24).value(48.0)
}
```

Text that is not a calculation (`3*`, `5/0`, `abc`) is not put back: the field is marked with an error outline and the message *Not a valid calculation*, and the value stays as it was. The mark goes away with the next edit. The option is off by default, and then text that is not a number is replaced by the current value as before.

The same option is on [Text Field](text-field.md) numeric fields (`IntegerField`, `NumberField`), where a result that is out of range is marked rather than clamped. The evaluator behind both is `pushrod::expr::evaluate`.

## Notes

- Values never leave the range: arrows stop at the ends without an event, and typing `99` into a `1` to `50` spin box shows `50` after Return.
- Typed text is not checked while it is edited, so `99` can be typed and then clamped, as in the picture.
- `ValueChanged` is sent only when the value is different from before.
- A disabled spin box ignores input and disables all three parts.
- In a right-to-left layout the arrows move to the left edge.
- The change is made, and `ValueChanged` sent, just before the next frame is drawn.

## Design credits

Inspired by: Spin buttons in Motif, Windows, Qt, and GTK; little arrows on the Mac; numeric fields on AmigaOS; inline calculations in WinUI's number box and in design and 3D tools' numeric fields. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
