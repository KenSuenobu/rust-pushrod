---
sidebar_position: 2
title: Drawing
---

# Drawing

Pushrod draws everything itself through SDL2 and keeps the work on the GPU:

1. Each widget paints into a GPU texture: its own, or (for small widgets that rarely change) its parent's. Its [cache hint](layers-and-invalidation.md) decides which.
2. When a widget is invalidated, Pushrod calls its `paint` once with a `Painter`, drawing into that texture.
3. Each frame where something changed, Pushrod clears the screen and copies every visible texture to it in tree order, then presents the frame. Copying cached textures is cheap; repainting only happens for textures with a widget that changed, and a widget that only moved or was hidden is not repainted at all.
4. If nothing changed, nothing is drawn and the previous frame stays on screen.

Widgets draw only through the `Painter` trait, never an SDL type. SDL2 is the default backend; see [Backend-neutral paint API](../platforms/backend-neutral-paint-api.md).

This is why widgets never draw directly to the screen and why changing a widget only requires marking it invalidated.

## Rules for widget authors

- Draw only inside `paint`, from `(0, 0)` to `get_size()`.
- Use the `paint` helpers (`fill`, `border`, `text`) so widgets share one look: flat, with no gradients, bevels, shadows, or rounded corners ([design philosophy](../design-philosophy.md)).
- Pushrod never uses operating-system menus, dialogs, or controls: everything on screen is a Pushrod widget, so applications look the same everywhere.

## Slow hardware

Because frames are composed from cached textures, a widget that only moves costs no repainting. Moving or resizing content still repaints it at every position, which is too slow on a slow GPU, a software renderer, or a vintage machine. There, choose the **outline** [drawing mode](../platforms/drawing-modes.md): while something is dragged only a dotted outline moves, and the content is repainted once on release. `engine.set_drawing_mode(DrawingMode::Auto)` picks live or outline by itself from the measured frame time.

## Painting to an image

The same `paint` code draws into an image instead of a texture when you call `Engine::render_to_image`, with or without a window. See [Rendering widgets to images](../guides/rendering-to-images.md).

## Renderer on macOS

On macOS, Pushrod asks SDL2 for the OpenGL renderer. With the Metal and software renderers the whole window appeared to move one pixel each time a click repainted a widget. To pick a different renderer, set the `SDL_RENDER_DRIVER` environment variable (`metal`, `opengl`, or `software`) before starting your application; Pushrod then leaves the choice alone.
