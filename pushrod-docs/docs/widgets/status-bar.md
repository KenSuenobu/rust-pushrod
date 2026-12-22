---
sidebar_position: 18.96
title: Status Bar
description: A strip at the bottom of a window with a message area that clears itself, hover hints from actions, and permanent fields.
---

# Status Bar

`StatusBar` (module `pushrod_widgets::status_bar`): a strip at the bottom of a window for what the application wants to say without interrupting. A message area on the left shows transient text such as `Saved report.txt`; permanent fields on the right show things like `Ln 12, Col 4`. A message can clear itself after a timeout, and the [action](../events/actions-and-keyboard-shortcuts.md) status text appears while the pointer is over a widget made from it.

The status bar is a [composite widget](../guides/composite-widgets.md), and every piece of text is a [Text](text.md) part, so each can be retrieved and restyled (font, color, text).

![The Status Bar page of the showcase: a bar with the message "Saved report.txt" and a field "Ln 12, Col 4"; a bar with the message "Ready" and three fields; and an empty bar](/img/screenshots/showcase-page-status-bar.png)

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Message: show_message(text, timeout)
    Message --> Empty: the timeout passes
    Message --> Message: show_message again (the timeout starts over)
    Message --> Hint: the pointer enters a widget with a hint
    Empty --> Hint: the pointer enters a widget with a hint
    Hint --> Message: the pointer leaves, and a message is waiting
    Hint --> Empty: the pointer leaves
```

## Creating it

```rust checked title="src/status.rs"
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::status_bar::StatusBar;
use std::time::Duration;

/// The status bar of a fictional text editor, with a hint for its Save button.
pub fn build_status(engine: &mut Engine, save_button: WidgetId) -> WidgetId {
    let bar = engine.add_widget(
        StatusBar::new()
            .at(0, 456)
            .size(640, 24)
            .field("Ln 12, Col 4", 110),
    );
    let save = Action::new("Save").status_text("Writes the document to disk");

    // The text shown in the message area while the pointer is over the button.
    let _ = StatusBar::set_action_hint(engine.widgets(), bar, save_button, &save);

    // Hover events reach the application through on_event; the bar does the rest.
    engine.on_event(move |_state, ui, event| {
        StatusBar::follow_hover(ui.widgets(), bar, event);
    });

    // A message that clears itself after three seconds.
    let _ = StatusBar::show_message(
        engine.widgets(),
        bar,
        "Saved report.txt",
        Some(Duration::from_secs(3)),
    );

    bar
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `StatusBar::new()` | none | required | An empty bar, 460 pixels wide and 24 high. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `460, 24` | Width and height in pixels. |
| `message(text)` | `&str` | empty | A message that stays until it is replaced. |
| `field(text, width)` | `&str`, `u32` | none | Adds a permanent field to the right of the fields added before it. `width` includes its divider. |

## Messages

`StatusBar::show_message(cache, bar, text, timeout)` replaces the message. With `Some(duration)` the message clears itself when the time has passed; with `None` it stays until the next message. Showing a message again starts its timeout over. The time is counted by the core's animation ticks, so the application needs no timer. `StatusBar::clear_message(cache, bar)` clears the message at once.

## Hints

A hint is the text shown in the message area while the pointer is over some widget, such as a menu item or a tool button. It hides the message, and the message comes back when the pointer leaves.

1. Give the widget its hint with `StatusBar::set_hint(cache, bar, widget, text)`, or use an action's `status_text` with `StatusBar::set_action_hint(cache, bar, widget, &action)`. An empty text removes the hint.
2. Call `StatusBar::follow_hover(cache, bar, event)` for every event in `Engine::on_event`. It shows the hint on `PointerEntered` and takes it away on `PointerExited`, and returns `true` when the text changed.

## Methods

| Method | Does |
|---|---|
| `fields()` | The fields' IDs, left to right. |
| `displayed()` | The text the message area shows: the hint if there is one, otherwise the message. |
| `current_message()` | The message, even while a hint hides it. |
| `time_left()` | The time before the message clears; `None` if it stays. |
| `StatusBar::add_field(cache, bar, text, width)` | Adds a field at the right; returns its ID. |
| `StatusBar::remove_field(cache, bar, index)` | Removes a field; returns its ID. |
| `StatusBar::set_field_text(cache, bar, index, text)` | Changes a field's text. |
| `StatusBar::set_field_width(cache, bar, index, width)` | Changes a field's width; give the last field the space the others leave to keep the fields on the left. |
| `field_widths()` | Each field's width, left to right. |
| `typed_parts()` | The `StatusBarParts { message, fields }`. |

The functions that take a `cache` return an `Error` if `bar` does not exist or is not a status bar, and (for the field functions) if there is no field at `index`.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| (none) | The status bar only displays | n/a |

Like every widget it can also receive application-defined custom events in `handle_event`.

## Parts

`StatusBar` is a composite:

| Part | Type | Holds |
|---|---|---|
| `message` | `Text` | The message area; it takes the width the fields leave. |
| `field:0`, `field:1`, ... | `Text` | The permanent fields, left to right. |

Every part is a normal `Text`, so its font and colors can be changed through the cache:

```rust checked title="src/restyle.rs"
use pushrod::cache::WidgetCache;
use pushrod::color::Color;
use pushrod::composite::TypedParts;
use pushrod::widget::WidgetId;
use pushrod_widgets::status_bar::StatusBar;
use pushrod_widgets::text::Text;

/// Shows a fictional editor's status messages in dark red.
pub fn message_in_red(cache: &mut WidgetCache, bar: WidgetId) {
    let message = cache.get_as::<StatusBar>(bar).map(|b| b.typed_parts().message);

    if let Some(text) = message.and_then(|id| cache.get_as_mut::<Text>(id)) {
        text.set_font_color(Color::RGB(160, 0, 0));
    }
}
```

## Notes

- Drawn as in the design mockup: a white strip with a one-pixel black border and a one-pixel divider before each field. Message text starts 8 pixels from the left; field text starts 12 pixels after its divider.
- The first animation tick after a message is shown only starts its clock, so a message stays for its timeout plus up to one frame.
- Text wider than its area is shortened with an ellipsis, as `Text` does.
- A message replaced while a hint is showing appears when the pointer leaves.

## Design credits

Inspired by: Status bars in Windows, Qt, and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- A size grip at the right-hand end.
