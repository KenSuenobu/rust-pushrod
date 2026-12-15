---
sidebar_position: 12
title: Animation
description: Move and resize widgets smoothly over time with easing, cancel an animation where it is, and turn motion off for people who prefer it.
---

# Animation

A drawer that snaps open is hard to follow: one frame it is closed, the next the work area has jumped. Pushrod can **slide** it instead. An animation changes one numeric property of a widget (its position, its size, or any `Int` or `Float` property it lists) from its current value to a target, over a short time, along an easing curve.

Pushrod's [design philosophy](../design-philosophy.md) keeps animation small:

- **Position and size only.** There are no fades, because translucency is not allowed.
- **Short.** Pushrod's own animations take `DEFAULT_DURATION`, 180 milliseconds.
- **Off on request.** With reduced motion on, every animation finishes at once.

## Starting an animation

From a callback, call `ui.animate(id, property, to, duration, easing)`; from setup code, `engine.animate(..)`. Both return an `AnimationId`.

```rust checked title="src/main.rs"
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::root_widget::RootWidget;

fn main() {
    let mut engine: Engine = Engine::new(size(400, 300), 60);
    let panel = engine.add_widget(RootWidget::new(size(100, 200)));

    // Slide the panel 200 pixels to the right, starting fast and slowing down.
    let slide = engine
        .animate(panel, "x", 200.0, DEFAULT_DURATION, Easing::EaseOut)
        .unwrap();

    // Changed our mind: stop where it is.
    engine.cancel_animation(slide);
}
```

- **The property** is any `Int` or `Float` property the widget lists ([property introspection](../forms/property-introspection.md)): `x`, `y`, `width` and `height` for every widget, and a widget's own numeric properties. `Int` values are rounded to whole pixels each frame. A missing property, a property that isn't a number, or a target that isn't a finite number returns `Error::Property`; an unknown widget returns `Error::UnknownWidget`.
- **Each frame** sets the property through `set_property`, which invalidates **only the animated widget**. Its parent and siblings are repainted only where it uncovers them.
- **The first frame starts the clock**, so the time spent before that frame (waiting for input, say) does not count.
- **One animation per property.** Starting a new animation of the same property of the same widget cancels the running one, and the new one starts from wherever the old one had reached. Toggling a drawer twice quickly turns it back smoothly.
- **The loop wakes up** while an animation runs, and **sleeps again** once none is running.

## Easing

| `Easing` | Curve | Use it for |
|---|---|---|
| `Linear` | The same speed throughout | Progress that should look even |
| `EaseIn` | Slow start, fast finish | Something leaving |
| `EaseOut` (default) | Fast start, slow finish | Something opening or arriving |
| `EaseInOut` | Slow start and finish | Moving from one place to another |

The curves are cubic. `Easing::apply(t)` maps a linear progress `t` (0.0 to 1.0) to the eased one, if you need the same curve elsewhere.

## Cancelling

`ui.cancel_animation(id)` (or `engine.cancel_animation(id)`) stops an animation **at its current value**: the property keeps what the last frame gave it. It returns `true` if the animation was still running. An animation whose widget is removed stops too, on the next frame.

```mermaid
stateDiagram-v2
    [*] --> Running: animate (AnimationStarted)
    Running --> Running: each frame sets the property
    Running --> [*]: target reached (AnimationFinished, cancelled false)
    Running --> [*]: cancelled, replaced, or widget removed (AnimationFinished, cancelled true)
```

## Reduced motion

Some people find motion distracting or uncomfortable. `engine.set_reduced_motion(true)` (or `ui.set_reduced_motion(true)` from a callback, such as a settings check box) makes **every animation finish at once**: the property jumps to its target, and `AnimationStarted` and `AnimationFinished` are still sent, so code that waits for the end keeps working. Turning it on also finishes the animations already running. `reduced_motion()` reads the setting back. It is the same setting that stops [scrolling from coasting](../events/gestures.md#reduced-motion), and a change emits `ReducedMotionChanged`. When the operating system asks for reduced motion, the engine turns it on for you, unless the application opts out; see [System preferences](../guides/system-preferences.md).

```rust checked title="src/main.rs"
use pushrod::animation::{DEFAULT_DURATION, Easing};
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::root_widget::RootWidget;

fn main() {
    let mut engine: Engine = Engine::new(size(400, 300), 60);
    let panel = engine.add_widget(RootWidget::new(size(100, 200)));

    engine.set_reduced_motion(true);
    engine
        .animate(panel, "width", 240.0, DEFAULT_DURATION, Easing::EaseOut)
        .unwrap();

    // Already there: no frame needed.
    assert_eq!(engine.widgets().get(panel).unwrap().get_size().w, 240);
}
```

## Animating from inside a widget

A widget asks for an animation with `ctx.animate(id, property, to, duration, easing)` while it handles an event. The animation starts when the event handling ends; a request that can't be honoured is logged and dropped. This is how Pushrod's own widgets animate:

| Widget | What slides | Property |
|---|---|---|
| [Drawer](../extra-widgets/drawer.md) | The pane opens and closes | `shown_width` |
| [Expander](../widgets/expander.md) | The section grows and shrinks | `height` |

Both report their new state at once (`is_collapsed`, `is_expanded`, and `Toggled`), keep their content visible until a closing pane has slid all the way, and never animate when changed by code (`set_collapsed`, `set_expanded`, restoring saved state).

## Engine events

| Event | Fires when |
|---|---|
| `AnimationStarted { animation, id, property }` | An animation started. |
| `AnimationFinished { animation, id, property, cancelled }` | It reached its target (`cancelled: false`), or was cancelled, replaced, or lost its widget (`cancelled: true`). Also sent with reduced motion on. |

A frame does not send `PropertyChanged` for each step; listen for `AnimationFinished` to act when the motion ends. See [Engine events](../events/engine-events.md).

## Testing without waiting

`engine.advance(now, &mut state)` moves the animations to a time you choose, as the run loop does each frame. The first `advance` starts the clock:

```rust checked title="tests/slide.rs"
use pushrod::animation::Easing;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::root_widget::RootWidget;
use std::time::{Duration, Instant};

fn main() {
    let mut engine: Engine = Engine::new(size(400, 300), 60);
    let panel = engine.add_widget(RootWidget::new(size(100, 200)));
    let start = Instant::now();

    engine
        .animate(panel, "x", 100.0, Duration::from_millis(100), Easing::Linear)
        .unwrap();
    engine.advance(start, &mut ());
    engine.advance(start + Duration::from_millis(50), &mut ());

    assert_eq!(engine.widgets().get(panel).unwrap().get_origin().x, 50);
}
```

See also [Timers and idle callbacks](timers-and-idle-callbacks.md), for widgets that change a little every frame with `Tick`.
