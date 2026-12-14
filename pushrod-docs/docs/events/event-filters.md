---
sidebar_position: 4.5
title: Event filters
description: Watch or swallow another widget's input, for one widget, a subtree, or the whole application, without subclassing it.
---

# Event filters

An **event filter** sees a widget's input before the widget does, and may swallow it. Use one to change how Return behaves in a field of a dialog, to add a global shortcut layer, to take over input while a designer is open, or to record input for a test, all without writing a new widget.

```mermaid
flowchart TD
    I["Input event"] --> F["Filters that watch the target,<br/>in installation order"]
    F -- "Propagation::Continue" --> C["Capture, target, bubble"]
    F -- "Propagation::Stop" --> S["Swallowed:<br/>no widget receives it"]
```

## Installing and removing

`Engine::add_event_filter(target, filter)` returns a `FilterId`; `Engine::remove_event_filter(id)` takes the filter out and returns `true` if it was installed. The filter is called with your application state, a [`Ui` handle](../guides/handling-events.md#the-ui-handle), and the event, and answers with a [`Propagation`](./event-propagation.md#handling-and-stopping).

| `FilterTarget` | The filter sees events whose target is |
|---|---|
| `Widget(id)` | the widget `id` |
| `Subtree(id)` | the widget `id` or any of its descendants |
| `Application` | any widget |

The **target** is the widget the event is for: the top-most widget under the pointer (or the one that captured the mouse), or the focused widget for keys. A filter sees each event once, before the capture phase. So a `Widget` filter on a container does not see events aimed at its children, and a composite widget, whose parts are widgets too, is filtered with `Subtree`.

Filters run in the order installed. The first to answer `Stop` ends delivery, and the filters after it do not see the event. A filter may change widgets, move the focus, or post events through `ui`; it cannot install or remove filters. To switch one on and off while the application runs, have it check a flag in your state.

When a watched widget is removed, its filters are removed with it.

[Design mode](../forms/design-mode-hooks-for-chassis.md) is a filter of Pushrod's own that runs before yours: it swallows all input meant for the form being designed, so your filters do not see those events.

## Logging every key press

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::event::{Event, Propagation};
use pushrod::filter::FilterTarget;
use pushrod::geometry::size;
use pushrod::input::{InputEvent, Key, Modifiers};

fn main() {
    // The application state is the log of every key pressed.
    let mut engine: Engine<Vec<Key>> = Engine::new(size(200, 200), 30);

    let log = engine.add_event_filter(FilterTarget::Application, |keys, _ui, event| {
        if let Event::KeyPressed { key, .. } = event {
            keys.push(*key);
        }

        // Watch only: the focused widget still receives the key.
        Propagation::Continue
    });

    let mut keys = Vec::new();

    // `dispatch` routes input as the run loop does, without a window.
    engine.dispatch(
        InputEvent::KeyDown {
            key: Key::Char('h'),
            modifiers: Modifiers::empty(),
            repeat: false,
        },
        &mut keys,
    );

    assert_eq!(keys, [Key::Char('h')]);
    assert!(engine.remove_event_filter(log));
}
```

`cargo run --example event_filters` runs a longer version that also swallows Return in one field.

## What filters see

Filters see input on its way to a widget: `PointerPressed`, `PointerReleased`, `PointerMoved`, `PointerEntered`, `PointerExited`, `Scrolled`, `Touch`, `KeyPressed`, `KeyReleased`, `TextEntered`, and `TextComposing`. They see it even when the target is disabled, hidden, or does not ask for that class of event.

They do not see:

- semantic events such as `Clicked` and `ValueChanged`, custom events, broadcasts, engine events, or files dropped from the operating system;
- input the run loop's [event mask](../concepts/event-masks-for-the-run-loop-and-for-widgets.md) excludes, or that is dropped while the application is busy;
- the pointer motion and release that a [drag-and-drop](./drag-and-drop-within-the-application.md) in progress takes for itself (they do see its Escape);
- input you send yourself with `WidgetCache::handle_event` or `WidgetCache::propagate`, which have no filters.

Filters run for input routed by `Engine::run`, `Engine::dispatch`, and `Engine::next_event_with`. `Engine::next_event` has no application state to give them, so it runs none, as it runs no callbacks.

## What swallowing does

`Propagation::Stop` also cancels what Pushrod itself would have done with the event.

| Swallowed event | What does not happen |
|---|---|
| Key press | No [action shortcut](./actions-and-keyboard-shortcuts.md), and no Tab, arrow key, Return, Escape, or mnemonic handling |
| Pointer press | No focus change, pressed look, pop-up closing, or drag |
| Pointer entry | No hovered look |

A swallowed pointer press still **captures** the mouse, so the motion and release that follow keep the same target and pass through the same filters. A designer can follow a drag this way. The widget receives the release unless the filter swallows that too; a button that never saw the press does not click.

A tap on a touch screen is delivered as touches and then as a left click, so filters see both.

## Engine events

| Engine event | Emitted when |
|---|---|
| `EventFilterAdded { filter, target }` | A filter was installed. |
| `EventFilterRemoved { filter }` | A filter was removed, by you or with its widget. |
| `EventFiltered { filter, target, kind }` | A filter swallowed an event of `kind` meant for the widget `target`. Design mode reports the events it swallows with the filter ID `pushrod::design::DESIGN_FILTER`. |

See [Engine events](./engine-events.md).
