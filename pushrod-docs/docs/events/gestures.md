---
sidebar_position: 9
title: Gestures
description: Pinch, rotate, and two-finger pan on touch screens and trackpads, smooth trackpad scrolling, and kinetic scrolling that coasts after a flick.
---

# Gestures

Pushrod understands touch screens and trackpads as well as mice. It recognizes gestures itself, so they behave the same on Linux, macOS, and Windows:

- **Pinch, rotate, and pan** with two fingers, and **long press** and **swipe** with one finger on a touch screen, reported by a `GestureController` any widget can attach.
- **Smooth scrolling:** a trackpad scrolls by fractions of a line, not whole notches.
- **Kinetic scrolling:** after a flick the content keeps moving and slows down. `Container`, `ListView`, and `TableView` do it already; it stops while motion is reduced.
- **Touch scrolling:** one finger dragged on a scrollable area scrolls it instead of selecting. A tap is still a click.
- **Recording and replay:** touch and wheel input is recorded with its timing, saved as text, and replayed into an engine with no window, so a gesture is tested headless.

Try them on the **Gestures** page of the [Showcase](../guides/showcase.md).

## How touches reach a widget

A backend delivers each finger as `InputEvent::Touch { finger, phase, position, device }`, where `phase` is `Down`, `Moved`, `Up`, or `Cancelled`, and `device` is `TouchDevice::Direct` (a touch screen) or `TouchDevice::Indirect` (a trackpad). The engine sends it to widgets as `Event::Touch`:

- Every finger of one touch goes to the widget under the **first** finger (on a trackpad, the widget under the pointer), until the last finger lifts.
- Touches **bubble**, like the wheel, so a scrolling container sees touches over its children.
- A widget receives them only with `EventMask::TOUCH` in its mask. A `GestureController` adds it.

On a touch screen the engine also decides, once per touch, what the touch is, and emits [`EngineEvent::TouchRecognized`](./engine-events.md):

```mermaid
flowchart LR
    D["Finger down"] --> M{"Moves more than<br/>8 pixels?"}
    M -- "yes" --> Drag["Drag: touches only<br/>(a list scrolls)"]
    M -- "no, and lifts" --> Tap["Tap: touches,<br/>then a left click"]
    D --> S["Second finger down"] --> Multi["MultiFinger:<br/>pinch, rotate, pan"]
```

So a tap on a button clicks it, a tap on a list row selects it, and a finger dragged over the same list scrolls it without selecting anything. Trackpad touches are never turned into clicks: the system already moves the pointer and sends wheel events for those.

The wheel carries both whole steps and fractions: `Event::Scrolled { delta, precise, .. }`. `delta` is in whole notches, as before; `precise` keeps the trackpad's fractions. Build wheel input for a test with `InputEvent::wheel(point(0, -1))` or `InputEvent::precise_wheel(vector(0.0, -0.25))`.

## Recognizing gestures

Attach a `GestureController` and read the results in `on_controller_event`, like any [input controller](./reusable-input-controllers.md). Each report is the change since the previous one:

| Result | When | Fields |
|---|---|---|
| `Pinch` | Two fingers move apart or together | `scale`: above `1.0` spreads (zoom in), below pinches (zoom out); `center`: the midpoint, in window coordinates |
| `Rotate` | Two fingers turn around each other | `angle`: radians, clockwise on screen |
| `Pan` | Two fingers move together | `delta`: how far the midpoint moved, in pixels |
| `LongPress` | One finger on a touch screen held still (default 500 ms, `with_long_press_delay` changes it) | `position` |
| `Swipe` | One finger on a touch screen moves quickly and lifts | `direction` (`Left`, `Right`, `Up`, `Down`), `velocity` in pixels per second |

Once a second finger touches, the touch is a two-finger gesture until every finger lifts: no long press or swipe follows. The controller needs `Event::Tick` while a finger is on a touch screen (to time the long press and the swipe), and asks for it on its own.

To zoom around the pinch center, scale the distance from the center to whatever is drawn:

```rust checked title="src/zoomable.rs"
use pushrod::controllers::ControllerEvent;
use pushrod::event::{EventCtx, Propagation};
use pushrod::geometry::{Point, Size, Vector, vector};
use pushrod::input::gestures::GestureController;
use pushrod::paint::{self, Painter};
use pushrod::widget::{Invalidation, Widget, WidgetCore};

/// A picture that zooms around the pinch center and pans with two fingers.
pub struct Zoomable {
    core: WidgetCore,
    zoom: f32,
    /// Where the picture's center is, in the widget's own coordinates.
    center: Vector,
}

impl Zoomable {
    pub fn new(origin: Point, size: Size) -> Self {
        let mut core = WidgetCore::new(origin, size);

        core.add_controller(GestureController::new());

        Self {
            core,
            zoom: 1.0,
            center: vector(size.w as f32 / 2.0, size.h as f32 / 2.0),
        }
    }
}

impl Widget for Zoomable {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        paint::fill(p, self.get_color());
        // ... draw the picture at `self.center`, `self.zoom` times its size.
    }

    fn on_controller_event(&mut self, event: &ControllerEvent, ctx: &mut EventCtx) -> Propagation {
        let origin = ctx.origin();

        match event {
            ControllerEvent::Pinch { scale, center } => {
                // The pinch center in the widget's own coordinates stays still.
                let around = vector((center.x - origin.x) as f32, (center.y - origin.y) as f32);
                let zoom = (self.zoom * scale).clamp(0.5, 8.0);

                self.center = around + (self.center - around) * (zoom / self.zoom);
                self.zoom = zoom;
            }
            ControllerEvent::Pan { delta } => self.center += *delta,
            _ => return Propagation::Continue,
        }

        self.invalidate(Invalidation::Paint);
        Propagation::Stop
    }
}
```

