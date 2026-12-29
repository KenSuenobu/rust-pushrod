---
sidebar_position: 18.97
title: Message Bar
description: A dismissible banner for a message that does not block the window, with an icon, action buttons, and a close box.
---

# Message Bar

`MessageBar` (module `pushrod_widgets::message_bar`): a banner at the top of a form for a message that does not need a modal alert, such as "Connection lost. Retrying in 5 s." It shows an information icon, the message, optional action buttons, and a close box, and it slides in and out by animating its height.

![A Message Bar tile: a pale yellow banner reading "Connection lost. Retrying in 5 s." with a Retry now button and a close box](/img/screenshots/message-bar.png)

## Creating it

```rust checked title="src/network.rs"
use pushrod_widgets::message_bar::MessageBar;

/// A fictional connection warning with one action.
pub fn connection_warning() -> MessageBar {
    MessageBar::new("Connection lost. Retrying in 5 s.")
        .button("Retry now")
        .at(10, 10)
        .size(460, 36)
}
```

Listen for the buttons with `engine.on_click(id, ..)`, using the IDs in `MessageBarParts` once the bar is in a window.

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `MessageBar::new(message)` | `impl Into<String>` | required | The text next to the icon. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `460, 36` | Width, and the height the bar has when open. |
| `button(label)` | `impl Into<String>` | none | Adds an action button, to the right of those added before it. |
| `open(bool)` | `bool` | `true` | Starts open or closed, without animation. |

## Parts

A message bar is a composite. `typed_parts()` returns `MessageBarParts`:

| Part | Type | Role |
|---|---|---|
| `icon` | circled `i` | The information icon. |
| `message` | `Text` | The message. |
| `buttons` | `Vec<Button>` | The action buttons, left to right. |
| `close` | `Button` | The close box, captioned `x`. |

Every part can be fetched with `cache.get_as_mut::<Text>(parts.message)` (or `Button`) and restyled: its font, color, and text. `MessageBar::add_button(cache, bar, label)` adds an action to a bar that is already in a window.

## Methods

| Method | Does |
|---|---|
| `MessageBar::show(cache, bar)` | Slides the bar open over 180 ms. Emits no event. |
| `MessageBar::hide(cache, bar)` | Slides the bar closed over 180 ms. Emits no event. |
| `is_open()` / `set_open(bool)` | The state; `set_open` changes it at once, without animation. |
| `message()` / `set_message(text)` | The message. Use `MessageBar::set_message_in(cache, bar, text)` for a bar in a window, which updates the message part too. |
| `open_height()` | The height the bar has when open. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::Clicked { id, .. }` | An action button or the close box is clicked; `id` is that part's ID. | `engine.on_click(id, ..)` |

## How it opens and closes

```mermaid
stateDiagram-v2
    [*] --> Open
    Open --> Closed: close box or hide
    Closed --> Open: show
```

## Notes

- The height animates over 180 ms with ease-out; the parts are shown once the bar is fully open and hidden while it slides or is closed. With reduced motion on, it opens and closes at once.
- A parent with a layout (such as a `Column`) moves the siblings below the bar as its height changes.
- The close box slides the bar closed on its own; the application only needs a callback if it wants to react.
- `show`, `hide`, and `set_open` are for the application and emit no event.
- In a right-to-left window the icon moves to the right and the buttons to the left.
- Screen readers announce it as a group named after the message.

## Design credits

Inspired by: GTK info bars; inline notifications in modern applications. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
