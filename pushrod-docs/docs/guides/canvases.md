---
sidebar_position: 14
title: "Canvases: SDL, egui and 3D"
description: Draw with the SDL renderer inside a widget, on demand or on every frame, with focus and input like any widget.
---

# Canvases: SDL, egui and 3D

A widget normally draws through Pushrod's backend-neutral `Painter`. A **canvas** is a widget that lets other drawing code into a Pushrod window instead: existing SDL drawing code, or a library that draws with the SDL renderer. The canvases live in the backend crates, so the core and the widget libraries never name SDL.

| Canvas | Crate | Status |
|---|---|---|
| `SdlCanvas` | `pushrod-sdl2` and `pushrod-sdl3` | Shipped |
| egui inside a widget | `pushrod-egui` | Planned |
| 3D through SDL3's GPU API, and offscreen 3D on SDL2 | `pushrod-sdl3`, `pushrod-sdl2` | Planned |

## SDL canvas

`SdlCanvas` (module `pushrod_sdl2::sdl_canvas`, or `pushrod_sdl3::sdl_canvas`) hands a closure the SDL renderer, aimed at the widget's own texture.

![The Showcase SDL Canvas page: a wave drawn with SDL renderer calls, redrawn on every frame, above a second canvas that takes the focus](/img/screenshots/showcase-page-sdl-canvas.png)

```rust checked title="src/scope.rs"
use pushrod::event::{Event, Propagation};
use pushrod::geometry::{point, size};
use pushrod::input::Key;
use pushrod_sdl2::sdl2::pixels::Color;
use pushrod_sdl2::sdl2::rect::Rect;
use pushrod_sdl2::sdl_canvas::SdlCanvas;

/// A row of bars drawn with plain SDL2 calls; Up and Down change how many.
pub fn bars() -> SdlCanvas<u32> {
    SdlCanvas::with_data(point(10, 10), size(240, 100), 4, |canvas, size, scale, count| {
        let (w, h) = ((size.w as f32 * scale) as u32, (size.h as f32 * scale) as u32);
        let width = w / (count * 2 + 1);

        canvas.set_draw_color(Color::RGB(0, 0, 0));

        for bar in 0..*count {
            let x = (width * (bar * 2 + 1)) as i32;
            let _ = canvas.fill_rect(Rect::new(x, (h / 4) as i32, width, h / 2));
        }

        let _ = canvas.draw_rect(Rect::new(0, 0, w, h));
    })
    .on_event(|count, event, _ctx| match event {
        Event::KeyPressed { key: Key::Up, .. } => {
            *count = (*count + 1).min(10);
            Propagation::Stop
        }
        Event::KeyPressed { key: Key::Down, .. } => {
            *count = count.saturating_sub(1).max(1);
            Propagation::Stop
        }
        _ => Propagation::Continue,
    })
}
```

Add it like any widget: `engine.add_widget(bars())`. On SDL3 the code is the same, with `pushrod_sdl3`, `sdl3` types, and floating-point rectangles (`FRect`).

The draw closure receives:

| Argument | Type | Meaning |
|---|---|---|
| `canvas` | `&mut Canvas<Window>` (`sdl2` or `sdl3`) | The renderer, with the widget's texture as its target. |
| `size` | `Size` | The widget's size in logical pixels. |
| `scale` | `f32` | Physical pixels per logical pixel: `1.0` on a standard display, `2.0` on a typical high-DPI one. |
| `data` | `&S` | The data the closures share. |

- **Pixels.** The texture is `size` times `scale` physical pixels. The closure draws in physical pixels, from the texture's top left-hand corner, so multiply logical sizes by `scale`.
- **Clipping.** Nothing drawn leaves the texture, so the closure can't draw over other widgets.
- **A clean surface.** The texture is cleared to white before the closure runs.
- **The renderer's state.** The closure can change the draw color, blend mode, scale, viewport, and clip rectangle: the canvas puts them back afterward. Don't change the render target.
- **Its own texture.** A canvas always keeps a texture of its own (`CacheHint::Own`), since its drawing can't be moved into a parent's texture.
- **High contrast and text scale** from the [system preferences](./system-preferences.md) don't apply to what the closure draws.

