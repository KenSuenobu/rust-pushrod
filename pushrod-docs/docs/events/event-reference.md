---
sidebar_position: 1
title: Event Reference
description: Every Pushrod event, its fields, and when it is emitted.
---

# Event Reference

`pushrod::event::Event` is the one type for everything that happens in a Pushrod application. Each variant names what happened and carries named fields. Widgets receive events in `handle_event`, and applications receive the events widgets emit through [callbacks or `next_event`](../guides/handling-events.md).

```rust
use pushrod::event::{Event, EventKind};

fn describe(event: &Event) -> String {
    match event {
        Event::Clicked { id, count, .. } => format!("widget {} clicked {} time(s)", id, count),
        other => format!("{:?} on {:?}", other.kind(), other.widget()),
    }
}

assert_eq!(Event::CloseRequested.kind(), EventKind::CloseRequested);
assert_eq!(Event::CloseRequested.widget(), None);
```

Two methods are on every event:

| Method | Returns |
|---|---|
| `event.kind()` | The `EventKind`: the variant without its data. Used by masks and the callback registry. |
| `event.widget()` | `Option<WidgetId>`: the widget the event concerns. `None` for window, time, engine, custom, and raw events. |

Positions are `Point`s in window coordinates.

## Pointer

| Event | Emitted when |
|---|---|
| `PointerEntered { id }` | The pointer moves onto widget `id`. |
| `PointerExited { id }` | The pointer moves off widget `id`. |
| `PointerMoved { id, position }` | The pointer moves. Sent to the widget that captured the mouse, or the one under the pointer. |
| `PointerPressed { id, button, position, count }` | A mouse button goes down over widget `id`. The widget captures the mouse until release. |
| `PointerReleased { id, button, position, count }` | A mouse button goes up. Sent to the widget that captured the press. |
| `Clicked { id, button, count }` | A widget was pressed and released on itself. `count` is 1 for a single click, 2 for a double click. |
| `Scrolled { id, delta, precise }` | The wheel or trackpad scrolls over widget `id` (the widget under the pointer as of the last mouse event). `delta.y` is positive away from the user (up) and `delta.x` positive to the right, in whole notches; `precise` is the same distance with a trackpad's fractions kept. It bubbles, so a [Container](../widgets/container.md) pans for scrolls over its children. |
| `Touch { id, finger, phase, position, device }` | A finger touches (`Down`), moves on (`Moved`), or lifts from (`Up`, `Cancelled`) a touch screen (`Direct`) or trackpad (`Indirect`). Every finger of one touch goes to the widget under the first finger. It bubbles. See [Gestures](./gestures.md). |

## Keyboard

| Event | Emitted when |
|---|---|
| `KeyPressed { id, key, modifiers, repeat }` | A key goes down (`repeat` is `true` for auto-repeat). |
| `KeyReleased { id, key, modifiers }` | A key goes up. |
| `TextComposing { id, text, cursor }` | The input method changed its composition (pre-edit) text; empty `text` means it ended. Not field content until committed. See [Text input and IME](../guides/text-input-and-ime.md). |
| `TextEntered { id, text }` | Text is typed, or an input-method composition is committed. |
| `PasteText { id, text }` | The clipboard text widget `id` asked for with `EventCtx::request_paste`, read once in the same pass. Sent only to that widget; no mask filters it. |
| `PasteImage { id, data }` | The clipboard picture widget `id` asked for with `EventCtx::request_image_paste`, as the bytes of an image file. Without a picture, the answer is a `PasteText`. Sent only to that widget; no mask filters it. |

## Focus

| Event | Emitted when |
|---|---|
| `FocusGained { id }` | Widget `id` becomes the keyboard focus. |
| `FocusLost { id }` | Widget `id` stops being the keyboard focus. |

## Semantic (emitted by widgets)

