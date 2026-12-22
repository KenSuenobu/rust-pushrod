---
sidebar_position: 18.995
title: Tooltip
description: Short help text shown after the pointer rests on a widget.
---

# Tooltip

`Tooltip` (module `pushrod_widgets::tooltip`): short help text shown after the pointer rests on a widget, so icon buttons and terse labels explain themselves. It is a pale box with a one-pixel black border, drawn above everything else in the window.

You turn tooltips on once, then give widgets their text. You never place or show the box yourself.

![A Save button with the tooltip "Save the current file" below it](/img/screenshots/tooltip.png)

```mermaid
stateDiagram-v2
    [*] --> Hidden
    Hidden --> Waiting: the pointer moves
    Waiting --> Waiting: it moves again (the delay starts over)
    Waiting --> Shown: it rests for 600 ms on a widget with a tooltip
    Waiting --> Hidden: a press, key, or scroll
    Shown --> Waiting: the pointer moves
    Shown --> Hidden: a press, key, or scroll
```

## Creating it

Call `enable_tooltips` (from `TooltipExt`, also in the prelude) once, at startup. Without it, no tooltip is shown.

```rust checked title="src/tips.rs"
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::widget::Widget;
use pushrod_widgets::button::Button;
use pushrod_widgets::tooltip::TooltipExt;
use std::time::Duration;

/// The buttons of a fictional text editor, each explaining itself.
pub fn build_buttons(engine: &mut Engine) -> Result<()> {
    engine.enable_tooltips()?;

    // Optional: the delay is 600 ms unless changed.
    engine.set_tooltip_delay(Duration::from_millis(500));

    let mut save = Button::new("Save").at(20, 20).size(70, 26);

    save.set_tooltip("Save the current file");
    engine.add_widget(save);

    // A control bound to an action takes the action's tooltip.
    let open = engine.add_widget(Button::new("Open").at(100, 20).size(70, 26));
    let action = engine.add_action(Action::new("Open").tooltip("Open a file"));

    engine.bind_widget(action, open);

    Ok(())
}
```

## Methods

| Method | Does |
|---|---|
| `engine.enable_tooltips()` | Turns tooltips on; returns the box's ID. |
| `widget.set_tooltip(text)` | Sets a widget's tooltip; an empty string removes it. |
| `widget.tooltip()` | The widget's tooltip. |
| `engine.set_tooltip_delay(delay)` | How long the pointer rests before the tooltip appears. |
| `cache.tooltip_owner()` | The widget whose tooltip is on screen, if any. |
| `cache.hide_tooltip()` | Hides the tooltip until the pointer moves again. |
| `engine.set_tooltip_box(widget)` | Draws tooltips with a widget of your own instead. It gets the text through its `text` property and is sized to its `size_hint`. |

The `cache` methods are on `WidgetCache`: `engine.widgets()`, or `ui.widgets()` in a callback.

## How it behaves

- **When.** The pointer has to rest for the delay. Any movement hides the tooltip and starts the delay over.
- **What hides it.** Moving the pointer, pressing a mouse button or a key (including a shortcut), typing, scrolling, touching, resizing the window, or the window losing focus. After anything but a movement, it stays hidden until the pointer moves.
- **Which text.** The widget under the pointer, or else its nearest ancestor with a tooltip, so a tooltip on a composite covers its parts. A pop-up such as a menu does not take its parent's.
- **Where.** Below the pointer; above it near the bottom edge; beside it in a very short window. It stays inside the window and never under the pointer. Text too wide for the window ends in an ellipsis, and a window too small for the box shows none.
- **Disabled widgets** show their tooltip, so it can say why. Widgets behind a modal dialog show none.
- **Changes.** If the widget is removed or hidden, or its text changes, the tooltip hides.

## Events and callbacks

The box only draws, so it has no widget events. The engine emits [engine events](../events/engine-events.md):

| Engine event | Emitted when | Callback |
|---|---|---|
| `TooltipShown { id }` | A tooltip appeared for widget `id`. | `on_engine_event` |
| `TooltipHidden { id }` | The tooltip for widget `id` was hidden. | `on_engine_event` |

## Common methods

Every widget also has the methods of the `Widget` trait. The box's fill color, border, and font can be changed through the cache, using the ID `enable_tooltips` returns; see [Per-state appearance](../concepts/per-state-appearance.md).

## Notes

- Drawn as in the design mockup: a `(255, 255, 225)` fill, a one-pixel black border, 12-point text 6 pixels from the left, and at least 20 pixels high.
- The text is one line; a line break is drawn as a space.
- The box is a child of the root widget, but layouts, forms, and the accessibility tree leave it out. Screen readers get the tooltip as the [description](../concepts/accessibility.md) of the widget itself.
- Backends don't report the pointer leaving the window, so a pointer that leaves over a widget with a tooltip can still bring it up.

## Design credits

Inspired by: Balloon Help on the classic Mac; tooltips in Windows, Qt, and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- A tooltip for the [text field](text-field.md)'s Caps Lock indicator.