```mermaid
sequenceDiagram
    participant Cache as WidgetCache
    participant Backend as SDL backend
    participant Canvas as SdlCanvas
    participant Code as Your closure
    Cache->>Backend: paint the canvas (invalidated, or a tick in continuous mode)
    Backend->>Canvas: paint(painter aimed at the canvas's texture)
    Canvas->>Canvas: clear to white, save the renderer's state
    Canvas->>Code: draw(renderer, size, scale, data)
    Code-->>Canvas: SDL calls on the texture
    Canvas->>Canvas: put the renderer's state back
    Backend-->>Cache: the texture is composed with the rest of the window
```

### Constructors and setters

| Constructor or setter | Type | Default | Meaning |
|---|---|---|---|
| `SdlCanvas::new(origin, size, draw)` | `Point`, `Size`, `Fn(&mut Canvas<Window>, Size, f32, &())` | required | A canvas with no data. |
| `SdlCanvas::with_data(origin, size, data, draw)` | `Point`, `Size`, `S`, `Fn(&mut Canvas<Window>, Size, f32, &S)` | required | A canvas that carries `data`, which the closures share. |
| `on_event(closure)` | `FnMut(&mut S, &Event, &mut EventCtx) -> Propagation` | none | Receives the canvas's events. Subscribes it to pointer, scroll, keyboard, text, and focus events, and makes it focusable. |
| `with_event_mask(mask)` | `EventMask` | pointer, scroll, keyboard, text, focus | Chooses which event classes the canvas receives. Call it after `on_event`. |
| `continuous()` | | off | Redraws on every frame. |

### Methods

| Method | Does |
|---|---|
| `set_continuous(on)` | Starts or stops continuous mode. |
| `is_continuous()` | Returns whether the canvas redraws on every frame. |
| `data()` | Returns the shared data. |
| `data_mut()` | Returns the shared data for modification and invalidates the canvas, so it redraws. |
| `set_data(data)` | Replaces the data and invalidates the canvas. |

Every widget also has the methods of the `Widget` trait. See [Creating widgets](./creating-widgets.md).

### On demand or on every frame

By default the closure runs only when the canvas is invalidated: after its event closure handles an event, after `data_mut()` or `set_data(...)`, or after `set_invalidated(true)`. Frames in between copy the texture it drew last.

In **continuous mode** the closure runs on every frame, at the display rate, and the texture is not reused while it runs. Continuous mode is driven by the engine's animation ticks, like the [Spinner](../widgets/spinner.md), so the first tick has to be asked for:

```rust
let id = engine.add_widget(scope.continuous());

engine.widgets().request_animation(id);
```

From inside event handling, use `ctx.request_animation()` instead. Each `Event::Tick` reaches the event closure too, with the time since the last frame in `elapsed`, so the closure can move an animation forward. `set_continuous(false)` stops it on the next frame.

### Input and focus

With an event closure, the canvas receives input like any widget: pointer presses, motion, and hover, the scroll wheel, keys, text input, and focus changes. It becomes focusable, so Tab reaches it in the [Tab order](./keyboard-and-focus.md), and it draws the dotted focus outline when focused. Return `Propagation::Stop` for the keys the canvas uses; return `Propagation::Continue` for the rest (Tab, for one), so they go on to the window.

### Without SDL

On a backend with no SDL renderer, such as the headless backend used in tests, the closure doesn't run. The canvas draws a placeholder instead: a white box with a black border and the canvas's name (`set_name`), or "SDL canvas", in the middle. Tests of the rest of a window run unchanged.

### How it gets the renderer

`Painter::native_target()` returns the backend's own drawing target, as `&mut dyn Any`. The SDL backends return their `Canvas<Window>`, already aimed at the widget's texture; the default, and the headless backend, return `None`. `SdlCanvas` downcasts it; other widgets should keep drawing through the `Painter`.

## Design credits

Inspired by: Drawing areas that hand the application the native renderer: GTK's `GtkDrawingArea` and `GtkGLArea`, Qt's `QOpenGLWidget`, and render targets in SDL itself. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
