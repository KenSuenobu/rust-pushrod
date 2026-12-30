---
sidebar_position: 14
title: "Canvases: SDL, egui and 3D"
description: Draw with the SDL renderer, put an egui panel in a widget, or render 3D with SDL3's GPU API or with OpenGL on SDL2, inside a widget, on demand or on every frame, with focus and input like any widget.
---

# Canvases: SDL, egui and 3D

A widget normally draws through Pushrod's backend-neutral `Painter`. A **canvas** is a widget that lets other drawing code into a Pushrod window instead: existing SDL drawing code, a library that draws with the SDL renderer, or 3D rendered on the GPU. The SDL and 3D canvases live in the backend crates, so the core and the widget libraries never name SDL; `EguiWidget` has a crate of its own and works with every backend.

| Canvas | Crate | Status |
|---|---|---|
| `SdlCanvas` | `pushrod-sdl2` and `pushrod-sdl3` | Shipped |
| `GpuCanvas`: 3D through SDL3's GPU API | `pushrod-sdl3` | Shipped |
| [`EguiWidget`: egui inside a widget](#egui) | `pushrod-egui` | In the workspace, not on crates.io yet |
| `GlCanvas`: offscreen 3D with OpenGL on SDL2 | `pushrod-sdl2` | Shipped |

## Meshes

Some drawing doesn't come from Pushrod's own widgets: an immediate-mode library such as egui, a chart library, or your own vector shapes. Most of them hand over what they draw as a **mesh**: a list of corners (vertices) and a list of indices that joins them three at a time into triangles. `Painter::draw_mesh` draws such a mesh inside any widget, on every backend.

```mermaid
flowchart LR
    library["A library, or your paint code"] -->|vertices, indices, texture| painter["Painter::draw_mesh"]
    painter --> sdl2["pushrod-sdl2: SDL_RenderGeometry"]
    painter --> sdl3["pushrod-sdl3: SDL_RenderGeometry"]
    painter --> headless["HeadlessBackend: software rasterizer"]
```

![A light gray picture: a triangle that fades from red at the lower left through green at the top to blue at the lower right, with a half-transparent yellow square over it; a black and white checkerboard diamond with a red square at its top and a blue square below it; a small checkerboard square at the left; a dark triangle at the lower right, cut off by the edge; and a fan of four triangles fading to black at its center, cut to a rectangle](/img/screenshots/mesh.png)

### Drawing a mesh

Each corner is a `MeshVertex`: a position in logical pixels from the widget's upper left-hand corner (fractions are allowed), a color, and a texture coordinate. Each three entries of the index list name the corners of one triangle.

```rust checked
use pushrod::color::Color;
use pushrod::geometry::vector;
use pushrod::paint::{MeshVertex, Painter};

fn paint_triangle(p: &mut dyn Painter) {
    let corners = [
        MeshVertex::new(vector(10.0, 60.0), Color::RED, vector(0.0, 0.0)),
        MeshVertex::new(vector(50.0, 10.0), Color::GREEN, vector(0.0, 0.0)),
        MeshVertex::new(vector(90.0, 60.0), Color::BLUE, vector(0.0, 0.0)),
    ];

    p.draw_mesh(&corners, &[0, 1, 2], None).unwrap();
}
```

- **Colors** are blended smoothly across each triangle. They have straight (not premultiplied) alpha, and each pixel is blended over what is already there by its alpha.
- **Drawing stays inside the widget**, and inside a rectangle set with `Painter::clip`, like every other painter call. A mesh larger than its widget is cut off at the widget's edges.
- **On a high-DPI display** the positions are multiplied by the scale factor, so a mesh is drawn at physical resolution.
- Each corner lands on a whole physical pixel. A pixel is drawn when its center is inside a triangle, and two triangles that share an edge never both draw a pixel on it.
- **Nothing is drawn when the call fails.** `draw_mesh` returns `Error::Texture` if the number of indices is not a multiple of three, an index is past the last vertex, a position or texture coordinate is not a finite number, or the texture is unknown.

### Textures

A mesh can be drawn with a texture. Create it through the painter, from RGBA pixels, and keep the `MeshTexture` handle: the backend keeps the pixels across paints until you free them.

```rust checked
use pushrod::color::Color;
use pushrod::geometry::{Rect, Size, vector};
use pushrod::paint::{MeshTexture, MeshVertex, Painter};
use pushrod::widget::{Widget, WidgetCore};
use std::cell::Cell;

#[derive(Debug)]
struct Checkerboard {
    core: WidgetCore,
    texture: Cell<Option<MeshTexture>>,
}

impl Widget for Checkerboard {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        // Made on the first paint, and drawn with on every paint after.
        let texture = match self.texture.get() {
            Some(texture) => texture,
            None => {
                let pixels: Vec<u8> = (0..4)
                    .flat_map(|i| if i % 3 == 0 { [0, 0, 0, 255] } else { [255; 4] })
                    .collect();
                let texture = p.create_mesh_texture(Size::new(2, 2), &pixels).unwrap();

                self.texture.set(Some(texture));
                texture
            }
        };
        let corner = |x: f32, y: f32, u: f32, v: f32| {
            MeshVertex::new(vector(x, y), Color::WHITE, vector(u, v))
        };
        let square = [
            corner(0.0, 0.0, 0.0, 0.0),
            corner(40.0, 0.0, 1.0, 0.0),
            corner(40.0, 40.0, 1.0, 1.0),
            corner(0.0, 40.0, 0.0, 1.0),
        ];

        p.draw_mesh(&square, &[0, 1, 2, 0, 2, 3], Some(texture)).unwrap();
    }
}
```

| Call | What it does |
|---|---|
| `create_mesh_texture(size, rgba)` | Makes a texture from `size.w * size.h * 4` bytes: red, green, blue and straight alpha, row by row from the top. Returns its `MeshTexture`. |
| `update_mesh_texture(texture, area, rgba)` | Replaces the pixels of `area`, which must lie inside the texture, as egui does when it adds glyphs to its font texture. |
| `free_mesh_texture(texture)` | Frees the texture. Drawing with it afterward fails; freeing it twice does nothing. |

- **Texture coordinates** go from `(0, 0)` at the texture's upper left-hand corner to `(1, 1)` at its lower right-hand corner.
- The texture's pixel at each point is the **nearest** one (not smoothed), multiplied by the color there. White corners show the texture as it is; a colored corner tints it.
- A texture belongs to the window whose painter made it.
- After the GPU loses its textures (a device reset), the backend makes them again from the pixels it keeps. You don't have to do anything.
- A texture lives until you free it. A widget that makes one should free it when it no longer needs it.

### The same picture on every backend

| Backend | How it draws a mesh |
|---|---|
| `pushrod-sdl2` | `SDL_RenderGeometry` |
| `pushrod-sdl3` | `SDL_RenderGeometry` |
| `HeadlessBackend` | A software rasterizer that follows the rules of SDL's software renderer, so `render_to_image` gives the same picture as SDL. `RecordingPainter` records `PaintCall::Mesh` and the texture calls. |
| A painter that draws no meshes | `Error::Backend` |

The same mesh draws the same on SDL2 and headless, and on SDL3 except for one detail: in a textured triangle, the software renderer of SDL2 pulls the largest texture coordinate in by one texel, and the one of SDL3 3.4 does not. The golden-image tests `pushrod-sdl2/tests/mesh.rs` and `pushrod-sdl3/tests/mesh.rs` draw one mesh scene, at 1x and 2x, and compare it with golden images; SDL3 has its own.

Under high contrast ([System preferences](./system-preferences.md)), meshes are drawn as they are, like images: a mesh is another library's picture.

### Try it

Open **Meshes** in the [Showcase](./showcase.md) (`cargo run -p pushrod-showcase`): blended colors, a textured diamond, a texture changed through the painter, and drawing cut off by the widget and by a clip rectangle.

## egui

`EguiWidget`, in the crate `pushrod-egui`, runs [egui](https://www.egui.rs) inside a Pushrod widget. Use it when you already have egui code, or want an immediate-mode panel (a debug view, a set of sliders) in a window that is otherwise made of Pushrod widgets.

![A window with a Pushrod text field, a Send to egui button, and the line "egui says: Ada, wide, 6.0" on the left; on the right an egui panel in a black border, with a name field, a check box, a slider, a Reset button, and an egui window titled Window over it](/img/screenshots/egui-panel.png)

The crate isn't on crates.io yet, so depend on the repository:

```toml
[dependencies]
pushrod-egui = { git = "https://github.com/KenSuenobu/rust-pushrod" }
```

Take `pushrod` and the backend crate from the same place, so that all of them use one copy of the core.

```rust checked title="src/sound.rs"
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod_egui::{EguiWidget, egui};

/// The values the panel edits.
struct Sound {
    volume: f32,
    muted: bool,
}

/// Adds an egui panel, and follows what the user changes in it.
pub fn add_panel(engine: &mut Engine) {
    let sound = Sound { volume: 5.0, muted: false };
    let panel = engine.add_widget(EguiWidget::with_data(
        point(10, 10),
        size(300, 180),
        sound,
        |ui, sound| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.heading("Sound");
                ui.add(egui::Slider::new(&mut sound.volume, 0.0..=10.0).text("Volume"));
                ui.checkbox(&mut sound.muted, "Muted");
            });
        },
    ));

    engine.on_value_change(panel, move |_state, ui| {
        if let Some(panel) = ui.get::<EguiWidget<Sound>>(panel) {
            println!("volume {}", panel.data().volume);
        }
    });
}
```

The closure is ordinary egui code. It gets an `egui::Ui` that covers the widget, and the data. Name egui through `pushrod_egui::egui`, so your code and the widget use the same version.

### Constructors and methods

| Constructor or method | Meaning |
|---|---|
| `EguiWidget::new(origin, size, ui)` | A panel with no data; `ui` is a `FnMut(&mut egui::Ui)`. |
| `EguiWidget::with_data(origin, size, data, ui)` | A panel that carries `data`; `ui` is a `FnMut(&mut egui::Ui, &mut S)`. |
| `data()` | Returns the data. |
| `data_mut()` | Returns the data for modification, and runs the closure again. |
| `context()` | Returns the `egui::Context`, for fonts, styles, and image loaders. |

The panel emits `Event::ValueChanged` when the user clicks something in egui or changes a value there. It comes after the closure has run, so `data()` already holds the new values.

### When egui runs

egui rebuilds its picture each time it runs, but the panel doesn't run it on every frame. It runs when input arrives, when egui asks for another frame (a blinking caret, an animation), and when the data, the size, or the display's scale changes. In between, the window keeps the picture it has.

```mermaid
sequenceDiagram
    participant Engine
    participant Panel as EguiWidget
    participant egui as Your egui code
    participant Painter
    Engine->>Panel: pointer, key, text, or scroll event
    Panel->>Engine: request_animation
    Engine->>Panel: Event::Tick
    Panel->>egui: run with the input
    egui-->>Panel: triangles, textures, pointer shape, copied text
    Panel-->>Engine: ValueChanged, clipboard, pointer shape
    Engine->>Panel: paint
    Panel->>Painter: draw_mesh
```

To start an animation before any input arrives, ask for the first frame: `engine.widgets().request_animation(id)`. When something outside the panel changes what it shows, change it through `data_mut()`.

### Input, focus, and the clipboard

| Input | In the panel |
|---|---|
| Pointer and scrolling | Go to egui, and egui's cursor becomes the window's [pointer shape](../events/pointer-shapes.md). |
| Keys and typed text | Go to egui while the panel has the focus. Input methods work, and their window follows egui's caret. |
| Tab and Shift+Tab | Move through egui's widgets. After the last one, or before the first, the focus goes on to the next Pushrod widget. |
| Copy, cut, and paste | Use the system clipboard, with Cmd on macOS and Ctrl elsewhere. Text only. |
| Links | Open in the browser. |

A disabled panel (`set_enabled(false)`) takes no input, and egui draws it faded.

### Look

The panel starts in Pushrod's style: Open Sans, black on white, square corners, one-pixel borders, and no shadows or fades. egui uses one color for a slider's rail and for the inside of check boxes and radio buttons, so those are light gray. Change egui's style through `context()`, as in any egui application.

The panel looks the same on SDL2, SDL3, and headless: `pushrod-sdl2/tests/egui.rs` and `pushrod-sdl3/tests/egui.rs` compare all three with the same golden images at 1x, 1.5x and 2x. egui is given the display's scale factor, so text is sharp on a high-DPI display.

### Limits

- **Paint callbacks** (`egui::PaintCallback`), which draw with a GPU library directly, are not drawn. Use a [`GpuCanvas`](#gpu-canvas) or [`GlCanvas`](#gl-canvas) beside the panel.
- **Images are not smoothed** when egui draws them larger or smaller: mesh textures give the nearest pixel.
- **Assistive technology** sees the panel as one widget; what egui has inside is not reported to it.
- **egui windows stay inside the panel.** They can't become windows of the desktop.
- **Textures stay with the window** after a panel is removed. Hide a panel you will show again instead of making a new one each time.
- A painter that draws no meshes shows a placeholder: a white box with the widget's name (`set_name`), or "egui".

### Try the panel

Run `cargo run -p pushrod-sdl2 --example egui_panel`, or `cargo run -p pushrod-sdl3 --example egui_panel_sdl3`: an egui panel beside Pushrod widgets that share its values. The [Showcase](./showcase.md) has an **egui** page too.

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

## GL canvas

`GlCanvas` (module `pushrod_sdl2::gl_canvas`) renders 3D with OpenGL on SDL2. SDL2's renderer can't safely share an OpenGL context with your code, so the canvas keeps a **separate context** of its own, on a hidden window, and renders offscreen. After your closure draws, the canvas reads the picture back to memory and uploads it into the window's renderer, which draws it like any widget's texture. Other widgets draw over and around it, and it works whichever renderer SDL2 picked: OpenGL, Direct3D, Metal, or software.

The copy through memory makes it slower than the [GPU canvas](#gpu-canvas). Use it where an application stays on SDL2, or already has OpenGL code; see [when to move to SDL3](#when-to-move-to-sdl3).

![A checkered cube rendered with OpenGL offscreen inside a GL canvas, with a Spin check box drawn over its corner](/img/screenshots/gl-canvas-cube.png)

There is nothing to set up before the window opens: add a `GlCanvas`. Its draw closure receives a `GlFrame`, with the canvas's framebuffer already bound and the viewport covering it. Load OpenGL with any binding crate, through `frame.get_proc_address`. With [`glow`](https://crates.io/crates/glow):

```rust
use glow::HasContext;
use pushrod::geometry::{point, size};
use pushrod_sdl2::gl_canvas::GlCanvas;

/// A canvas cleared to gray, ready for shaders and buffers to draw into.
pub fn viewport() -> GlCanvas {
    // OpenGL is loaded by the first frame, when the canvas's context exists, and kept.
    let mut gl: Option<glow::Context> = None;

    GlCanvas::new(point(10, 10), size(320, 240), move |frame, _| {
        // SAFETY: the canvas's context is current while the closure runs.
        let gl = gl.get_or_insert_with(|| unsafe {
            glow::Context::from_loader_function(|name| frame.get_proc_address(name))
        });

        // SAFETY: as above; the framebuffer is bound, and the viewport covers it.
        unsafe {
            gl.clear_color(0.5, 0.5, 0.5, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            // Use a program, bind vertex arrays and textures, and draw, here.
        }

        Ok(())
    })
}
```

The closure returns `Result<(), Box<dyn std::error::Error>>`. An error is logged (`RUST_LOG=pushrod=warn`), and the canvas shows what the framebuffer holds.

### The frame

| `GlFrame` method | Returns | Meaning |
|---|---|---|
| `get_proc_address(name)` | `*const c_void` | The address of an OpenGL function in the canvas's context, for a binding crate's loader (`glow::Context::from_loader_function`, `gl::load_with`). Null if the driver doesn't have it. |
| `framebuffer()` | `u32` | The OpenGL name of the framebuffer object the canvas shows. It is bound when the closure runs. |
| `size()` | `Size` | The canvas's size in logical pixels. |
| `pixel_size()` | `(u32, u32)` | The framebuffer's size in physical pixels: `size` times `scale`. Use it for the aspect ratio. |
| `scale()` | `f32` | Physical pixels per logical pixel. |

- **The context.** An OpenGL 3.2 core profile context, or newer if the driver gives one, so shaders are GLSL 1.50 (`#version 150`) or later. It is created the first time the canvas is painted, on a hidden window of its own, and lasts as long as the canvas. Each canvas has its own. Closing the application's window still quits, as it does without a GL canvas.
- **Create once, draw every frame.** Load the functions and create shaders, buffers, and textures the first time the closure runs, and keep them in a variable the closure captures. The closure is `FnMut` for this.
- **The framebuffer** has an RGBA color buffer, eight bits a channel, and a 24-bit depth buffer with an 8-bit stencil. If the closure binds another framebuffer, it binds `frame.framebuffer()` again before it draws the picture to show. It never swaps buffers.
- **Resizing and high-DPI.** When the canvas is resized or the scale factor changes, the framebuffer is resized before the closure runs. Read the size from the frame each time.
- **The picture is kept** between frames, and copied as it is, without blending, so clear it with an opaque color.
- **Clipping.** Nothing drawn leaves the framebuffer, so nothing leaves the canvas.
- **The renderer's context.** If SDL2's renderer uses OpenGL, its context is made current again after the closure, so the two never mix.

```mermaid
sequenceDiagram
    participant Cache as WidgetCache
    participant Backend as SDL2 backend
    participant Canvas as GlCanvas
    participant GL as Canvas's OpenGL context
    participant Code as Your closure
    Cache->>Backend: paint the canvas (invalidated, or a tick in continuous mode)
    Backend->>Canvas: paint(painter aimed at the canvas's texture)
    Canvas->>GL: make current (created on the first frame), size the framebuffer
    Canvas->>Code: draw(frame, data)
    Code->>GL: OpenGL calls into the framebuffer
    Canvas->>GL: glFinish, glReadPixels into memory
    Canvas->>Backend: make the renderer's context current again
    Canvas->>Backend: upload the pixels, draw them over the widget
    Backend-->>Cache: the texture is composed with the rest of the window
```

### Frame time

`canvas.frame_time()` returns how long the last frame took, as a `FrameTime`: `render`, until OpenGL finished what the closure asked for, and `copy`, the read-back and the upload; `total()` adds them. It is `None` before the first frame, and where the canvas shows its placeholder.

The `gl_cube` example measures it: it renders 300 frames of the cube at each size, filling the window, as fast as it can.

```sh
cargo run --release -p pushrod-sdl2 --example gl_cube -- --measure
```

Measured on 2026-12-29, on Linux with a Radeon 780M (Mesa 26.1, radeonsi), SDL2's OpenGL renderer, a release build, two runs:

| Canvas size | Whole frame, on average (p95) | Render | Copy, on average (p95) |
|---|---|---|---|
| 640 x 480 | 0.57 to 0.66 ms (0.62 to 0.81 ms) | 0.3 ms | 0.28 to 0.35 ms (0.33 to 0.44 ms) |
| 1280 x 960 | 1.73 to 1.83 ms (2.3 to 3.1 ms) | 0.9 ms | 0.84 to 0.92 ms (1.2 to 1.7 ms) |

The copy grows with the number of pixels: about half of each frame here, and it competes with your own drawing for the frame's 16.7 ms at 60 frames a second. The GPU canvas has no copy. Under Xvfb, with Mesa's software OpenGL, a 1280 x 960 frame took about 3.6 ms, 2.3 ms of it the copy.

### When to move to SDL3

- **New application:** use `pushrod-sdl3` and the [GPU canvas](#gpu-canvas). Nothing is copied, and the frame budget is all yours.
- **Large or many 3D views**, or a high-DPI display: the copy grows with the pixels, four times at a scale factor of 2. Move to SDL3 when `frame_time().copy` takes a noticeable share of the frame.
- **Stay on SDL2 with `GlCanvas`** when the application is on SDL2 for now, the 3D view is small, or there is OpenGL code to reuse. Its closure is plain OpenGL, which the GPU canvas does not take, so moving means rewriting the drawing for SDL3's GPU API.

### The GL cube example

`pushrod-sdl2/examples/gl_cube` is the GPU canvas's cube, drawn with OpenGL through `glow`: a `GlCanvas` in continuous mode that fills a resizable window, a check box drawn over its corner, Left and Right to turn the cube once it has the focus, and the last frame time under the canvas.

```sh
cargo run -p pushrod-sdl2 --example gl_cube
```

Its `scene.rs` is the part to copy: the shaders, the mesh and texture, and the draw call. The Showcase's **GL Canvas** page draws the same cube when the Showcase is started on SDL2 with `PUSHROD_SHOWCASE_GPU=1`:

```sh
PUSHROD_SHOWCASE_GPU=1 cargo run -p pushrod-showcase
```

![The Showcase GL Canvas page as the tour draws it: the placeholder, a white box labelled GL canvas, under a Spin check box](/img/screenshots/showcase-page-gl-canvas.png)

### Constructors, setters, and methods

| Constructor, setter, or method | Type | Default | Meaning |
|---|---|---|---|
| `GlCanvas::new(origin, size, draw)` | `Point`, `Size`, `FnMut(&GlFrame, &()) -> Result<(), Box<dyn Error>>` | required | A canvas with no data. |
| `GlCanvas::with_data(origin, size, data, draw)` | `Point`, `Size`, `S`, `FnMut(&GlFrame, &S) -> Result<(), Box<dyn Error>>` | required | A canvas that carries `data`, which the closures share. |
| `on_event(closure)` | `FnMut(&mut S, &Event, &mut EventCtx) -> Propagation` | none | Receives the canvas's events. Subscribes it to pointer, scroll, keyboard, text, and focus events, and makes it focusable. |
| `with_event_mask(mask)` | `EventMask` | pointer, scroll, keyboard, text, focus | Chooses which event classes the canvas receives. Call it after `on_event`. |
| `continuous()` | | off | Renders on every frame. |
| `frame_time()` | `Option<FrameTime>` | `None` | How long the last frame took: `render`, `copy`, and `total()`. |

`set_continuous`, `is_continuous`, `data`, `data_mut`, and `set_data` are the same as [`SdlCanvas`'s](#methods), and so are [on-demand and continuous redraw](#on-demand-or-on-every-frame) and [input and focus](#input-and-focus).

### Without OpenGL

The canvas draws a placeholder instead of running its closure: a white box with a black border and the canvas's name (`set_name`), or "GL canvas", in the middle. A warning is logged once. That happens when:

- the machine has no OpenGL driver, or none with OpenGL 3.2;
- the video driver is SDL2's `dummy` one, or the backend is the headless one used in tests.

### Why OpenGL and not wgpu

The [wgpu trial](#why-not-wgpu) found that `wgpu` would have to copy each frame through memory on SDL2 too, at about the same cost (1.0 ms at 640 x 480 and 1.6 ms at 1280 x 960 on the same machine), and adds about 5.4 MB and 65 crates to every application. OpenGL comes with SDL2 and every desktop driver, so `GlCanvas` adds nothing to the build: it loads the few functions it needs itself, and your closure brings whichever OpenGL binding it likes.

## Design credits

Inspired by: Drawing areas that hand the application the native renderer: GTK's `GtkDrawingArea` and `GtkGLArea`, Qt's `QOpenGLWidget`, and render targets in SDL itself. For the GPU canvas: 3D viewports that hand the application the GPU: Qt's `QRhiWidget` and `QOpenGLWidget`, and GTK's `GtkGLArea`. For the GL canvas: OpenGL views that render into a framebuffer object of their own and are composed with the window: Qt's `QOpenGLWidget` and `QQuickWidget`, and GTK's `GtkGLArea`. For the egui panel: immediate-mode panels inside another toolkit's window, as in egui's own integrations and Dear ImGui's backends. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