| Event | Emitted when |
|---|---|
| `Activated { id }` | A widget is activated. |
| `Toggled { id, checked }` | A checkable widget changes state, or an [Expander](../widgets/expander.md) opens or closes; `checked` is the new state (for an expander, the new expanded state). |
| `ValueChanged { id }` | A slider, spinner, or similar changes value. |
| `SelectionChanged { id }` | A selection changes, such as a [List View](../widgets/list-view.md) row being selected a [Table View](../widgets/table-view.md) row being selected, or a [Tab View](../widgets/tab-view.md) page being shown. |
| `TextChanged { id }` | An editor's text changes. |
| `EditingFinished { id }` | Editing is confirmed or the editor loses focus. |
| `UndoStepEnded { id }` | An editor ended the current [undo step](../concepts/undo-and-redo-command-stack.md#text-fields), so its next edit is a step of its own. Queue it with `ctx.end_undo_step()`; a text field sends one before and after a paste. |
| `AccessoryClicked { id, which }` | A search or custom accessory inside an editor is clicked; `which` is `AccessorySide::Leading` or `Trailing`. |
| `Dropped { id, payload }` | A payload was dropped on target `id`, by a [drag](./drag-and-drop-within-the-application.md) or as files from the OS. |
| `Triggered { id, action }` | A named action is triggered: a [menu item](../widgets/menu-bar-and-menus.md) was chosen, and `action` is its action name. |
| `ContextMenuRequested { id, position }` | The user asks for a context menu. |
| `PropertyChanged { id, name }` | A named property changes. |
| `ViewportChanged { id, offset }` | A scrolling widget's visible area moves or changes size, such as a [Container](../widgets/container.md) panned or resized. |

## Lifecycle

| Event | Emitted when |
|---|---|
| `Shown { id }` / `Hidden { id }` | A widget becomes visible / hidden. |
| `Resized { id, size }` | A widget changes size. |
| `Moved { id, origin }` | A widget changes origin. |
| `Removed { id }` | A widget is removed from the tree. |

## Window, time, engine, and extension

Window events are [broadcast](../concepts/broadcast-events-to-all-interested-widgets.md) rather than sent to one widget.

| Event | Emitted when |
|---|---|
| `WindowResized { size }` | The window changes size. Broadcast to widgets with `WINDOW` in their mask. |
| `WindowFocusChanged { focused }` | The window gains or loses focus. Broadcast to widgets with `WINDOW` in their mask. |
| `CloseRequested` | The user asks to close the window. Delivered only while the application has an `engine.on_close_request` callback; without one, closing the window stops the engine. See [Asking before the window closes](../guides/handling-events.md#asking-before-the-window-closes). |
| `Tick { elapsed }` | A frame passes while a widget animates: the widget asked for it with `ctx.request_animation()`. See [Timers and idle callbacks](../concepts/timers-and-idle-callbacks.md). |
| `Engine(EngineEvent)` | Pushrod performs an internal action. |
| `Custom(CustomEvent)` | An application or library defines its own event. See [Custom Events](./custom-events.md). |

:::note[What emits what today]
Pointer, key, and text events propagate: see [Event propagation](./event-propagation.md). The cache currently produces the pointer events (`PointerEntered`, `PointerExited`, `PointerMoved`, `PointerPressed`, `PointerReleased`), and `Button` emits `Clicked`. The other variants are the shared vocabulary that later features (keyboard, focus, new widgets, timers) emit; `EngineEvent` currently has `EventMaskChanged { scope, old, new }` and `WidgetAdded { id, parent }`; see [Engine events](./engine-events.md).
:::

## Renamed from the first release

| Before | Now |
|---|---|
| `PushrodEvent::BoundsChange(from, to)` | `PointerExited { id: from }` then `PointerEntered { id: to }` |
| `PushrodEvent::Clicked(id, clicks)` | `Clicked { id, button, count }` |
| `PushrodEvent::SystemEvent(id, event)` | `PointerPressed`, `PointerReleased`, or `PointerMoved` (`Raw` for an unmapped SDL2 event) |
