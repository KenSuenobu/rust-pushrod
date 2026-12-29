---
sidebar_position: 13.5
title: Spinner
description: A small, display-only busy indicator for waits of unknown length, for use next to a label or inside a button.
---

# Spinner

`Spinner` (module `pushrod_widgets::spinner`): a small, display-only busy indicator. It is a ring of twelve segments with one dark segment, trailed by lighter ones, that runs around the ring. It is square and small enough to sit next to a label or inside a button, where a [progress bar](./progress-bar.md) doesn't fit.

![A Spinner tile: a running spinner next to "Connecting...", a stopped spinner that hides itself, a stopped spinner that keeps its still ring, and the static hourglass of outline mode](/img/screenshots/spinner.png)

## Creating it

```rust checked title="src/connect.rs"
use pushrod_widgets::spinner::Spinner;

/// A fictional connection screen: a running spinner that disappears when it is stopped.
pub fn connecting_spinner() -> Spinner {
    Spinner::new().at(20, 20).size(16).running(true).hide_when_stopped(true)
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Spinner::new()` | none | none | A stopped spinner, 16 pixels square. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(side)` | `u32` | `16` | Width and height in pixels. |
| `running(bool)` | `bool` | `false` | Starts running. |
| `hide_when_stopped(bool)` | `bool` | `false` | Draws nothing while stopped. |

## Methods

| Method | Does |
|---|---|
| `start()` / `stop()` | Run or stop it. Invalidates the spinner and emits nothing. |
| `set_running(bool)` / `is_running()` | The same, by value; whether it runs. |
| `set_hide_when_stopped(bool)` / `hides_when_stopped()` | Whether a stopped spinner draws nothing instead of its still ring. |
| `set_outline_mode(bool)` / `is_outline_mode()` | Outline mode of its own (`true`), or follow the engine's drawing mode (`false`); see below. |
| `is_animating()` | `true` while it is running, visible, and not drawn in outline mode (its own or the engine's). |

## Starting the animation

The ring is moved by the core's animation ticks, so it needs no timer. A widget cannot start its own animation, so after you add a running spinner, call `start()`, or show a hidden spinner, ask for the first tick; the spinner then keeps asking by itself until it stops animating:

```rust checked title="src/start.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::spinner::Spinner;

/// Adds a running spinner and starts its animation.
pub fn add_spinner() -> Engine<()> {
    let mut engine: Engine<()> = Engine::new(size(300, 100), 30);
    let id = engine.add_widget(Spinner::new().at(20, 20).running(true));

    engine.widgets().request_animation(id);
    engine
}
```

Inside event handling, call `ctx.request_animation()` instead.

## Events and callbacks

None. The spinner is display only: it takes no input and emits no events, and the animation fires no callbacks. Control it with `start()` and `stop()`.

## How it is drawn

```mermaid
stateDiagram-v2
    [*] --> Stopped
    Stopped --> Turning: start(), live mode
    Turning --> Stopped: stop()
    Turning --> Hourglass: outline mode (its own or the engine's)
    Hourglass --> Turning: live mode
    Stopped --> Hourglass: outline mode, unless hidden when stopped
```

## Notes

- The dark segment goes once around the ring in 1.2 seconds (`REVOLUTION`).
- It asks for ticks **only** while it is running, not hidden, and drawn live. A stopped, hidden, or outline-mode spinner asks for none, so an idle application stays idle.
- A stopped spinner draws its still, faint ring, or nothing at all with `hide_when_stopped(true)`; the widget keeps its place, so nothing around it moves.
- In **outline mode** a running spinner is drawn as a static black hourglass instead of animating, and asks for no ticks. Every spinner follows the engine's [drawing mode](../platforms/drawing-modes.md) (`engine.set_drawing_mode(DrawingMode::Outline)`, or `Auto` on slow hardware); `set_outline_mode(true)` gives one spinner outline mode of its own. When the engine goes back to live, a running spinner turns again by itself: it listens for the `DrawingModeChanged` [engine event](../events/engine-events.md).
- Colors set with `set_style` override the background and the dark segment (`foreground`).
- Screen readers announce it as a progress indicator with no value.

## Design credits

Inspired by: Busy spinners on the Mac, in Qt and GTK, and the indeterminate HTML progress element. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
