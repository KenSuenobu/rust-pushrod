---
sidebar_position: 4
title: Application lifecycle
---

# Application lifecycle

An application has two moments it often needs to handle: the start, before anything is drawn, and the close, when the user asks to leave. Pushrod gives each a callback.

```mermaid
flowchart TD
    A["Engine::run (or the first dispatch)"] --> B["on_start callbacks run once"]
    B --> C["EngineEvent::Started"]
    C --> R["Remembered state restored (EngineEvent::StateRestored)"]
    R --> D["First frame is drawn"]
    D --> E["User closes the window"]
    E --> F{"on_close_request callbacks"}
    F -- "all answer Close" --> G["Engine stops"]
    F -- "any answers Stay" --> H["EngineEvent::CloseVetoed"]
    H --> D
    I["ui.quit()"] --> G
    G --> S["State saved (EngineEvent::StateSaved)"]
```

With a state file (`engine.set_application_name("My App")`), the window's size and position and the widgets' layout state are restored when the run loop starts and saved when it stops. See [Remembering window and layout state](../guides/remembering-state.md).

## Startup

`engine.on_start(|state, ui| ..)` runs once, before the first frame. Use it to load data, open a form, or start a timer. It runs when `Engine::run` starts, or on the first `Engine::dispatch` or `Engine::next_event_with` (so tests see it too), and never again. Afterward the engine emits `EngineEvent::Started { callbacks }`.

```rust
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::input::InputEvent;

let mut engine: Engine<u32> = Engine::new(size(320, 200), 30);

engine.on_start(|count, _ui| *count += 1);

let mut count = 0;
engine.dispatch(InputEvent::Exposed, &mut count);
engine.dispatch(InputEvent::Exposed, &mut count);
assert_eq!(count, 1);
```

## Close requests

Without a close callback, closing the window stops the engine at once. With `engine.on_close_request(|state, ui| -> CloseDecision)`, closing delivers `Event::CloseRequested` and asks every callback:

| Answer | Effect |
| --- | --- |
| `CloseDecision::Close` | Allows the close. The window closes when every callback answers `Close`. |
| `CloseDecision::Stay` | Vetoes. The application keeps running and the engine emits `EngineEvent::CloseVetoed`. One `Stay` is enough. |

`ui.quit()` ends the application immediately, bypassing the callbacks. With [several windows](./multiple-windows.md), it closes all of them, while `ui.shutdown()` closes only the callback's own. A callback that asks a question with an alert returns `Stay`, and the alert's answer calls `ui.quit()`:

```rust
use pushrod::engine::{CloseDecision, Engine};
use pushrod::geometry::size;
use pushrod::input::InputEvent;

let mut engine: Engine<bool> = Engine::new(size(320, 200), 30);

// Closes only once nothing is left unsaved.
engine.on_close_request(|unsaved, _ui| {
    if *unsaved {
        CloseDecision::Stay
    } else {
        CloseDecision::Close
    }
});

engine.dispatch(InputEvent::Quit, &mut true);
assert!(engine.is_running());

engine.dispatch(InputEvent::Quit, &mut false);
assert!(!engine.is_running());
```

## Example: quit confirmation

`cargo run -p pushrod-sdl2 --example close_and_title` asks "Close without saving?" in an alert while there are unsaved changes. See also [Handling events](../guides/handling-events.md#asking-before-the-window-closes).
