---
sidebar_position: 10
title: Glyph Button
description: A small button showing one character, such as an arrow, that can fire on press and repeat while held.
---

# Glyph Button

`GlyphButton` (module `pushrod_widgets::glyph_button`): a small button showing one character, used for scroll arrows, close boxes, and spin buttons. It fills its background, draws the glyph centered, and draws a one-pixel border; while pressed, its colors are inverted.

![A Glyph Button tile: four small buttons with left, right, up and down arrows, the last two marked as repeating](/img/screenshots/glyph-button.png)

## Creating it

```rust checked title="src/spinner.rs"
use pushrod_widgets::glyph_button::GlyphButton;

/// A fictional spin control: an up arrow and a down arrow that repeat while held.
pub fn spin_arrows() -> (GlyphButton, GlyphButton) {
    let up = GlyphButton::new('↑').at(20, 20).size(20, 20).activate_on_press();
    let down = GlyphButton::new('↓').at(20, 42).size(20, 20).activate_on_press();
    (up, down)
}
```

Register the click callback with `engine.on_click(id, ..)`, as for a `Button`.

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `GlyphButton::new(glyph)` | `char` | required | The character shown. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `24, 24` | Width and height in pixels. |
| `font(font)` | `Font` | default font | The glyph's font. |
| `font_color(color)` | `Color` | black | The glyph's color. |
| `activate_on_press()` | none | off | Fires on press and repeats while held (sets `Behavior::ACTIVATE_ON_PRESS`). |

## Methods

| Method | Does |
|---|---|
| `set_glyph(glyph)` | Sets the character and invalidates the widget (only when it changed). |
| `get_glyph()` | Returns the character. |
| `set_font(font)` / `get_font()` | The glyph font; invalidates the widget. [Arrow characters](#notes) are drawn as shapes, so the font changes only other glyphs. |
| `set_font_color(color)` / `get_font_color()` | The glyph color; invalidates the widget. |
| `is_selected()` | `true` while the button is drawn pressed. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Clicked { id, button, count }` | On release inside the button; with `activate_on_press`, on press and then on each repeat | `on_click(id, ..)` |

A focused button (one given `Behavior::FOCUSABLE`) is also pressed by **Space** or **Return**; see [Pressing the focused button](../guides/keyboard-and-focus.md#pressing-the-focused-button).

It also re-emits `PointerPressed`, `PointerReleased`, `PointerEntered` and `PointerExited`, so `on_press`, `on_release` and `on_hover` work as they do for a [Button](button.md). Like every widget it can still receive application-defined custom events in `handle_event`.

## How the repeat works

```mermaid
sequenceDiagram
    participant U as User
    participant G as GlyphButton
    participant A as Application
    U->>G: press
    G->>A: Clicked
    Note over G: held 400 ms
    G->>A: Clicked (first repeat)
    Note over G: every 100 ms
    G->>A: Clicked (repeat)
    U->>G: release
    Note over G: repeat stops, no extra Clicked
```

## Notes

- Pressing selects (inverts) the button. Dragging out of its bounds deselects it and **pauses** the repeat; dragging back in selects it and resumes it.
- The pressed look follows `VisualState::PRESSED`, which the mouse sets and clears; setting that flag yourself with `set_state` draws the button pressed too.
- The repeat is driven by the core's animation ticks (`Event::Tick`), so the application needs no timer. The delay and interval are the public constants `REPEAT_DELAY` (400 ms) and `REPEAT_INTERVAL` (100 ms).
- Without `activate_on_press` it behaves like a [Button](button.md): `Clicked` is emitted when the mouse button is released inside it.
- Arrow characters are drawn as flat filled triangles, so they look the same whatever font is loaded (the built-in font has no arrows). Any other character is drawn with the font. The arrow characters are:

  | Direction | Characters |
  |---|---|
  | Up | `↑` U+2191, `▲` U+25B2, `▴` U+25B4 |
  | Down | `↓` U+2193, `▼` U+25BC, `▾` U+25BE |
  | Left | `←` U+2190, `◀` U+25C0, `◂` U+25C2 |
  | Right | `→` U+2192, `▶` U+25B6, `▸` U+25B8 |
- The fill is white until set with `set_color`.

## Design credits

Inspired by: Character boxes in GEM; arrow buttons in Motif. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

Button behaviors shared with [Button](button.md) (default, cancel, toggle, dismiss dialog; see the [roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md)).
