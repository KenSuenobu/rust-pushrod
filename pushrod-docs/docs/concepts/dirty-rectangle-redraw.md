---
sidebar_position: 4
title: Dirty-rectangle redraw
description: When one widget changes, Pushrod redraws only the part of the window it covers, copying only the cached textures that intersect it, all on the GPU.
---

# Dirty-rectangle redraw

Pushrod composes every frame by copying cached widget textures to the screen (see [Layers and invalidation](layers-and-invalidation.md)). Copying a texture is cheap, but a window with hundreds of widgets would still copy hundreds of them each time one checkbox is ticked. So when only part of the window changed, `WidgetCache::draw_loop` redraws only that part: the *dirty rectangle*.

## How it works

On every frame, `draw_loop` remembers where it copied each cached texture. On the next frame it compares, texture by texture:

| Change since the last frame | What becomes dirty |
|---|---|
| The texture was repainted (`Invalidation::Paint` or `Invalidation::Layout`) | Where it was copied, and where it is copied now |
| The widget moved, was resized, or scrolled (`Invalidation::Composite`) | Where it was, and where it is now |
| The widget was shown | Where it is now |
| The widget was hidden or removed | Where it was |

The *dirty area* is the smallest rectangle that holds all of those. The backend keeps the last frame, clips to the dirty area on the GPU, and clears it. Then, in the usual drawing order, only the textures that intersect the dirty area are copied. Everything outside the area keeps the last frame's pixels, and everything inside looks exactly as a full redraw would draw it, because every texture that covers it is copied again, in order: the widget beneath the changed one, the changed one, and any widget drawn over it.

```mermaid
flowchart TD
    A[draw_loop: textures repainted] --> B{Full redraw needed?<br/>first frame, expose, resize,<br/>layout, stacking order,<br/>modal backdrop, design overlay,<br/>drag outline}
    B -- yes --> F[begin_frame: clear the window,<br/>copy every texture]
    B -- no --> C[Dirty area = union of the old and new<br/>rectangles of changed textures]
    C --> D{Area empty, or outside<br/>the window?}
    D -- yes --> N[No frame: the window looks the same]
    D -- no --> E{backend.begin_partial_frame<br/>clear, area}
    E -- false --> F
    E -- true --> P[Copy only the textures<br/>that intersect the area,<br/>emit PartialRedraw]
    F --> R[present]
    P --> R
```

Each frame that is redrawn in part emits `EngineEvent::PartialRedraw { area }`, with the area in logical window coordinates. A full redraw emits nothing. See [Engine events](../events/engine-events.md).

## When the whole window is redrawn

The dirty rectangle is a shortcut, never a different picture. The whole window is redrawn, as before, whenever the change can't be bounded by a rectangle:

- The first frame, and after the window is exposed or resized (`WidgetCache::invalidate_all`).
- Any full redraw request: a layout that moved widgets, scrolling, a widget added, removed or restacked, a pop-up or tooltip opening, a change of scale factor.
- The stacking order of the textures changed.
- A [modal dialog](../forms/modal-dialogs.md) is open: its backdrop blurs the whole frame beneath it.
- The design overlay or the drag outline is drawn. The frame after either is redrawn whole too, so nothing of them stays behind.
- The backend can't keep its last frame (see below).

## Backends

`Backend::begin_partial_frame(clear, area)` starts a frame that redraws only `area`. A backend that keeps its last frame clips every draw to `area` until `present`, clears `area` to `clear`, and returns `true`. It returns `false` when it has no frame to keep, and the engine then calls `begin_frame` and draws the whole frame.

| Backend | Partial frames |
|---|---|
| `pushrod-sdl2`, `pushrod-sdl3` | Yes. The frame is composed in an offscreen target texture that is kept between frames; the area is converted to physical pixels and set as the renderer's clip rectangle, so the clipping and the copies all happen on the GPU. Not on the first frame, after the window is resized, or after the GPU lost its textures: the frame texture is new then. |
| `HeadlessBackend` | Only when `partial_redraw` is `true` (it is `false` by default). Each partial frame's area is recorded in `partial_frames`. |
| Your own backend | The default answers `false`, so every frame is drawn whole until you implement it. |

## Example

```rust checked title="src/main.rs"
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::geometry::{Rect, size};
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Invalidation, Widget};

fn main() {
    let mut cache = WidgetCache::new();
    let mut backend = HeadlessBackend::new(size(200, 100));

    // Pretend the window keeps its last frame, as the SDL backends do.
    backend.partial_redraw = true;

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    let mut left = RootWidget::new(size(40, 20));
    let mut right = RootWidget::new(size(40, 20));

    left.set_cache_hint(CacheHint::Own);
    right.set_cache_hint(CacheHint::Own);

    let left = cache.add_child(0, Box::new(left));
    let right = cache.add_child(0, Box::new(right));

    cache.get_mut(right).unwrap().set_origin(pushrod::geometry::point(150, 70));

    // The first frame is drawn whole.
    assert!(cache.draw_loop(&mut backend));
    assert!(backend.partial_frames.is_empty());

    // Repainting one widget redraws only its rectangle, copying the root beneath it and
    // the widget itself; `left` is not copied.
    backend.draws.clear();
    cache.get_mut(right).unwrap().invalidate(Invalidation::Paint);
    assert!(cache.draw_loop(&mut backend));
    assert_eq!(backend.partial_frames, vec![Rect::new(150, 70, 40, 20)]);
    assert!(backend.draws.iter().all(|&(id, _)| id != left));
}
```

## Performance

The [benchmarks](../contributing/performance-benchmarks-and-budgets.md) time the 148-widget gallery through the SDL2 backend, on SDL's dummy video driver and software renderer, as one slider changes on each frame:

| Benchmark | What it measures |
|---|---|
| `frame_dirty_rect_us` | The frame redrawn only where the slider's texture changed. |
| `frame_full_blit_us` | The same change with every texture copied again. |

On a Linux workstation the dirty-rectangle frame took about 220 µs against about 2,200 µs for the full blit. The software renderer copies on the CPU, so on a GPU both numbers are much smaller, but the dirty rectangle still copies a fraction of the textures.

To get the most from it:

- Give a widget that changes on most frames `CacheHint::Own`, so its dirty rectangle is only its own size, not the size of the texture it would share.
- Move and hide widgets rather than relaying out their container: a layout change redraws the whole window.
