---
sidebar_position: 5
title: Multiple windows
---

# Multiple windows

An application can have several operating-system windows: documents, tool palettes, inspectors, dialogs. Each window has its own `Engine`, with its own widgets, widget IDs, focus, timers, and title. All of them share one application state.

```mermaid
flowchart TB
    App["Application<br/>shared state"]
    App --> W1["Main window<br/>Engine + backend"]
    App --> W2["Palette<br/>Engine + backend"]
    App --> W3["Dialog (parent: main window)<br/>Engine + backend"]
    Sys[System events] -->|sorted by window| App
```

The operating system draws each window's frame (title bar, close button, borders). Pushrod draws everything inside it.

## Starting with several windows

`pushrod_sdl2::Application` owns the windows and the state. Create it first, open the windows, then run it:

```rust checked
use pushrod::prelude::*;
use pushrod_sdl2::{Application, WindowSettings};
use pushrod_widgets::prelude::*;

#[derive(Default)]
struct Inventory {
    items: u32,
}

fn main() -> Result<(), Error> {
    let mut app = Application::new(Inventory::default())?;

    let mut stock = Engine::new(size(300, 200), 60);
    let add = stock.add_widget(Button::new("New item").at(20, 20).size(120, 24));

    stock.on_click(add, |inventory: &mut Inventory, _ui| inventory.items += 1);
    app.open_window(stock, WindowSettings::new("Stock", size(300, 200)))?;

    let notes = Engine::new(size(200, 200), 60);

    app.open_window(notes, WindowSettings::new("Notes", size(200, 200)))?;

    let inventory = app.run();

    println!("{} items", inventory.items);
    Ok(())
}
```

`run` returns the state when the last window closes. `pushrod_sdl2::run(engine, settings, state)` is the short form for one window; its callbacks can open more.

Create the `Application` before the engines. `Engine::new` puts the [locale](../guides/localization.md) and Pushrod's replaced strings back to their defaults, unless an application exists.

## Windows from a callback

Every callback's `Ui` belongs to one window. `ui.window()` returns that window's `WindowId`, and `ui.app()` reaches the others:

| Call | What it does |
|---|---|
| `ui.app().open_window(engine, settings)` | Opens a window after the callback returns, and returns its `WindowId`. |
| `ui.app().window(id)` | Finds a window: a `WindowInfo` with its `id()`, `title()`, `parent()`, and `sender()`, or `None` if it isn't open. |
| `ui.app().windows()` | Lists every open window, for example for a Window menu. |
| `ui.app().close_window(id)` | Asks a window to close, as if the user had. |
| `ui.shutdown()` | Closes the callback's own window, without asking. |
| `ui.quit()` | Closes every window, without asking. |

This button opens a palette, or closes it if it is open:

```rust checked
use pushrod::prelude::*;
use pushrod::window::WindowId;
use pushrod_sdl2::WindowSettings;

#[derive(Default)]
pub struct State {
    palette: Option<WindowId>,
}

pub fn toggle_palette(engine: &mut Engine<State>, button: WidgetId) {
    engine.on_click(button, |state, ui| {
        let open = state.palette.and_then(|id| ui.app().window(id));

        if let Some(window) = open {
            ui.app().close_window(window.id());
        } else {
            let palette = Engine::new(size(180, 240), 60);
            let settings = WindowSettings::new("Palette", size(180, 240));

            state.palette = Some(ui.app().open_window(palette, settings));
        }
    });
}
```

A `WindowId` is never reused, so one kept after its window closed finds nothing. If a window can't be opened, the window that asked gets `EngineEvent::Error`.

Code that doesn't name a backend can give `open_window` a `pushrod::window::WindowOptions`, which has the same fields as `WindowSettings`.

## Updating another window

A callback changes only its own window's widgets. To update another one, change the shared state and post a [custom event](../events/custom-events.md) to it. Its callback then updates its own widgets:

```rust checked
use pushrod::event::EventTarget;
use pushrod::prelude::*;
use pushrod_widgets::prelude::*;

/// Posted to every window when the count changed.
struct CountChanged;

pub fn connect(main: &mut Engine<u32>, add: WidgetId, palette: &mut Engine<u32>, label: WidgetId) {
    main.on_click(add, |count, ui| {
        *count += 1;

        for window in ui.app().windows() {
            window
                .sender()
                .post(EventTarget::ApplicationOnly, CountChanged);
        }
    });

    palette.on_custom::<CountChanged, _>(move |count, ui, _source, _payload| {
        if let Some(text) = ui.get_mut::<Text>(label) {
            text.set_text(format!("{count} items"));
        }
    });
}
```

