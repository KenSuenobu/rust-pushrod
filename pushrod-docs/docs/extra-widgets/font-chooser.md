---
sidebar_position: 4.98
title: Font chooser
description: "A font button that opens a chooser with family, style, size, and a preview."
---

# Font chooser

Editors and settings screens let users pick a font. `FontButton` (module `pushrod_extra_widgets::font_chooser`, registered as `extra.font_button`) shows a font's name in that font, and opens a chooser in a [popover](popover.md). `FontChooser` (`extra.font_chooser`) is that chooser: a field that filters the families, [lists](../widgets/list-view.md) of families, styles, and common sizes, a field for any other size, and a line of sample text to edit. It can also be placed in a window or a [modal dialog](../forms/modal-dialogs.md) directly.

![A font button, black with Sans 11 on it, and below it a popover with a filter field, a list of families each in its own face with Serif selected, the styles Regular, Italic, and Bold, a size field with 14 and the sizes 10, 11, 12, and 14, and The quick brown fox in the chosen font](/img/screenshots/font-chooser.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: click, Space, or Return (PopoverOpened)
    Open --> Open: choose a family, style, or size (FontChanged)
    Open --> Closed: click, Escape, or outside press (PopoverClosed)
```

## Creating one

```rust checked title="src/body_font.rs"
use pushrod::color::FontStyle;
use pushrod::engine::Engine;
use pushrod::font::Font;
use pushrod_extra_widgets::font_chooser::{FontButton, FontChooserCallbacks};

/// Adds a button for the font of an editor's text.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen font.
pub fn build(engine: &mut Engine<Font>) {
    let button = FontButton::new(Font::new("Open Sans", 11, FontStyle::NORMAL))
        .fonts(engine.fonts())
        .at(56, 12);
    let body = engine.add_widget(button);

    engine.on_font_change(body, |chosen, _ui, _id, font| *chosen = font);
}
```

For a chooser that is always visible, or one in a dialog, add a `FontChooser` instead; the methods and the callback are the same.

## The families listed

The families are those registered with the engine: see [Text and fonts](../concepts/text-and-fonts.md#using-your-own-font). A widget can't reach the engine, so give it the engine's fonts with `.fonts(engine.fonts())`. Without them it lists only the built-in Open Sans.

A family registered later is listed the next time a font button is opened. For a `FontChooser` on its own, call `set_fonts` again.

| `FontButton` method | What it does |
|---|---|
| `FontButton::new(font)` | A font button of 150 by 28 pixels. |
| `.fonts(engine.fonts())`, `set_fonts(..)` | The fonts to choose from. |
| `set_value(font)`, `get_value()` | The font. |
| `chooser()` | The ID of the `FontChooser` in the popover, to reach its parts. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

| `FontChooser` method | What it does |
|---|---|
| `FontChooser::new(font)` | A chooser of 434 by 226 pixels. Its background is transparent until `set_color`. |
| `.fonts(engine.fonts())`, `set_fonts(..)` | The fonts to choose from. |
| `set_value(font)`, `get_value()` | The font. |
| `.at(x, y)` | Position. |

Changing a font from code emits no event. A font set from code is kept as it is, even when the lists don't have it: a family that isn't registered (its name is then drawn in the default family), a size of 13, or bold and italic together. An underline or a strikethrough is kept when the user chooses another family, style, or size.

The parts are ordinary widgets; find them with `part(..)`. A font button has `"button"` and `"popover"`. A chooser has `"filter"`, `"families"`, `"styles"`, `"size"`, `"sizes"`, and `"preview"`; use `set_text` on the `"preview"` field for another sample text.

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a font button, or press Space or Return on it | Opens its chooser, with every family listed, or closes it. While it is open, the button shows the font from before. |
| Escape, or a press outside | Closes the chooser and keeps the font. |
| Type in the filter | Lists only the families with that text in their name, in any case. The font stays the same. |
| Click a row, or use the arrow, page, Home, and End keys or type a name in a list | Chooses a family, a style, or a size. |
| Type in the size field | Changes the size, from 1 to 288 points, as the number is typed. |
| Return, or leave the size field | Puts the size back if the field was left empty. |
| Type in the preview | Changes the sample text only. |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `FontChanged { id, font }` (a custom event) | The user chooses a family, a style, or a size | `on_font_change(id, \|state, ui, id, font\| ..)`, from `FontChooserCallbacks` |
| `ValueChanged { id }` | With each `FontChanged` | `on_value_change(id, \|state, ui\| ..)` |

The chooser inside a font button emits neither: the button does. The popover also posts `PopoverOpened` and `PopoverClosed` under its own ID.

## In a form file

Both take the common properties and these. Call `set_fonts` once the form is loaded.

| Property | What it holds | Default |
|---|---|---|
| `font_family` | Text: a registered family, or empty for the default one | empty |
| `font_size` | Whole number: 1 to 288 points | 14 |
| `font_style` | Text: `regular`, `italic`, `bold`, or `bold italic` | `regular` |

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Font Chooser**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: GTK GtkFontButton and GtkFontChooser, Qt QFontDialog and QFontComboBox, KDE KFontRequester and KFontChooser, AmigaOS getfont.gadget, GEM's font selector (fnts), Motif XmFontSelector. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
