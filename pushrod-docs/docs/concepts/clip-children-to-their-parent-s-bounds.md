---
sidebar_position: 12
title: Clip children to their parent's bounds
---

# Clip children to their parent's bounds

A child never draws or receives the pointer outside its parent. A widget's **visible rectangle** is its own rectangle intersected with each of its ancestors' rectangles, in window coordinates.

```mermaid
flowchart LR
    A["Child rectangle"] --> I["Intersect with parent"]
    I --> G["Intersect with grandparent"]
    G --> V["Visible rectangle"]
    V --> B["Blit: cropped source and destination"]
    V --> H["Hit test: pointer must be inside"]
```

## Rules

- **Drawing.** `draw_loop` copies only the visible part of each widget's cached texture. `Backend::draw_widget(id, source, dest)` receives the cropped `source` (relative to the widget's corner) and `dest` (window coordinates), which are the same size. A widget with no visible part is not blitted. Widgets are still painted once into their texture; clipping costs no repainting. A widget painted into its parent's texture (see [Layers and invalidation](layers-and-invalidation.md)) is clipped the same way while it is painted.
- **Input.** `WidgetCache::widget_at(x, y)` tests the visible rectangle, so the cropped part of a child does not catch the pointer, and whatever is underneath it does.
- **Scrolled children.** A widget that scrolls its children, such as a [Container](../widgets/container.md)'s content, crops them the same way: each child is drawn at its origin less the [child offset](widget-tree-and-ids.md#content-coordinates), and only the part inside the viewport is copied or can be clicked.
- **Overlays opt out.** A widget with `Behavior::OVERLAY` (menus, tooltips, pop-ups) is not clipped by its ancestors. Its own children are still clipped to it.
- **Overlays are drawn last.** An overlay is also taken out of its place in the drawing order: it is drawn, with its children, after every widget that is not an overlay, and `widget_at` finds it first. So an open [menu](../widgets/menu-bar-and-menus.md) covers widgets that were added after its menu bar. Overlays keep their order among themselves, and an overlay inside another (a submenu) is above it. Inside a [modal dialog](../forms/modal-dialogs.md), overlays are above the rest of that dialog.

## Asking for the visible rectangle

```rust checked
use pushrod::cache::WidgetCache;
use pushrod::geometry::{Rect, point, size};
use pushrod::root_widget::RootWidget;
use pushrod::widget::Widget;

fn main() {
    let mut cache = WidgetCache::new();

    cache.add(Box::new(RootWidget::new(size(100, 100))));

    let mut child = RootWidget::new(size(30, 30));

    child.set_origin(point(90, 80));

    let id = cache.add_child(0, Box::new(child));

    // Only the 10 x 20 pixels inside the window remain.
    assert_eq!(cache.visible_rect(id), Some(Rect::new(90, 80, 10, 20)));
}
```

`visible_rect` returns `None` when the widget does not exist or none of it is visible.

## Marking an overlay

```rust checked
use pushrod::geometry::size;
use pushrod::root_widget::RootWidget;
use pushrod::widget::{Behavior, Widget};

fn main() {
    let mut popup = RootWidget::new(size(80, 20));

    popup.set_behavior(Behavior::OVERLAY);

    assert!(popup.behavior().contains(Behavior::OVERLAY));
}
```

See `examples/clipping.rs` (`cargo run --example clipping`) for a panel, a child that sticks out, and an overlay pop-up. Related: [Widget tree and IDs](widget-tree-and-ids.md), [Drawing](drawing.md), [Widget behavior flags and visual states](widget-behavior-flags-and-visual-states.md).
