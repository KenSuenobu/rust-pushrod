# Spec: the application and its windows

Pushrod 1.0 drove one window; applications with several windows arrived in 1.0.43
([#82](https://github.com/KenSuenobu/rust-pushrod/issues/82)), in the shape this page fixed for
1.0, so a 1.0 application works unchanged. The single-window start-up is the one-window case of
the same model.

Words such as **must** and **may** are meant literally. The guarantees are checked by
`tests/conformance/windows.rs`.

## The model

- **One engine per window.** Each operating-system window has its own `Engine<S>`: its own
  widget tree, widget IDs, focus, modal dialogs, timers, title, event mask, actions, undo stack,
  `Sender`, and state file. The one exception is the locale and the replaced built-in strings:
  they belong to the UI thread, so every window shares them. Opening a window **must not** reset
  them, and a change **must** reach every window.
- **One backend per window.** Each window has its own `Backend`. A backend crate that needs one
  shared system context (SDL has one per process) keeps it inside the crate; the `Backend` trait
  only gained `raise_window`, which does nothing by default.
- **One application state.** The application state `S` is shared: every window's `Engine<S>`
  takes the same type, and the application passes the same `&mut S` to whichever window an event
  belongs to.
- **The application owns the windows**. An `Application<S>` in the backend crate
  (`pushrod_sdl2::Application`) owns the system context, the state, and the windows, keyed by a
  `WindowId` (in `pushrod::window`). It routes each system event to the window it belongs to and
  runs every window in one loop. The loop itself is in the core (`pushrod::window::WindowSet`); a
  backend crate supplies a `WindowSystem`, which opens windows and sorts the system's events by
  window.
- **A window's ID is its engine's**. `Engine::new` gives each engine a `WindowId` that is unique in
  the process and never reused; `Engine::window_id` returns it before the window opens.

```mermaid
flowchart TB
    App["Application&lt;S&gt;<br/>system context, state S"]
    App --> W1["Window 1<br/>Engine&lt;S&gt; + Backend"]
    App --> W2["Window 2<br/>Engine&lt;S&gt; + Backend"]
    W1 --> T1[Widget tree 1]
    W2 --> T2[Widget tree 2]
    Sys[System events] -->|"routed by window"| App
```

## The single-window case

The 1.0 start-up keeps working unchanged:

```rust
let engine: Engine<Inventory> = Engine::new(size(640, 480), 60);
// ... add widgets and callbacks ...
let state = pushrod_sdl2::run(engine, WindowSettings::new("Inventory", size(640, 480)), state)?;
```

- `pushrod_sdl2::run(engine, settings, state)` is an application with one window: it returns
  the state when that window closes. It is a short form of creating an `Application` with that one
  window and running it, so its callbacks may open more windows; it then returns when the last
  one closes.
- `pushrod_sdl2::event_loop(&mut engine, settings)` with `Engine::next_event` keeps working for
  one window. The multi-window event-loop style is `Application::next_event`.
- `Engine::run(&mut backend, state)` stays the one-window loop for any backend.

## How events reach a window

- The application reads system events, finds the window each belongs to, and passes it to that
  window's engine. Events with no window (a timer, a wake from another thread) go to the
  engine that owns the timer or the `Sender`.
- A quit request for the whole application names no window. The application passes
  `InputEvent::Quit` to every window in turn: each asks its own close-request callbacks, and a
  window that answers `Stay` stays open. The newest window is asked first, so a dialog is asked
  before its parent, and a dialog that stays keeps its parent open without asking it.
- **Events carry no window ID.** `Event`, `InputEvent`, and `EngineEvent` are about the engine
  that receives them, so `Event::WindowResized { size }`, `Event::WindowFocusChanged { focused }`,
  and `Event::CloseRequested` keep their fields in 1.x. A callback learns its window from its
  `Ui`, not from the event.
- In the event-loop style, the application's `next_event` returns the window with the event:
  `Option<(WindowId, Event)>`.
- Opening and closing a window are engine events: `EngineEvent::WindowOpened` and
  `EngineEvent::WindowClosed`. `EngineEvent` and `EngineEventKind` are already
  `#[non_exhaustive]`.

## Callbacks and shared state

- Every callback receives `&mut S`, the application's one state, and a `Ui` for its own
  window. Two engines with the same `S` **must** be able to run on the same state value, each
  seeing the other's changes.
- `ui.window()` returns the callback's `WindowId`, and `ui.app()` opens, finds, and closes other
  windows (`open_window`, `window`, `windows`, `close_window`). `open_window` takes the new
  window's engine and its settings, and returns its `WindowId`. A window opened from a callback
  appears after the callback returns, so no callback ever holds two engines at once. If it can't
  be opened, the window that asked gets `EngineEvent::Error`.
- An engine that runs without an application (`Engine::run`, `Engine::event_loop`, or
  `Engine::dispatch`) **must not** lose a request silently: `open_window` emits
  `EngineEvent::Error` there.
- A `Sender` **must** post to the engine it came from. Code on another thread that wants a
  different window takes that window's `Sender`.

## Lifecycle

- **Close requests are per window.** Closing a window **must** ask only that window's
  `on_close_request` callbacks. One `CloseDecision::Stay` keeps the window open and emits
  `CloseVetoed`; when every callback answers `Close`, that window closes. Without such a
  callback, the window closes at once. `App::close_window` asks in the same way.
- **The application ends when its last window closes**, unless the application says otherwise
  with `Application::set_quit_on_last_window_closed(false)`, for a program that keeps
  running with no window, such as one with a tray icon.
- **The tray icon has an engine but no window.** It shares the application state, its timers and
  `Sender` work while no window is open, and it is not listed among the windows. It **must not**
  keep the application running by itself: when the rule above ends the application, the icon's
  engine ends with it.
- **`Ui::shutdown` closes the callback's window; `Ui::quit` ends the application.** With one
  window they do the same thing. With several, `shutdown` closes one window, after which the
  rule above applies, and `quit` closes every window at once, bypassing every close-request
  callback.
- `on_start` runs once per engine, before that window's first frame, and `EngineEvent::Started`
  is per window.
- `CloseDecision` is `#[non_exhaustive]`, so a later decision (such as hiding a tool window
  instead of closing it) can be added.

```mermaid
sequenceDiagram
    participant U as User
    participant A as Application
    participant E as Window's Engine
    U->>A: closes window 2
    A->>E: CloseRequested
    E->>E: on_close_request callbacks
    alt any answers Stay
        E-->>A: stays open (CloseVetoed)
    else all answer Close
        E-->>A: stopped
        A->>E: emit WindowClosed
        A->>A: drop window 2
        A->>A: no windows left? end run and return S
    end
```

## Modal dialogs

- A modal dialog belongs to one parent window. `Ui::open_modal` opens it in the callback's own
  window: widgets outside the dialog in that window are inert, and other windows **must not** be
  affected (see [forms.md](forms.md)).
- A dialog in its own operating-system window is opened with a parent: while it is open,
  the parent window is inert and the dialog stays above it. Other windows keep working. The user
  can't close the parent before the dialog; when the parent closes another way, its dialogs
  **must** close first.

## Saved window state

`Engine::set_state_file` is per engine, so each window remembers its own placement and widget
state in its own file. `SavedState::window()` is the placement of the engine's own window.

## 1.0 API review

Each public item that multiple windows touch, and what 1.0 does about it. The API freeze review
([#485](https://github.com/KenSuenobu/rust-pushrod/issues/485)) takes this table as its
multi-window entry.

| Item | Needs to change for multiple windows? | 1.0 action |
|---|---|---|
| `pushrod_sdl2::run`, `pushrod_sdl2::event_loop` | No: they are the one-window case | None |
| `pushrod_sdl2::WindowSettings` | Gained `parent` | Already `#[non_exhaustive]` |
| `Engine<S>`, `Engine::run`, `Engine::next_event`, `EventLoop` | No: one engine per window | None |
| Callback types (`EventCallback<S>`, `EngineEventCallback<S>`) | No: they take `&mut S` and `&mut Ui<S>` | None |
| `Ui` | Gained `window()` and `app()`; fields are private | None (methods are additions) |
| `Ui::shutdown`, `Ui::quit` | Meaning differs once there are several windows | Documented: `shutdown` closes the window, `quit` ends the application |
| `CloseDecision` | May gain a decision | Made `#[non_exhaustive]` |
| `Event`, `InputEvent` | No: events carry no window ID | None (already `#[non_exhaustive]`) |
| `EngineEvent`, `EngineEventKind` | Gained `WindowOpened` and `WindowClosed` | Already `#[non_exhaustive]` |
| `Error` | Gained `UnknownWindow` | Already `#[non_exhaustive]` |
| `Backend` | Gained `raise_window`, with a default that does nothing; one backend per window | None |
| `Sender` | No: posts to its own engine | None |
| `SavedState`, `WindowPlacement` | No: one state file per window | None |
| `Engine::set_locale`, `Engine::set_string`, `Ui::set_locale`, `Ui::set_string` | Locale and replaced strings are per UI thread, shared by every window; `Engine::new` resets them | None in 1.0; since #82, engines created while an application exists leave them alone, and a change reaches every window |

Conformance: `tests/conformance/windows.rs`.