## Closing windows

Closing a window asks only that window's `on_close_request` callbacks, and one `CloseDecision::Stay` keeps it open. See [Application lifecycle](./application-lifecycle.md#close-requests).

The application ends when its last window closes. To keep it running with no window, call `app.set_quit_on_last_window_closed(false)`; it then ends with `ui.quit()`, or when the user quits it. A [tray icon](../guides/tray-and-notifications.md) lets the user reach it meanwhile.

Quitting the whole application (**Cmd+Q** on macOS) asks every window, the newest first. The windows that answer `Close` close, and the application keeps running if one stays.

Each window reports its own opening and closing with `EngineEvent::WindowOpened` and `EngineEvent::WindowClosed`. Events carry no window ID: a callback knows its window from `ui.window()`.

## Dialogs in their own window

Give a window a parent to make it a dialog:

```rust checked
use pushrod::prelude::*;
use pushrod_sdl2::WindowSettings;

pub fn ask(engine: &mut Engine<()>, button: WidgetId, dialog: fn() -> Engine<()>) {
    engine.on_click(button, move |_, ui| {
        let settings = WindowSettings::new("Clear", size(280, 110)).with_parent(ui.window());

        ui.app().open_window(dialog(), settings);
    });
}
```

While the dialog is open:

- The parent is inert: it takes no pointer, key, or text input, and the user can't close it. It still draws and resizes.
- The dialog stays above the parent. Pressing or activating the parent brings the dialog forward.
- Other windows keep working.

A dialog closes with its parent. For a dialog drawn inside the window, use `ui.open_modal` instead; see [Modal dialogs](../forms/modal-dialogs.md).

## The event-loop style

`app.next_event()` waits for the next event of any window and returns it with the window's ID. Reach the window's widgets with `app.engine(id)`. Callbacks you registered run first.

```rust checked
use pushrod::event::EngineEvent;
use pushrod::prelude::*;
use pushrod_sdl2::{Application, WindowSettings};

pub fn print_events() -> Result<(), Error> {
    let mut app = Application::new(())?;

    for title in ["First", "Second"] {
        let engine = Engine::new(size(300, 200), 60);

        app.open_window(engine, WindowSettings::new(title, size(300, 200)))?;
    }

    while let Some((window, event)) = app.next_event() {
        if matches!(event, Event::Engine(EngineEvent::WindowClosed)) {
            println!("window {window} closed");
        }
    }

    Ok(())
}
```

`pushrod_sdl2::event_loop` with `engine.next_event` stays the form for one window. It has no `Application`, so `ui.app()` can't open windows there.

## The locale is shared

The locale and Pushrod's replaced strings belong to the application, not to a window. `set_locale` or `set_string` in one window relabels and repaints every window, and each emits its own `LocaleChanged` or `StringChanged`. The [file chooser style](../widgets/file-chooser.md#native-chooser-on-windows-and-macos) is shared too. Everything else (drawing mode, text scale, layout direction, undo history, [state file](../guides/remembering-state.md)) is set for each window.

## Testing

`pushrod::window::headless::HeadlessWindows` opens pretend windows. Give it to a `WindowSet`, which is the loop behind `Application`, queue input on each window's backend, and run a pass at a time:

```rust checked
use pushrod::prelude::*;
use pushrod::window::headless::HeadlessWindows;
use pushrod::window::{WindowOptions, WindowSet};

pub fn closes_one_window() {
    let mut windows = WindowSet::new(HeadlessWindows::new(), ());
    let ids = ["First", "Second"].map(|title| {
        let options = WindowOptions::new(title, size(100, 100));

        windows
            .open_window(Engine::new(size(100, 100), 60), options)
            .unwrap()
    });

    windows
        .backend(ids[0])
        .unwrap()
        .push_event(InputEvent::Quit);

    assert!(windows.step(), "the second window is still open");
    assert_eq!(windows.windows().len(), 1);
}
```

## Limits

- Each window waits for the display when it draws, so animating several windows at once lowers the frame rate of each.
- On macOS and Windows, the other windows pause while the user drags a window's edge.

## Example

`cargo run -p pushrod-sdl2 --example multiple_windows` has a main window, a palette that shows the same count, and a dialog in its own window. Add `-- --loop` for the event-loop style.
