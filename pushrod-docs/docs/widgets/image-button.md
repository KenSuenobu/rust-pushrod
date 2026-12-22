---
sidebar_position: 11
title: Image Button
description: A button that shows a picture, alone or beside a text label, with every Button behavior.
---

# Image Button

`ImageButton` (module `pushrod_widgets::image_button`): a button that shows a picture, or a picture next to a text label. It is for toolbars, palettes, and compact dialogs. The picture is an image file, loaded once and cached by the backend like the [Image](image-widget.md) widget's; `ImagePosition` says where it goes relative to the label.

![An Image Button page: buttons with the picture alone, left of, right of, above, and below the label, then toggle, pressed, disabled, mnemonic, and on-press buttons](/img/screenshots/showcase-page-image-button.png)

## Creating it

```rust checked title="src/toolbar.rs"
use pushrod_widgets::image_button::{ImageButton, ImagePosition};

/// A fictional toolbar: a toggle button with only a picture, and a labelled button
/// with the picture above its text.
pub fn toolbar_buttons() -> (ImageButton, ImageButton) {
    let bold = ImageButton::new("assets/bold.png", "")
        .at(10, 10)
        .size(32, 32)
        .position(ImagePosition::Only)
        .toggle();
    let save = ImageButton::new("assets/save.png", "_Save")
        .at(52, 10)
        .size(64, 56)
        .position(ImagePosition::Above);

    (bold, save)
}
```

Register callbacks as for a [Button](button.md): `engine.on_click(id, ..)` and, for a toggle button, `engine.on_toggle(id, ..)`.

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `ImageButton::new(image, label)` | path, text | required | The picture's path and the label (`""` for none). A `_` before a letter marks a keyboard mnemonic. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `100, 24` | Width and height in pixels. |
| `position(position)` | `ImagePosition` | `Left` | Where the picture goes: `Only`, `Left`, `Right`, `Above`, or `Below`. |
| `pressed_image(path)` | path | none | Picture shown while pressed or checked. |
| `hovered_image(path)` | path | none | Picture shown while the pointer is over the button. |
| `disabled_image(path)` | path | none | Picture shown while disabled. |
| `font(font)` / `font_color(color)` | `Font` / `Color` | default font, black | The label's font and color. |
| `default_action()` | none | off | Return activates it; drawn with a two-pixel ring. |
| `cancel_action()` | none | off | Escape activates it. |
| `toggle()` | none | off | Each activation flips it and emits `Toggled`. |
| `activate_on_press()` | none | off | Fires on press, not on release. |
| `dismisses_dialog()` | none | off | Activating it also asks the enclosing modal dialog to close. |

## Methods

| Method | Does |
|---|---|
| `image()` / `set_image(path)` | The normal picture's path; setting it invalidates the widget. |
| `get_text()` / `set_text(label)` | The label; setting it invalidates the widget. |
| `get_position()` / `set_position(position)` | Where the picture goes. |
| `set_truncate(mode)` | How a label that does not fit is shortened (default `Truncate::End`). |
| `is_checked()` / `set_checked(checked)` | A toggle button's state; `set_checked` does not emit `Toggled`. |
| `is_selected()` | `true` while the button is drawn pressed. |
| `typed_parts()` | The button's `ImageButtonParts { image, label }`. |

`image_button::layout(position, area, image, label)` is the function that places the picture and label; it is public so a custom widget can reuse it.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Clicked { id, button, count }` | On release inside the button (on press with `activate_on_press`) | `on_click(id, ..)` |
| `Toggled { id, checked }` | A toggle button is activated | `on_toggle(id, ..)` |
| `DialogDismissRequested { id }` | After the above, for a `dismisses_dialog` button | engine event |

A focused button (one given `Behavior::FOCUSABLE`) is also pressed by **Space** or **Return**; see [Pressing the focused button](../guides/keyboard-and-focus.md#pressing-the-focused-button).

It also re-emits `PointerPressed`, `PointerReleased`, `PointerEntered` and `PointerExited`, so `on_press`, `on_release` and `on_hover` work as they do for a Button. Like every widget it can still receive application-defined custom events in `handle_event`.

## Parts

`ImageButton` is a composite with two parts, found with `typed_parts()` as `ImageButtonParts`:

| Part | Type | Holds |
|---|---|---|
| `image` | `ImageWidget` | The normal picture's path. |
| `label` | `Text` | The label. |

The parts are hidden: the button draws the picture and label itself so the whole button is one click target. Change a part's path or text through the cache and call `cache.arrange_parts(button)`; the button adopts the new value. The button's own setters (`set_image`, `set_text`) reach the parts on the next frame.

## Notes

- The picture and label are placed together, centered in the button, with a four-pixel gap. A label too wide for the room is shortened with an ellipsis.
- Without a picture of its own for a state, a pressed or checked button is drawn inverted: black fill, white label, and the picture's colors inverted too (a black icon turns white; transparency is kept). The inverted copy is made once and cached by the backend (`Painter::image_inverted`). Give a `pressed_image` to use a different picture instead. A disabled button is dithered by the core unless it has a `disabled_image`.
- A picture that cannot be loaded leaves a gap and the label still draws.
- `ImagePosition::Only` hides the label. A picture-only button is named for screen readers by its tooltip.
- The fill is white until set with `set_color`.
- Registered as `pushrod.image_button` with properties `image` (the path) and `text` (optional).

## Design credits

Inspired by: Icon buttons in toolbars on every desktop system. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
