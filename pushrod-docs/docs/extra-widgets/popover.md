---
sidebar_position: 3
title: Popover
description: "A floating panel anchored to a control: placed below it or flipped to fit the window, holding any widgets, closed by Escape, an outside click, or close(), modal or modeless."
---

# Popover

`Popover` (module `pushrod_extra_widgets::popover`, registered as `extra.popover`) is a floating panel attached to a control: the panel that a date, color, or font picker, a menu button, or an inline editor opens next to the control that opened it. It holds any widget tree, is drawn above everything else in the window, and goes away when you are done with it.

The popover is a [composite widget](../guides/composite-widgets.md) with one part, `"content"`: the widget you give it, usually a `Panel` you add controls to. It is drawn flat: a white panel, a one-pixel black border, and a notch pointing at the anchor. No shadow.

![Four steps: a Due field with a drop-down button; the popover open under it, its notch pointing at the button, holding a Remind me check box and a Done button; a click outside; the popover gone and the focus back on the field. Below: near the window's bottom edge the popover flips above its anchor](/img/screenshots/popover.png)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: Popover::open (PopoverOpened)
    Open --> Closed: Escape (PopoverClosed Escape)
    Open --> Closed: click outside, modeless only (PopoverClosed Outside)
    Open --> Closed: anchor hidden (PopoverClosed AnchorHidden)
    Open --> Closed: Popover::close or request_close (PopoverClosed Programmatic)
```

## Creating it

```rust checked title="src/due_date.rs"
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::widget::{Behavior, Widget, WidgetId};
use pushrod_extra_widgets::popover::{Popover, PopoverCallbacks, PopoverCloseReason};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::panel::Panel;

/// Adds a "Due" button that opens a popover holding a check box and a Done button.
///
/// # Arguments
///
/// * `engine` - The engine to add the widgets to.
///
/// # Returns
///
/// The popover's ID.
///
/// # Errors
///
/// Returns an error if the popover cannot be opened.
pub fn build(engine: &mut Engine<u32>) -> Result<WidgetId> {
    let mut due = Button::new("Due: 11/24/2026").at(20, 20).size(160, 24);

    // The focus comes back to the anchor when the popover closes.
    due.set_behavior(due.behavior() | Behavior::FOCUSABLE);
    let due = engine.add_widget(due);

    let popover = engine.add_widget(
        Popover::new(Box::new(Panel::new()))
            .anchor(due)
            .size(220, 110),
    );
    let content = engine
        .widgets()
        .get_as::<Popover>(popover)
        .and_then(Popover::content)
        .unwrap_or(popover);

    engine.add_child_widget(content, CheckBox::new("Remind me").at(10, 10).size(150, 24));
    let done = engine.add_child_widget(content, Button::new("Done").at(10, 50).size(80, 26));

    engine.on_click(due, move |_state, ui| {
        let _ = Popover::open(ui.widgets(), popover);
    });
    engine.on_click(done, move |_state, ui| {
        Popover::close(ui.widgets(), popover);
    });
    engine.on_close(popover, |closes, _ui, _id, reason| {
        if reason != PopoverCloseReason::Escape {
            *closes += 1;
        }
    });

    Popover::open(engine.widgets(), popover)?;
    Ok(popover)
}
```

| Builder | What it sets | Default |
|---|---|---|
| `Popover::new(content)` | The content: any `Box<dyn Widget>`. It fills the panel inside the border. | (required) |
| `.anchor(id)` | The control the popover is attached to. Required before it opens. | none |
| `.size(w, h)` | The size, **including** the 8-pixel notch strip on the anchor's side. | 200 × 120 |
| `.modal(bool)` | `true` blocks the rest of the window until it closes. | `false` |

In a form file, `extra.popover` takes the common properties and `modal` (bool). Its content is an empty `Panel`; set the anchor with `set_anchor` before opening it.

## Methods

| Method | What it does |
|---|---|
| `Popover::open(cache, id)` | Places the popover, shows it in the overlay layer, moves the focus to the first focusable widget in its content, and posts `PopoverOpened`. Pass `engine.widgets()` or `ui.widgets()`. Fails if it has no anchor or is already open. |
| `Popover::close(cache, id)` | Closes it from the application with the reason `Programmatic`. Returns `false` if it was not open. |
| `popover::request_close(ctx, id)` | Closes it from a widget inside the content, which has an event context but no access to the window. |
| `set_anchor(id)` / `get_anchor()` | Changes or reads the anchor; takes effect the next time it opens. |
| `set_modal(bool)` / `is_modal()` | Changes or reads the mode; takes effect the next time it opens. |
| `is_open()` | `true` from `open` until it closes. |
| `side()` | The side it last opened on: `Below`, `Above`, `Right`, or `Left`. |
| `content()` | The content part's ID, to add widgets to. |
| `popover::place(anchor, size, window)` | Works out the placement without opening anything, for widgets that build on the popover. |

Every [common widget method](../widgets) works too.

## Placement

The popover opens **below** its anchor. When it does not fit in the window there, it tries **above**, then the **right**, then the **left**; when no side fits, it goes below and is moved inside the window. Along the anchor's edge it is centered on the anchor and kept inside the window, and the notch points at the anchor's center.

```mermaid
flowchart LR
    Open[open] --> B{Fits below?}
    B -- yes --> Below
    B -- no --> A{Fits above?}
    A -- yes --> Above
    A -- no --> R{Fits right?}
    R -- yes --> Right
    R -- no --> L{Fits left?}
    L -- yes --> Left
    L -- no --> Clamp[Below, moved inside the window]
```

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PopoverOpened { id }` | Shown | `on_open(id, \|state, ui, id\| ..)` |
| `PopoverClosed { id, reason }` | Closed (Escape, outside click, anchor hidden, programmatic) | `on_close(id, \|state, ui, id, reason\| ..)` |

Both are [custom events](../events/custom-events.md) whose payloads are the `PopoverOpened` and `PopoverClosed` structs. `on_open` and `on_close` come from the `PopoverCallbacks` trait, implemented for `Engine`; `engine.on_custom::<PopoverClosed, _>(..)` receives every popover's closes. `reason` is a `PopoverCloseReason`:

| Reason | Cause |
|---|---|
| `Escape` | Escape was pressed while the popover was open. |
| `Outside` | The mouse was pressed outside the popover and outside its anchor (modeless only). |
| `AnchorHidden` | The anchor, or one of its ancestors, was hidden. |
| `Programmatic` | `Popover::close` or `request_close`. |

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own, and opening and closing emit the engine events `MenuOpened` and `MenuClosed`.

## Notes

- **Keyboard:** while it is open, keys go to the focused widget inside it (a text field types as usual) and bubble up to the popover; Escape closes it. When nothing inside it has the focus, the keys go to the popover itself.
- **Focus:** opening moves the focus to the first focusable widget in the content. Closing gives it back to the anchor; if the anchor cannot take focus (a button is not focusable unless given `Behavior::FOCUSABLE`), the focus leaves the popover.
- **Mouse:** a press on the anchor leaves a modeless popover open, so the anchor decides what a second click does. A press anywhere else closes it, and still reaches the widget that was clicked.
- **Modal:** `.modal(true)` uses a [modal pop-up](../guides/keyboard-and-focus.md#menus-and-pop-ups): presses outside are ignored, only the popover's widgets take focus, and no backdrop is drawn. Escape, `close`, and `request_close` still close it.
- **Drawing:** it is drawn in the overlay layer, above every other widget and clipped to the window, not to its parent. Add it as a child of the window's root. The strip around the notch takes the color of the anchor's parent, so the notch stands on what the popover opened over.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Popover**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS NSPopover, GTK GtkPopover, MUI Popobject, and the pop-up panels of KDE's date and color buttons. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- A live page in the Pushrod Showcase, with golden screenshots from its tour: [#253](https://github.com/KenSuenobu/rust-pushrod/issues/253).
- The pickers and the menu button open their panels in a popover: see the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md).
