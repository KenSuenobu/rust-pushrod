---
sidebar_position: 12
title: Rendering widgets to images
description: Render a widget and its children to RGBA pixels or a PNG file, at any scale, with or without a window.
---

# Rendering widgets to images

Applications often need a widget's picture: to export a chart, make a thumbnail, show the dragged item under the pointer, or attach a screenshot to a bug report. `Engine::render_to_image` draws a widget and its children into an `Image` of RGBA pixels. Nothing changes on screen: it is an API other features use.

```rust
use pushrod::backend::headless::HeadlessBackend;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::widget::ROOT_WIDGET_ID;

let mut engine: Engine = Engine::new(size(200, 100), 30);
let mut backend = HeadlessBackend::new(size(200, 100));

// Scale 2.0 gives twice the pixels in each direction: 400 x 200.
let image = engine.render_to_image(&mut backend, ROOT_WIDGET_ID, 2.0).unwrap();

assert_eq!((image.width(), image.height()), (400, 200));
image.save_png(std::env::temp_dir().join("window.png")).unwrap();
```

## What is rendered

- The widget itself, then each visible descendant, parents first and siblings in the order they were added, exactly as they are painted into the window. State overlays (disabled, focused, pressed) are included.
- Each child is cropped to its parent's bounds.
- A hidden child, and everything below it, is left out. The widget you pass is rendered even when it is hidden or lies outside the window.
- The picture is `size * scale` pixels in each direction. A scale that is not finite and above zero counts as `1.0`.
- Pixels the widgets leave unpainted stay transparent.

Render after the window has been laid out (after a frame), so the widgets have their final sizes.

## The `Image`

| Call | Returns |
|---|---|
| `width()`, `height()` | The size in pixels. |
| `pixels()` | `width * height * 4` bytes, R, G, B, A, row by row from the top, straight (not premultiplied) alpha. |
| `pixel(x, y)` | One pixel as `[r, g, b, a]`, or `None` outside the image. |
| `save_png(path)` | Writes an 8-bit RGBA PNG file. Errors name the path. |
| `encode_png()` | The same PNG as bytes. |
| `Image::new(w, h, rgba)` | Wraps pixels you already have; `None` if the byte count is wrong. |

## Backends

Rendering goes through `Backend::render_to_image`, which draws offscreen and never touches the window or a widget's texture.

| Backend | Result |
|---|---|
| `Sdl2Backend` | The same pixels the window shows, text and images included (compared with the golden-image harness in `pushrod-sdl2/tests/render_to_image.rs`). |
| `HeadlessBackend` | A software rasterizer: fills, outlines, lines, dithers, washes and meshes are drawn (meshes match SDL's; see [Canvases](./canvases.md)). It has no fonts or image decoder, so text and images are left out. Use it for geometry, tests, and machines with no display. |
| A backend that does not implement it | `Error::Backend`. |

## Errors

- `Error::UnknownWidget` if the ID does not exist.
- `Error::Image` if the widget has no area (a width or height of zero), or a PNG cannot be written.
- `Error::Backend` or `Error::Texture` if the backend cannot render.

## Events

`Engine::render_to_image` queues `EngineEvent::WidgetRendered { id }`. See [Engine events](../events/engine-events.md).

## Try it

`cargo run --example render_to_image` renders a small panel with two children at scale 1 and 2 and prints where the PNG files were saved.
