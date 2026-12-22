---
sidebar_position: 4
title: Button
description: A push button with a text label that emits `Clicked`, and can be a default, cancel, toggle, press-activated, or dialog-dismissing button.
---

# Button

`Button` (module `pushrod_widgets::button`): a push button with a text label that emits `Clicked`.

![A Button, normal and pressed](/img/screenshots/button-states.png)

## Creating it

```rust
use pushrod::prelude::*;
use pushrod_widgets::prelude::*;

let button = engine.add_widget(
    Button::new("Click me")
        .at(20, 70)
        .size(120, 30)
        .font(Font::default().with_size(16)),
);

engine.on_click(button, |state, ui| {
    // runs on every click
});
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Button::new(label)` | `impl Into<String>` | required | The label. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper-left corner, relative to the parent. |
| `size(width, height)` | `u32`, `u32` | `100, 24` | Width and height in pixels. |
| `font(font)` | `Font` | `Font::default()` | A [font handle](../concepts/text-and-fonts.md): family, size, and style. |
| `font_color(color)` | `Color` | black | Label color. |
| `set_color(color)` | `Color` | white | The face color (from `Widget`). |
| `justify(justification)` | `TextJustify` | `Center` | `Left`, `Center`, or `Right`. |
| `border_width(width)` | `u8` | `2` | Inset of the label from the edges, in pixels. |

## Behaviors

A button gets its other behaviors from the core's `Behavior` flags. Set them with these builders (or `Widget::set_behavior`); they combine.

![A Button tile: Normal and Disabled, then a default OK inside its 2 px ring, a Cancel, and a checked Bold toggle drawn inverted](/img/screenshots/button-behaviors.png)

| Builder | Flag | Look | Activated by | Emits |
|---|---|---|---|---|
| (none) | none | normal | release inside the button; **Space** or **Return** while focused | `Clicked` |
| `default_action()` | `DEFAULT_ACTION` | [2 px ring around the face](#the-default-button) | also **Return** | `Clicked` |
| `cancel_action()` | `CANCEL_ACTION` | normal | also **Escape** (Cmd-. on macOS) | `Clicked` |
| `toggle()` | `TOGGLE` | inverted while checked | each activation flips it | `Toggled { id, checked }`, not `Clicked` |
| `activate_on_press()` | `ACTIVATE_ON_PRESS` | normal | the press, not the release | as above |
| `dismisses_dialog()` | `DISMISSES_DIALOG` | normal | as above | also `EngineEvent::DialogDismissRequested { id }` |

```rust checked title="src/dialog.rs"
use pushrod_widgets::button::Button;

/// A fictional dialog's buttons: OK is the default and closes the dialog, Cancel answers
/// Escape and closes it, and Bold is a toggle.
pub fn dialog_buttons() -> (Button, Button, Button) {
    let ok = Button::new("OK").at(20, 60).size(80, 24).default_action().dismisses_dialog();
    let cancel = Button::new("Cancel").at(110, 60).size(80, 24).cancel_action().dismisses_dialog();
    let bold = Button::new("Bold").at(200, 60).size(80, 24).toggle();
    (ok, cancel, bold)
}
```

A focusable button is also pressed by **Space** or **Return** while it has focus; see [Pressing the focused button](../guides/keyboard-and-focus.md#pressing-the-focused-button). Otherwise, Return and Escape act on the form that holds the focus: the nearest enclosing widget that contains an enabled, visible default (or cancel) button. A disabled or hidden button is never activated by a key.

```mermaid
flowchart LR
    key[Return or Escape] --> core[Core finds the default or cancel button]
    core --> act[Activated event]
    act --> btn[Button activates itself]
    btn --> toggle{Toggle?}
    toggle -- yes --> t[Toggled]
    toggle -- no --> c[Clicked]
    btn --> d{Dismisses dialog?}
    d -- yes --> dd[DialogDismissRequested]
```

## The default button

A default button keeps the normal one-pixel border and adds a separate 2 px ring around it, with a 1 px gap that shows whatever is behind the button. Pressing or checking it inverts the face only. The focus outline goes inside the face.

| Pixels from the edge | What |
|---|---|
| 0 to 1 | The ring, black or the style's `border_color`. |
| 2 | The gap, transparent. |
| 3 | The face's one-pixel border (a style's `border_width` applies here). |
| 4 and in | The face and the label. |

The ring and gap are inside the button's bounds, so they take `DEFAULT_RING_OUTSET` (3 px) on every side:

- **In a layout**, there is nothing to do: the button's size hint adds 6 px to the width and height you ask for, so the face keeps that size. Align a row of buttons with `Row::new().align(Align::Center)` to line the faces up.
- **Placed by hand**, make the default button 6 px wider and taller than its neighbors and put it 3 px up and left. `button::default_button_bounds(face)` works that out.
- A hint set with `set_size_hint` is used as it is.

An [alert](./alert.md) and a [file chooser](./file-chooser.md) do this for their default button.

## Methods

| Method | Does |
|---|---|
| `set_text(text)` / `get_text()` | The label. |
| `set_border_width(width)` / `get_border_width()` | Label inset. |
| `is_selected()` | `true` while drawn pressed. |
| `is_checked()` / `set_checked(checked)` | A toggle's state; `set_checked` repaints but emits no event. |
| `set_color(color)` | Background color when not pressed. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::Clicked { id, button, count }` | The left button is released over the button while it is still pressed; with `activate_on_press`, when it goes down; on Space or Return while focused; for a default or cancel button, also on Return or Escape. | `engine.on_click(id, ..)` |
| `Event::Toggled { id, checked }` | A toggle button is activated; `checked` is the new state. | `engine.on_toggle(id, ..)` |
| `EngineEvent::DialogDismissRequested { id }` | A `dismisses_dialog` button is activated. Inside an open [modal dialog](../forms/modal-dialogs.md) it closes the dialog, and the `open_modal` callback receives the button's ID. | `ui.open_modal(..)`, `engine.on_engine_event(..)` |

The application also still receives `Event::Activated { id }` when the form's default or cancel key picks the button (Return or Escape), but not for Space, or for Return on a focused button that is not the default.

## Notes

Behavior: pressing the mouse button inverts the button (black background, white text). Dragging off it restores the normal look and dragging back inverts it again. The click only counts if the mouse button is released while the button is still inverted.

The pressed look follows `VisualState::PRESSED`, which the mouse sets and clears; setting that flag yourself with `set_state` draws the button pressed too.

## Mnemonic

A `_` before a character in the label (`Button::new("_Save")`) underlines it, and Alt plus that letter clicks the button. See [Keyboard mnemonics](../concepts/keyboard-mnemonics.md).

A button whose label is data rather than a command, such as a resource name like `APP_LOGO`, calls `without_mnemonic()`: its label is drawn exactly as written, and it has no mnemonic.

## Design credits

Inspired by: Default and cancel buttons on the classic Mac, GEM, Motif, Windows, Qt, and GTK; toggle buttons everywhere. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

Per-state colors are planned; see the [roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md).
