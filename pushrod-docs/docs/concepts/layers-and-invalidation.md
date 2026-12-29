---
sidebar_position: 3
title: Layers and invalidation
---

# Layers and invalidation

Pushrod paints widgets into GPU textures and composes each frame by copying those textures to the screen. A texture saves repainting, but it costs GPU memory, and many small textures can be slower to copy than one larger one. Pushrod therefore redoes work only at the level that changed, and lets each widget say whether it wants a texture of its own.

## Cache hints

Every widget has a `CacheHint` (in `pushrod::cache`), set with `set_cache_hint` and read with `cache_hint`:

| Hint | What happens | Good for |
|---|---|---|
| `CacheHint::Own` | The widget keeps a texture of its own: a *repaint boundary*. Repainting it repaints nothing else, and moving it only copies its texture. | Widgets that change often, or are large. |
| `CacheHint::Parent` | The widget paints into the texture of the nearest ancestor that has one. It saves a texture, but any change to it repaints that whole texture. | Small widgets that rarely change. |
| `CacheHint::Auto` (the default) | Pushrod chooses (see below). | Almost everything. |

With `Auto`, a widget paints into its parent's texture when all of these hold; otherwise it keeps a texture of its own:

- It has no children.
- It is at most `AUTO_MAX_AREA` (256 by 64 pixels) in area.
- It is not animating, and has not been repainted for `AUTO_SETTLE_PASSES` (30) passes of the draw loop.
- Its parent does not scroll its children (a [container](../widgets/container.md)'s viewport, for example), so scrolling still only copies textures.

A merged widget that starts changing again gets its own texture back on the same frame. On the 148-widget benchmark gallery, `Auto` leaves 23 textures where giving every widget its own needs 149.

### Drawing order is kept

A widget can only paint into its parent's texture when the widget drawn just before it is in that texture too. Otherwise something drawn in between (a sibling with its own texture) would end up beneath it. In that case the widget keeps its own texture, even with `CacheHint::Parent`. Overlays (menus, pop-ups) and the root of each modal dialog always keep their own.

### What a shared texture cannot show

A few drawing calls can only be reproduced in a texture of the widget's own: making pixels transparent after drawing (`erase_rect`, or a transparent `fill`), a translucent fill, `wash`, `dither`, `dither_overlay`, and `image_inverted`. When a widget makes one of these calls while painted into a parent's texture (with `Auto` or `Parent`), it is given its own texture for good, and the frame is painted again before it is shown. A widget that has been disabled (drawn with a wash) therefore keeps its own texture.

```mermaid
flowchart TD
    A[Visible widget, in drawing order] --> B{Overlay, dialog root,<br/>or first in its layer?}
    B -- yes --> O[Own texture]
    B -- no --> C{Widget drawn just before<br/>is in the parent's texture?}
    C -- no --> O
    C -- yes --> D{Cache hint}
    D -- Own --> O
    D -- Parent --> P[Paint into the parent's texture]
    D -- Auto --> E{Leaf, small, settled,<br/>not scrolled, not animating?}
    E -- yes --> P
    E -- no --> O
```

## Invalidation levels

A change asks for one of three levels of work, `pushrod::widget::Invalidation`, from the least to the most:

| Level | When | What happens on the next frame |
|---|---|---|
| `Invalidation::Composite` | Only the position or visibility changed: `set_origin`, `set_hidden`, or a layout that moved a widget without resizing it. | The frame is composed again; the widget's texture is copied to its new place. Nothing is repainted. |
| `Invalidation::Paint` | The appearance changed: `set_color`, a new state, new text. | The widget is repainted into its texture. |
| `Invalidation::Layout` | The size, position, or text layout changed. | Its container lays it out again, then it is repainted. |

Ask for one with `widget.invalidate(level)`; `set_invalidated(true)` is the same as `Invalidation::Paint`. `widget.invalidation()` returns the highest level pending, or `None`.

A widget painted into its parent's texture has no texture to copy, so moving or hiding it repaints that texture instead. The same goes for any change to it: the whole texture it lives in is repainted.

## Texture memory budget

Textures of widgets that were not drawn on a frame (hidden widgets, a tab that is not selected) count against a budget, 256 MiB by default (`DEFAULT_TEXTURE_BUDGET`). After each frame, while the widgets' textures use more than the budget, the texture drawn least recently is freed, and `EngineEvent::TextureEvicted { id, bytes }` is emitted. The widget is repainted when it is next shown. Textures drawn on the current frame are never freed.

| Method on `WidgetCache` | Returns or does |
|---|---|
| `texture_count()` | How many widget textures are held. |
| `texture_memory()` | Their size in bytes, at four bytes per physical pixel. |
| `texture_budget()` / `set_texture_budget(Some(bytes))` | The budget; `None` for no limit. |
| `has_own_texture(id)` | Whether the widget was drawn from a texture of its own on the last frame. |

Whenever a visible widget moves from one texture to another, `EngineEvent::LayersChanged { own, merged }` is emitted once for that frame. See [Engine events](../events/engine-events.md).

## Example

```rust checked title="src/main.rs"
use pushrod::backend::headless::HeadlessBackend;
use pushrod::cache::{CacheHint, WidgetCache};
use pushrod::geometry::{point, size};
use pushrod::root_widget::RootWidget;
use pushrod::widget::Widget;

fn main() {
    let mut cache = WidgetCache::new();
    let mut backend = HeadlessBackend::new(size(200, 100));

    cache.add(Box::new(RootWidget::new(size(200, 100))));

    // A badge that moves around keeps its own texture; a caption joins the window's.
    let mut badge = RootWidget::new(size(40, 20));
    let mut caption = RootWidget::new(size(100, 20));

    badge.set_cache_hint(CacheHint::Own);
    caption.set_cache_hint(CacheHint::Parent);

    let caption = cache.add_child(0, Box::new(caption));
    let badge = cache.add_child(0, Box::new(badge));

    cache.draw_loop(&mut backend);
    assert!(cache.has_own_texture(badge));
    assert!(!cache.has_own_texture(caption));
    assert_eq!(cache.texture_count(), 2);

    // Moving the badge copies its texture to the new place; nothing is repainted.
    backend.painted.clear();
    cache.get_mut(badge).unwrap().set_origin(point(120, 60));
    assert!(cache.draw_loop(&mut backend));
    assert!(backend.painted.is_empty());
}
```

## Performance

The [benchmarks](../contributing/performance-benchmarks-and-budgets.md) report texture memory once the gallery has settled: `texture_bytes_per_widget`, `gallery_textures` (with `Auto`), and `gallery_textures_own` (every widget on `Own`, for comparison). All three are budgets, so a change that makes widgets hold more textures fails CI.

To keep frames cheap:

- Leave most widgets on `Auto`.
- Give a widget that changes on most frames (a clock, a meter, a caret blinking in a large editor) `CacheHint::Own`, so it never repaints what is around it.
- Move and hide widgets rather than repainting them: both only copy textures.
- Lower the budget with `set_texture_budget` on memory-poor systems with many hidden pages.

When only some textures change, the frame is redrawn only where they are: see [Dirty-rectangle redraw](dirty-rectangle-redraw.md).