An image viewer, a canvas, a map, or a chart does the same.

## Smooth and kinetic scrolling

`Container`, `ListView`, and `TableView` scroll smoothly and coast with no code of your own:

- A trackpad's fractions are kept until they add up to a pixel (a container) or a row (a list or table).
- When a stream of trackpad scrolling stops, or a finger lifts while moving, the content coasts and slows down. One notch of a mouse wheel never coasts.
- A new scroll, a key, or `scroll_to` stops coasting at once, and so does reaching the end of the content.

`KineticSettings` sets how it coasts. `deceleration` is how quickly it slows: each second the speed is multiplied by `e^-deceleration`, so the default, `4.0`, coasts for a little under a second, and larger values stop sooner. `KineticSettings::disabled()` turns coasting off while keeping smooth scrolling.

```rust checked title="src/coasting.rs"
use pushrod::input::gestures::KineticSettings;
use pushrod_widgets::list_view::{ListView, VecModel};

/// A list that stops quickly after a flick.
pub fn quick_list() -> ListView {
    ListView::new(VecModel::new((1..=500).map(|n| format!("Row {n}"))))
        .size(200, 300)
        .kinetic(KineticSettings::new().with_deceleration(10.0))
}
```

A widget of your own gets the same behavior from a `KineticScroller`: feed it every scroll you apply (`scrolled`), every touch (`touch` returns how far one finger dragged), and every tick (`tick` returns how far to coast this frame), and ask for the next tick while `is_active()`.

### Reduced motion

Some people are bothered by movement on screen. Turn on reduced motion and nothing coasts: a flick stops where the fingers left it.

```rust checked title="src/motion.rs"
use pushrod::engine::Engine;

/// Follows the application's own "Reduce motion" setting.
pub fn apply_motion_setting(engine: &mut Engine, reduce: bool) {
    engine.set_reduced_motion(reduce);
}
```

`Ui::set_reduced_motion` does the same from a callback. The engine emits `EngineEvent::ReducedMotionChanged` when the setting changes, and widgets read it with `EventCtx::reduced_motion()`.

## Testing gestures headless

`GestureRecording` holds touch, wheel, and pointer input with its timing. Record a real session (`record` and `wait`), or script one:

| Script | What it does |
|---|---|
| `GestureRecording::pinch(center, from, to, steps, frame)` | Two fingers on a horizontal line through `center` move from `from` to `to` pixels apart |
| `GestureRecording::flick(start, distance, steps, frame)` | One finger touches `start`, moves by `distance`, and lifts while moving |
| `GestureRecording::trackpad_flick(position, step, count, frame)` | The pointer moves to `position`, then the wheel scrolls by `step` (with fractions) once per frame |

`replay` dispatches each event into an engine and advances its clock for each wait, so ticks reach the gesture controllers and coasting widgets. It returns the time the recording ended, to keep advancing from:

```rust checked title="tests/pinch.rs"
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod::input::gestures::GestureRecording;
use std::time::{Duration, Instant};

/// Pinches the middle of a window, then lets anything coasting come to rest.
pub fn pinch_the_middle(engine: &mut Engine) {
    let frame = Duration::from_millis(16);
    let pinch = GestureRecording::pinch(point(200, 150), 40, 160, 8, frame);
    let end = pinch.replay(engine, &mut (), Instant::now());

    for n in 1..=60 {
        engine.advance(end + frame * n, &mut ());
    }
}

/// A recording survives being saved as text.
pub fn round_trip() -> bool {
    let flick = GestureRecording::flick(point(100, 200), point(0, -120), 6, Duration::from_millis(16));

    GestureRecording::parse(&flick.to_text()).ok() == Some(flick)
}

/// The window the gestures are replayed into.
pub fn window() -> Engine {
    Engine::new(size(400, 300), 60)
}
```

`to_text` saves a recording, one step per line, and `parse` reads it back:

```text
# pushrod gesture recording 1
move 100 120
wheel 0 -1 0 -1.25
touch 1 down 100 120 direct
wait 16
touch 1 up 100 120 direct
```

## Backends

`pushrod-sdl2` turns `SDL2` finger events into `InputEvent::Touch`: on a touch screen the finger's position is placed in the window; on a trackpad, around the pointer, so a pinch's center is near the pointer. It keeps the wheel's fractional distance (`SDL2` 2.0.18 and later). While touches are delivered, it drops the mouse events `SDL2` makes up from a touch screen, because the engine makes its own clicks from taps. Leaving `EventMask::TOUCH` out of the run loop's mask turns finger events off in `SDL2` itself, and taps arrive as `SDL2`'s own mouse clicks again.

## See also

- [Reusable input controllers](./reusable-input-controllers.md)
- [Engine events](./engine-events.md)
- [Event masks](../concepts/event-masks-for-the-run-loop-and-for-widgets.md)
- The **Gestures** page of the [Showcase](../guides/showcase.md)
