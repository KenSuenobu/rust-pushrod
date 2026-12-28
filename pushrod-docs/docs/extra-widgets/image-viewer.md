---
sidebar_position: 9.6
title: Image viewer
description: "A picture in a scrolling view, with zoom to fit, fill, actual size, or a factor, and drag to pan."
---

# Image viewer

`ImageViewer` (module `pushrod_extra_widgets::image_viewer`, registered as `extra.image_viewer`) **shows a photo or diagram larger than its space** with zoom and pan. The standard [image widget](../widgets/image-widget.md) only fits or tiles; this one lets the user look closer.

![Three steps: the picture fitted in the view with a zoom bar (Fit, 100%); Ctrl+wheel zooms around the pointer to 200% (ZoomChanged(2.0)); and dragging pans, with a hand pointer](/img/screenshots/image-viewer.png)

- **The picture sits in a container**, so scroll bars appear when the zoomed picture is larger than the view. A picture smaller than the view is centered in it.
- **Zoom modes:** `ZoomMode::Fit` (the whole picture, as large as the view allows), `Fill` (as small as will cover the view), `Actual` (one picture pixel to one screen pixel, 100%), and `Factor(f)` (between 0.05 and 16).
- **Ctrl+wheel** (Cmd+wheel) zooms around the pointer, and `+` or `=` and `-` zoom around the middle of the view. The plain wheel pans (with Shift, sideways), and the arrow keys pan.
- **Drag** to pan; the pointer is a hand while the picture can be grabbed, and a closed hand while it is.
- **Double-click** toggles between fit and 100%, around the pointer.
- **Zoom bar:** `zoom_bar(true)` adds a bar under the view with a choice (Fit, Fill, 25%, 50%, 100%, 200%, 400%) and the zoom in percent. The choice is empty while the zoom is a factor it does not list.
- **Large pictures are drawn in tiles:** only the part that shows is drawn, in tiles of at most 2048 pixels of the picture on a side, so no single draw is larger than a graphics card's texture limit, however large the picture or the zoom.
- A picture that cannot be loaded is drawn as a crossed box.

```mermaid
flowchart LR
    W[Ctrl+wheel, + or -] --> Z[factor]
    D[double-click] --> Z
    B[zoom bar choice] --> Z
    M[zoom mode: fit or fill] --> Z
    Z --> T[visible tiles drawn]
    Z -- ZoomChanged --> P[application callbacks]
    G[drag, wheel, arrow keys] --> O[scroll offset] --> T
```

## Creating it

```rust checked title="src/viewer.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::image_viewer::{ImageViewer, ImageViewerCallbacks, ZoomMode};

/// The zoom the user chose.
#[derive(Debug, Default)]
pub struct Session {
    /// The zoom factor after the last change.
    pub zoom: f32,
}

/// Adds a viewer for a photo, with a zoom bar.
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
/// * `photo` - The path of the image file.
///
/// # Returns
///
/// The viewer's ID.
pub fn build(engine: &mut Engine<Session>, photo: &str) -> WidgetId {
    let viewer = ImageViewer::new(photo)
        .at(12, 12)
        .size(420, 300)
        .zoom_mode(ZoomMode::Fit)
        .zoom_bar(true);
    let id = engine.add_widget(viewer);

    engine.on_zoom_change(id, |session, _ui, _id, factor| session.zoom = factor);
    id
}
```

## Reading and setting the view

| Method | What it does |
|---|---|
| `new(image)` | a viewer of an image file (or an `image_data` key), 400 by 300, fitted, with no zoom bar |
| `zoom_mode(mode)` and `get_zoom_mode()` | how the picture is drawn; after the wheel or the keys zoom it, it is a `Factor` |
| `set_zoom_mode(mode)` | changes the mode, keeping the middle of the view where it is |
| `get_zoom()` | the factor the picture is drawn at, also for fit and fill |
| `set_zoom(factor)` and `zoom_at(factor, anchor)` | zoom to a factor around the middle, or around a point of the view |
| `offset()` and `scroll_to(offset)` | the scroll position, in pixels of the zoomed picture |
| `image()`, `set_image(image)`, and `image_size()` | the picture, and its size once drawn |
| `zoom_bar(bool)`, `set_zoom_bar(bool)`, and `has_zoom_bar()` | the bar under the view |

When registered by name, `extra.image_viewer` takes `image` (text), `zoom_mode` (`fit`, `fill`, `actual`, or `factor`), `zoom` (a factor, which wins over `zoom_mode`), and `zoom_bar` (bool).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ZoomChanged { id, factor }` | Zoom changed | `on_zoom_change(id, ..)` |

`ZoomChanged` is a [custom event](../events/custom-events.md); its callback comes from the `ImageViewerCallbacks` trait, implemented for `Engine`. It is posted when the factor changes for any reason: the user, the application, or a resize while the zoom is fit or fill. The first zoom, found when the picture is first drawn, is not a change.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Parts

`container` (the scrolling view and its scroll bars) and `zoom` (the bar's choice).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Image Viewer**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QGraphicsView image viewers, GTK GtkPicture in a scrolled window, macOS image views in Preview, KDE Gwenview. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
