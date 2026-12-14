---
sidebar_position: 9
title: Errors and panics
---

# Errors and panics

Pushrod reports problems it expects, such as an unknown widget ID or a missing font, as an [`Error`](https://docs.rs/pushrod/latest/pushrod/error/enum.Error.html). A few methods panic instead, when the caller broke a rule that the code can check ahead of time. This page is the policy for both, and for panics that start in your own code.

## The policy

1. **A panic in your callback comes out of `run`.** Your code runs inside Pushrod callbacks: `on_click`, `on_text_change`, `on_event`, `on_close_request`, `on_timer`, `on_idle`, `on_engine_event`, and the rest. If one panics, the panic unwinds through Pushrod's frames and out of `Engine::run` (or `Engine::next_event`) as an ordinary Rust panic. You can catch it there with `std::panic::catch_unwind`, or let it end the program.
2. **No panic crosses a C or Objective-C frame.** Unwinding out of an `extern "C"` function is undefined behavior, and since Rust 1.81 it aborts the process. Pushrod makes sure your code never runs inside such a frame (see [the audit](#where-your-code-meets-c)).
3. **State after a caught panic is not guaranteed.** If you catch a panic from `run`, treat the engine, its widgets, and your application state as unusable: drop them and start again. Pushrod does not roll back a half-finished dispatch.
4. **Pushrod methods that panic have a `try_` version.** Each one is listed [below](#methods-that-panic), and its `# Panics` section links to the version that returns an `Error`. Use the `try_` version when the input comes from outside your program, such as a name read from a file.

```mermaid
flowchart LR
    A[Your callback panics] --> B[Pushrod's Rust frames]
    B --> C{C or Objective-C frame?}
    C -- "never: caught and held" --> D[Back in Rust]
    D --> E[The panic resumes]
    B --> E
    E --> F[Engine::run returns the panic to you]
```

## Methods that panic

| Method | Panics when | Version that returns an `Error` |
|---|---|---|
| `WidgetCache::add_child` | The cache is not empty and `parent` does not exist | `WidgetCache::try_add_child` |
| `Engine::add_child_widget` | `parent` does not exist | `Engine::try_add_child_widget` |
| `PartsBuilder::add` | The composite already has a part with this name | `PartsBuilder::try_add` |
| `PartsBuilder::add_boxed` | The composite already has a part with this name | `PartsBuilder::try_add_boxed` |

The `try_` versions return `Error::UnknownWidget` for an unknown parent and `Error::Composite` for a repeated part name.

The `clippy::missing_panics_doc` lint stays on in every Pushrod crate, so a public method that can panic must say so in a `# Panics` section.

```rust
use pushrod::composite::PartsBuilder;
use pushrod::error::Error;
use pushrod::widget::Widget;

fn add_pad(parts: &mut PartsBuilder, pad: impl Widget) -> Result<(), Error> {
    // A repeated name is an error here, not a panic.
    parts.try_add("pad", pad)?;
    Ok(())
}
```

## Where your code meets C

Every place in `pushrod-sdl2` where C or Objective-C can call back into Rust, and how it is protected:

| Site | Runs application code? | Protection |
|---|---|---|
| Objective-C message sends in `drawable.rs` (macOS) | No. They only ask views to keep their contents at natural size, and call no application code. | Nothing to catch. |
| `SDL_AddEventWatch` live-resize watch in `backend.rs` | Yes. While the user drags a window edge, SDL calls the watch from inside its own loop, and the watch runs your callbacks so the window redraws as it resizes. | The watch wraps your callbacks in `catch_unwind`, keeps the panic, and ignores further resizes. `poll_events_live` calls `resume_unwind` once SDL has returned control to Rust. |
| SDL hints, timers, and other C callbacks | None are registered. Pushrod's timers (`Engine::on_timer`) are ordinary Rust, run by the engine loop. | Nothing to catch. |
| The wake-up event (`Wake`) | No. It is a custom SDL event the run loop reads. | Nothing to catch. |

The tests are in `tests/panic_boundaries.rs`, which panics in each kind of callback and checks that the panic reaches the caller of `run`, and in `pushrod-sdl2/src/backend.rs`, which checks the live-resize watch keeps the panic instead of unwinding.
