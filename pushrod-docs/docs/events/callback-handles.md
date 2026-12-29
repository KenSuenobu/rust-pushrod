---
sidebar_position: 6.7
title: Callback handles
description: Remove a callback, or silence it for a while, with the handle every on_* method returns.
---

# Callback handles

Every `on_*` method returns a `CallbackId`: the handle of the callback it registered. Keep it when you may need to **remove** the callback later, or to **silence** it while your own code changes a widget, so the callback does not answer its own change.

```mermaid
flowchart LR
    R["engine.on_click(..)"] -- "returns" --> H["CallbackId"]
    H --> D["disconnect<br/>removed for good"]
    H --> B["block<br/>skipped, still registered"]
    B -- "unblock" --> A["runs again"]
```

## Disconnecting

```rust checked title="src/main.rs"
use pushrod::prelude::*;
use pushrod_widgets::prelude::*;

fn main() {
    let mut engine: Engine<u32> = Engine::new(size(320, 80), 30);
    let button = engine.add_widget(Button::new("Count").at(10, 10).size(120, 28));

    let handle = engine.on_click(button, |clicks, _ui| *clicks += 1);

    // The callback never runs again. A second call finds nothing to remove.
    assert!(engine.disconnect(handle));
    assert!(!engine.disconnect(handle));
}
```

A callback can disconnect itself, or another one, with `ui.disconnect(handle)`. The callback is skipped from then on, even for the rest of the event being delivered, and removed once the running callbacks return.

## Blocking

| Method | Does |
|---|---|
| `ui.block(handle)` | Skips the callback until it is unblocked. Events it misses are dropped, not saved. |
| `ui.unblock(handle)` | Lets a blocked callback run again. |
| `ui.is_blocked(handle)` | Says whether the callback is blocked. |
| `ui.blocked(handle, \|ui\| ..)` | Blocks the callback, runs the closure, then puts the callback back as it was. |

Use `blocked` when code sets a value that has a change callback:

```rust checked title="src/main.rs"
use pushrod::prelude::*;
use pushrod_widgets::prelude::*;

fn main() {
    let mut engine: Engine<u32> = Engine::new(size(320, 80), 30);
    let slider = engine.add_widget(Slider::new(0.0, 100.0).at(10, 10).size(200, 24));

    let changed = engine.on_value_change(slider, |count, _ui| *count += 1);

    engine.on_idle(move |_count, ui| {
        // Resetting the slider here does not count as a change by the user.
        ui.blocked(changed, |ui| {
            if let Some(slider) = ui.get_mut::<Slider>(slider) {
                slider.set_value(0.0);
            }
        });
    });
}
```

The closure gets its own `ui`; use that one, not the outer one. The callback is unblocked when the closure ends, whether it finishes, returns early (`?` inside the closure leaves only the closure), or panics. A callback that was already blocked stays blocked.

## Engine events

Each change of state emits an [engine event](./engine-events.md): `CallbackDisconnected { callback }`, `CallbackBlocked { callback }`, and `CallbackUnblocked { callback }`. Blocking a callback that is already blocked, or unblocking one that is not, emits nothing.

## Things to know

- A handle is never reused within an engine, so a stale handle does nothing.
- `on_hover` and `on_focus_change` register two internal callbacks under one handle; the handle controls both.
- Removing a widget removes its callbacks; there is no need to disconnect them.
