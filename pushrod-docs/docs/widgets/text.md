---
sidebar_position: 3
title: Text
description: A single string of text on a filled background.
---

# Text

`Text` (module `pushrod_widgets::text`): a single string of text on a filled background.

![A Text widget showing Hello, Pushrod](/img/screenshots/text.png)

## Creating it

```rust
use pushrod::prelude::*;
use pushrod_widgets::prelude::*;

let label = engine.add_widget(
    Text::new("Hello, Pushrod")
        .at(20, 20)
        .size(140, 24)
        .font(Font::default().with_size(16))
        .justify(TextJustify::Center),
);
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Text::new(text)` | `impl Into<String>` | required | The text to show. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper-left corner, relative to the parent. |
| `size(width, height)` | `u32`, `u32` | `200, 20` | Width and height in pixels. |
| `font(font)` | `Font` | `Font::default()` | A [font handle](../concepts/text-and-fonts.md): family, size, and style. |
| `font_color(color)` | `Color` | black | Text color. |
| `justify(justification)` | `TextJustify` | `Left` | `Left`, `Center`, or `Right`. |
| `with_mnemonic()` | none | off | Read a `_` as a [mnemonic](#mnemonic) marker instead of drawing it. |
| `selectable(on)` | `bool` | off | Let the user [select and copy](#selectable-text) the text. |
| `focusable(on)` | `bool` | off | Make the label a Tab stop (see [selectable text](#selectable-text)). |

## Methods

| Method | Does |
|---|---|
| `set_text(text)` / `get_text()` | The text shown. |
| `set_font(font)` / `get_font()` | The font; changing it repaints the text. |
| `set_font_color(color)` / `get_font_color()` | Text color. |
| `set_color(color)` | Background color. The default is transparent, so the parent's background shows behind the text. |
| `set_selectable(on)` / `is_selectable()` | Whether the user can select the text; turning it off clears the selection. |
| `selected_text()` | The selected text, or an empty string. |
| `select_all()` | Selects all the text drawn (after the first paint). |
| `set_mnemonic(on)` / `has_mnemonic()` | Whether a `_` marks a [mnemonic](#mnemonic); off by default, so every character is drawn as itself. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `SelectionChanged { id }` | The selected text of a [selectable](#selectable-text) label changes. | `Engine::on_selection_change` |

## Notes

Text wraps at the widget's width and is centered vertically when it fits. Set the background color to match the parent when the label sits on a colored panel.

## Mnemonic

A `Text` draws every character as itself: `Text::new("SAVE_FAILED")` shows `SAVE_FAILED`. A label that names the field beside it can opt in to a mnemonic with `with_mnemonic()` (or `set_mnemonic(true)`, or the `mnemonic` property). Then a `_` before a character (`Text::new("_Name").with_mnemonic()`) underlines it, and Alt plus that letter moves focus to the next focusable widget, which makes the label a shortcut to its field. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md).

## Selectable text

Text you can read but not copy forces retyping an error message, a version, or a path. `Text::new("Error SAVE_FAILED: disk full").selectable(true)` lets the user copy it:

- **Drag** selects; **double-click** selects a word, **triple-click** a line, and **Ctrl+A** (**Cmd+A**) all of it. Shift-click extends the selection.
- **Ctrl+C** (**Cmd+C**) copies the selection through the clipboard, using the application's key bindings (see the [Text Area](./text-area.md) page).
- The selection is drawn inverted, as in a text field, and the pointer is an I-beam over the text.
- There is no caret and no editing. Clicking the label gives it the keyboard focus, so Ctrl+A and Ctrl+C reach it, but Tab skips it unless you add `focusable(true)`. Losing the focus clears the selection.
- It works with wrapped text. Copying gives the text as written: a line that wrapping broke is not copied with a line break.
- A label with a [mnemonic](#mnemonic) is not selectable.

```rust
use pushrod_widgets::text::Text;

let error = Text::new("Error SAVE_FAILED: disk full").at(20, 20).selectable(true);
```

The showcase's **Text** page has a selectable error message.

## Design credits

Inspired by: String and text objects in GEM; labels in every toolkit; selectable labels in GTK, text interaction flags in Qt, selectable text in AppKit, SwiftUI, and egui. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

Text layout with full international support and a boxed-label variant are planned; see the [roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md).
