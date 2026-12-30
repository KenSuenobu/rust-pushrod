---
sidebar_position: 14
title: "Canvases: SDL, egui and 3D"
description: Draw with the SDL renderer, or render 3D with SDL3's GPU API, inside a widget, on demand or on every frame, with focus and input like any widget.
---

# Canvases: SDL, egui and 3D

A widget normally draws through Pushrod's backend-neutral `Painter`. A **canvas** is a widget that lets other drawing code into a Pushrod window instead: existing SDL drawing code, a library that draws with the SDL renderer, or 3D rendered on the GPU. The canvases live in the backend crates, so the core and the widget libraries never name SDL.

| Canvas | Crate | Status |
|---|---|---|
| `SdlCanvas` | `pushrod-sdl2` and `pushrod-sdl3` | Shipped |
| `GpuCanvas`: 3D through SDL3's GPU API | `pushrod-sdl3` | Shipped |
| egui inside a widget | `pushrod-egui` | Planned |
| Offscreen 3D on SDL2 | `pushrod-sdl2` | Planned |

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

## GPU canvas

`GpuCanvas` (module `pushrod_sdl3::gpu_canvas`) renders 3D with [SDL3's GPU API](https://wiki.libsdl.org/SDL3/CategoryGPU): Vulkan, Metal, or Direct3D 12, whichever the machine has. The picture stays on the GPU: the canvas renders into a texture, and the window's renderer draws that texture like any widget's, so other widgets draw over and around it. It is on `pushrod-sdl3` only.

![A checkered cube rendered with SDL3's GPU API inside a GPU canvas, with a Spin check box drawn over its corner](/img/screenshots/gpu-canvas-cube.png)

It takes two steps.

**1. Ask for a GPU device before the first window opens.** Name the shader formats your application ships:

```rust
use pushrod_sdl3::gpu_canvas::use_gpu_device;
use pushrod_sdl3::sdl3::gpu::ShaderFormat;

use_gpu_device(ShaderFormat::SPIRV | ShaderFormat::MSL | ShaderFormat::DXIL);
```

Every window opened afterward is drawn with SDL3's GPU renderer, on one GPU device the whole process shares. Without this call, windows use SDL3's usual renderer, and a GPU canvas shows its placeholder.

**2. Add a `GpuCanvas`.** Its draw closure receives a `GpuFrame`, and records a render pass of its own:

```rust
use pushrod::geometry::{point, size};
use pushrod_sdl3::gpu_canvas::GpuCanvas;
use pushrod_sdl3::sdl3::gpu::{ColorTargetInfo, DepthStencilTargetInfo, LoadOp, StoreOp};
use pushrod_sdl3::sdl3::pixels::Color;

/// A canvas cleared to gray, with a depth buffer, ready for a pipeline to draw into.
pub fn viewport() -> GpuCanvas {
    GpuCanvas::new(point(10, 10), size(320, 240), |frame, _| {
        let device = frame.device();
        let commands = device.acquire_command_buffer()?;
        let colors = [ColorTargetInfo::default()
            .with_texture(frame.color())
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::STORE)
            .with_clear_color(Color::RGB(128, 128, 128))];
        let depth = DepthStencilTargetInfo::new()
            .with_texture(frame.depth())
            .with_clear_depth(1.0)
            .with_load_op(LoadOp::CLEAR)
            .with_store_op(StoreOp::DONT_CARE);
        let pass = device.begin_render_pass(&commands, &colors, Some(&depth))?;

        // Bind a pipeline, vertex buffers, and samplers, and draw, here.
        device.end_render_pass(pass);
        commands.submit()?;
        Ok(())
    })
}
```

The closure returns `Result<(), Box<dyn std::error::Error>>`, so SDL's errors pass on with `?`. An error is logged (`RUST_LOG=pushrod=warn`), and the canvas shows what was drawn before it.

### The frame

| `GpuFrame` method | Returns | Meaning |
|---|---|---|
| `device()` | `&Device` (`sdl3::gpu`) | The GPU device the window is drawn with. Create shaders, pipelines, buffers, and textures on it, and acquire the frame's command buffer from it. |
| `color()` | `&Texture` | The texture the canvas shows: the color target of your render pass. Its format is `gpu_canvas::COLOR_FORMAT` (`R8g8b8a8Unorm`). |
| `depth()` | `&Texture` | A depth buffer the same size, for a pass that tests depth. Its format is `gpu_canvas::DEPTH_FORMAT` (`D16Unorm`). |
| `size()` | `Size` | The canvas's size in logical pixels. |
| `pixel_size()` | `(u32, u32)` | The size of both textures in physical pixels: `size` times `scale`. Use it for the aspect ratio and the viewport. |
| `scale()` | `f32` | Physical pixels per logical pixel: `1.0` on a standard display, `2.0` on a typical high-DPI one. |

- **Create once, draw every frame.** The device does not exist before the window opens, so the closure creates its pipeline, buffers, and textures the first time it runs and keeps them, in a variable it captures. The closure is `FnMut` for this.
- **Pipelines** name `COLOR_FORMAT` as their color target's format and, if they test depth, `DEPTH_FORMAT` as their depth stencil format.
- **Resizing and high-DPI.** When the canvas is resized or the scale factor changes, both textures are created again at the new size before the closure runs. Read the size from the frame each time.
- **The picture is kept.** The color texture keeps its contents between frames. It is drawn into the window as it is, without blending, so clear it with an opaque color.
- **Clipping.** A render pass cannot draw outside its target, so nothing leaves the canvas.
- **Submit the command buffer** (or cancel it) before the closure returns.
- **High contrast and text scale** from the [system preferences](./system-preferences.md) don't apply to what the closure renders.

```mermaid
sequenceDiagram
    participant Cache as WidgetCache
    participant Backend as SDL3 backend
    participant Canvas as GpuCanvas
    participant Code as Your closure
    participant GPU as GPU device
    Cache->>Backend: paint the canvas (invalidated, or a tick in continuous mode)
    Backend->>Canvas: paint(painter aimed at the canvas's texture)
    Canvas->>GPU: create the color and depth textures (first frame, resize, new scale)
    Canvas->>Backend: flush what the renderer has queued
    Canvas->>Code: draw(frame, data)
    Code->>GPU: command buffer: render pass into the color texture, submit
    Canvas->>Backend: draw the color texture over the widget (on the GPU)
    Backend-->>Cache: the texture is composed with the rest of the window
```

### Shaders

SDL's GPU API takes a different shader format on each driver, and does not translate between them. An application ships each shader in every format it wants to run on, names them in `use_gpu_device`, and loads the one the device takes (`device.get_shader_formats()`):

| Driver | Platform | Format |
|---|---|---|
| Vulkan | Linux, Windows, Android | SPIR-V (`ShaderFormat::SPIRV`) |
| Metal | macOS, iOS | MSL source (`ShaderFormat::MSL`), or a compiled `METALLIB` |
| Direct3D 12 | Windows | DXIL (`ShaderFormat::DXIL`) |

On Windows SDL tries Direct3D 12 first, then Vulkan. SDL's own renderer needs SPIR-V, MSL, or DXIL among the formats you name.

The `gpu_cube` example writes each shader once, in HLSL, and compiles it to all three with `dxc` and `spirv-cross`, the tools that SDL's own `shadercross` wraps. The compiled files are checked in, so building needs no shader compiler:

```sh
sh pushrod-sdl3/examples/gpu_cube/shaders/compile.sh
```

SDL expects each kind of resource in a fixed place: a vertex shader's uniform buffers in space 1, a fragment shader's textures and samplers in space 2 and its uniform buffers in space 3. See [`SDL_CreateGPUShader`](https://wiki.libsdl.org/SDL3/SDL_CreateGPUShader) for the full list.

### The cube example

`pushrod-sdl3/examples/gpu_cube` is a spinning textured cube: a `GpuCanvas` in continuous mode that fills a resizable window, a check box drawn over its corner, and Left and Right to turn the cube by hand once it has the focus.

```sh
cargo run -p pushrod-sdl3 --example gpu_cube
```

Its `scene.rs` is the part to copy: the shaders in three formats, the pipeline, the mesh and texture uploads, and the render pass. The Showcase's **GPU Canvas** page draws the same cube when the Showcase is started on SDL3 with `PUSHROD_SHOWCASE_GPU=1`:

```sh
PUSHROD_SHOWCASE_GPU=1 cargo run -p pushrod-showcase --no-default-features --features sdl3
```

![The Showcase GPU Canvas page as the tour draws it, with no GPU device: the placeholder, a white box labelled GPU canvas, under a Spin check box](/img/screenshots/showcase-page-gpu-canvas.png)

### Constructors, setters, and methods

| Function, constructor, or setter | Type | Default | Meaning |
|---|---|---|---|
| `gpu_canvas::use_gpu_device(formats)` | `ShaderFormat` | not called | Draws every window opened afterward on a shared GPU device that takes one of `formats`. Call it before the first window opens. |
| `GpuCanvas::new(origin, size, draw)` | `Point`, `Size`, `FnMut(&GpuFrame, &()) -> Result<(), Box<dyn Error>>` | required | A canvas with no data. |
| `GpuCanvas::with_data(origin, size, data, draw)` | `Point`, `Size`, `S`, `FnMut(&GpuFrame, &S) -> Result<(), Box<dyn Error>>` | required | A canvas that carries `data`, which the closures share. |
| `on_event(closure)` | `FnMut(&mut S, &Event, &mut EventCtx) -> Propagation` | none | Receives the canvas's events. Subscribes it to pointer, scroll, keyboard, text, and focus events, and makes it focusable. |
| `with_event_mask(mask)` | `EventMask` | pointer, scroll, keyboard, text, focus | Chooses which event classes the canvas receives. Call it after `on_event`. |
| `continuous()` | | off | Renders on every frame. |

`set_continuous`, `is_continuous`, `data`, `data_mut`, and `set_data` are the same as [`SdlCanvas`'s](#methods), and so are [on-demand and continuous redraw](#on-demand-or-on-every-frame) and [input and focus](#input-and-focus).

### Without a GPU device

The canvas draws a placeholder instead of running its closure: a white box with a black border and the canvas's name (`set_name`), or "GPU canvas", in the middle. That happens when:

- the application did not call `use_gpu_device` before the window opened;
- SDL can't create a device: there is no GPU driver, or none takes the shader formats named. A warning is logged, and the window opens with SDL3's usual renderer;
- the backend is the headless one used in tests, or SDL's `dummy` video driver.

### Mixing with the SDL renderer

With a GPU device, the whole window is drawn by SDL's GPU renderer, including every other widget and any `SdlCanvas`. The renderer records its drawing and sends it to the GPU when the frame is presented, while the closure's command buffer is sent when it is submitted. So the closure renders into the canvas's own textures, never into a texture the renderer draws into, and the canvas flushes the renderer before the closure runs, as SDL requires.

### Why not wgpu

A trial before this canvas was built drew a triangle with [`wgpu`](https://wgpu.rs) inside an `SdlCanvas` on both backends. `wgpu` has its own device, which can't share a texture with SDL's renderer, so each frame was read back to memory and uploaded again:

| | wgpu trial (SDL2 and SDL3) | `GpuCanvas` |
|---|---|---|
| Copy through memory, each frame | Yes: about 1.0 ms at 640 x 480 and 1.6 ms at 1280 x 960 (Radeon 780M, Vulkan, release build) | None |
| Added to a stripped release binary | About 5.4 MB, 65 crates | Nothing: SDL3 is already linked |
| Shaders | One set (WGSL) | One HLSL source, compiled to three formats |
| Browser (Emscripten) | WebGL 2 only; no WebGPU on that target (wgpu 31) | Not available |

The copy and the size cost every application; the three shader formats cost a build script. So the canvas uses SDL3's GPU API.

## Design credits

Inspired by: Drawing areas that hand the application the native renderer: GTK's `GtkDrawingArea` and `GtkGLArea`, Qt's `QOpenGLWidget`, and render targets in SDL itself. For the GPU canvas: 3D viewports that hand the application the GPU: Qt's `QRhiWidget` and `QOpenGLWidget`, and GTK's `GtkGLArea`. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
