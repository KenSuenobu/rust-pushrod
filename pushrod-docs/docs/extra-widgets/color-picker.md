---
sidebar_position: 4.97
title: Color well and color picker
description: "A swatch button that opens a color picker with swatches, sliders, and a hex field."
---

# Color well and color picker

Drawing programs, themes, and property editors need a way to choose a color. `ColorWell` (module `pushrod_extra_widgets::color_picker`, registered as `extra.color_well`) is a button filled with its color that opens a picker in a [popover](popover.md). `ColorPicker` (`extra.color_picker`) is that picker: standard and recent swatches, three [sliders](../widgets/slider.md) with number fields, a hex field, and the color before and after. It can also be placed in a window directly.

![A color well, black around its green color, and below it a popover with twelve color swatches, blue framed, two recent colors, sliders for red at 50, green at 80, and blue at 160, a hex field with #3250A0, and a preview of green before and blue after](/img/screenshots/color-picker.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Closed: color dropped (ColorChanged)
    Closed --> Open: click, Space, or Return (PopoverOpened)
    Open --> Open: choose or edit a color (ColorChanged)
    Open --> Closed: click, Escape, or outside press (PopoverClosed)
```

## Creating one

```rust checked title="src/fill.rs"
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod_extra_widgets::color_picker::{ColorPickerCallbacks, ColorWell};

/// Adds a well for a shape's fill color.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen color.
pub fn build(engine: &mut Engine<Color>) {
    let fill = engine.add_widget(ColorWell::new(Color::RGB(70, 120, 70)).at(54, 12));

    engine.on_color_change(fill, |chosen, _ui, _id, color| *chosen = color);
}
```

For a picker that is always visible, add a `ColorPicker` instead; the callback is the same.

| `ColorWell` method | What it does |
|---|---|
| `ColorWell::new(color)` | A well of 46 by 28 pixels. |
| `set_value(color)`, `get_value()` | The color. |
| `.model(ColorModel::Hsv)`, `set_model(..)`, `get_model()` | What the picker's sliders set. |
| `picker()` | The ID of the `ColorPicker` in the popover, to read or set its recent colors. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

| `ColorPicker` method | What it does |
|---|---|
| `ColorPicker::new(color)` | A picker of 294 by 226 pixels with no recent colors. Its background is transparent until `set_color`. |
| `set_value(color)`, `get_value()` | The color. A color set from code is also the new "before". |
| `.model(ColorModel::Hsv)`, `set_model(..)`, `get_model()` | What the sliders set: `ColorModel::Rgb`, the default, is red, green, and blue from 0 to 255; `ColorModel::Hsv` is hue from 0 to 359 degrees, then saturation and value from 0 to 100 percent. |
| `.recent(colors)`, `set_recent(..)`, `get_recent()` | The colors used recently, oldest first, so an application can save them. The last eight are kept, each once. |
| `.at(x, y)` | Position. |

Colors are opaque: an alpha is dropped. Changing a color from code emits no event.

The parts are ordinary widgets; find them with `part(..)`. A well has `"button"` and `"popover"`. A picker has `"swatches"` and `"recent"`, which are [tool palettes](tool-palette.md), `"slider:0"` to `"slider:2"`, `"field:0"` to `"field:2"`, and `"hex"`.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a well, or press Space or Return on it | Opens its picker, or closes it. While it is open, the well shows the color from before. |
| Escape, or a press outside | Closes the picker and keeps the color. |
| Drag from a well onto another | Gives the other well the color. |
| Click a swatch, or press Space or Return on it | Chooses its color. |
| Drag a slider, or use the arrow, page, Home, and End keys on it | Changes one channel, live. |
| Type in a number field or the hex field | Changes the color as soon as the text is complete. The hex field takes six digits, with or without `#`. |
| Return, or leave a field | Puts the color's own text back if the typed one was unfinished. |

A color joins the recent ones once the user is done with it: a swatch is clicked, a slider is released, Return is pressed, or the focus leaves.

## Dragging colors

A well uses [drag and drop](../events/drag-and-drop-within-the-application.md) with a `Color` as the payload. So a well takes a `Color` dragged from any widget, and any drop target that accepts a `Color` can take one from a well. A disabled well does neither.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ColorChanged { id, color }` (a custom event) | The user chooses, edits, or drops a color, live while a slider moves | `on_color_change(id, \|state, ui, id, color\| ..)`, from `ColorPickerCallbacks` |
| `ValueChanged { id }` | With each `ColorChanged` | `on_value_change(id, \|state, ui\| ..)` |

The picker inside a well emits neither: the well does. The popover also posts `PopoverOpened` and `PopoverClosed` under its own ID.

## In a form file

Both take the common properties and these.

| Property | What it holds | Default |
|---|---|---|
| `model` | Text: `rgb` or `hsv` | `rgb` |
| `value` | The color chosen (`color` is the background) | black |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Color Picker**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSColorWell and the color panel, GTK GtkColorButton and GtkColorChooser, Qt QColorDialog, KDE KColorButton, AmigaOS colorwheel.gadget and getcolor.gadget, Motif XmColorSelector. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
