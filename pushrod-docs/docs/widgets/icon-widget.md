---
sidebar_position: 18.97
title: Icon
description: A picture with a caption that a click selects and a double-click or Return activates, like an icon on a desktop.
---

# Icon

`IconWidget` (module `pushrod_widgets::icon_widget`): a picture with a caption underneath, for launchers, file views, and tool palettes. A click selects the icon and draws its caption inverted (white on a black box just behind the text). A double-click, or Return while the icon has the keyboard focus, activates it.

The picture is an image file, loaded once and cached by the backend like the [Image](image-widget.md) widget's. It is drawn at its own size, centered above the caption, and scaled down (keeping its aspect ratio) only when it does not fit. A file that cannot be loaded draws a crossed box instead of failing.

![The Icon page of the showcase: icons captioned "Disk A" (idle), "Disk B" (selected, with an inverted caption), "Disk C" (disabled), and a long caption cut short with an ellipsis, an icon to try, then an Alerts icon with a selected-state picture and an In memory icon whose picture is held in memory](/img/screenshots/showcase-page-icon.png)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Selected: click (Clicked)
    Selected --> Selected: click again (Clicked)
    Idle --> Selected: double-click (Clicked, Activated)
    Selected --> Selected: double-click or Return (Activated)
```

## Creating it

```rust checked title="src/launcher.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_widgets::icon_widget::IconWidget;

/// Adds a fictional disk icon that opens when it is activated.
pub fn build_icon(engine: &mut Engine<u32>) -> WidgetId {
    let disk = engine.add_widget(
        IconWidget::new("assets/icon-disk.png", "Disk A")
            .at(20, 20)
            .size(96, 80),
    );

    // A double-click, or Return while the icon has the keyboard focus.
    engine.on_activate(disk, |opened, _ui| *opened += 1);

    disk
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `IconWidget::new(path, caption)` | `&str`, `&str` | required | An icon showing the picture in the file at `path` with `caption` under it. It can take the keyboard focus and has a transparent background. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `96, 80` | Width and height in pixels. The caption takes the bottom of it. |
| `font(font)` | `Font` | default font | The caption's font. |
| `font_color(color)` | `Color` | black | The caption's color while the icon is not selected. |
| `selected(bool)` | `bool` | `false` | Starts the icon selected. |
| `selected_image(path)` | `impl Into<String>` | none | A picture drawn instead of the normal one while the icon is selected. |

## Selection

A click selects the icon. The widget does not deselect itself: an application that shows several icons clears the others with `set_selected(false)` when it hears `Clicked`, or clears them all when the user clicks the background.

## Methods

| Method | Does |
|---|---|
| `set_selected(selected)` / `is_selected()` | Selects or deselects the icon (no event is emitted), or reads the state. |
| `set_path(path)` / `path()` | Changes or reads the picture's file. |
| `set_selected_image(Some(path))` / `selected_image_path()` | Changes, clears (`None`), or reads the picture drawn while selected. |
| `set_caption(text)` / `caption()` | Changes or reads the caption. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Clicked { id, button, count }` | The left button is released over the icon; `count` is 2 for a double-click | `on_click(id, ..)` |
| `Activated { id }` | A double-click, or Return while the icon has the keyboard focus | `on_activate(id, ..)` |

A double-click emits `Clicked` (with `count` 2) and then `Activated`. Like every widget it can also receive application-defined custom events in `handle_event`.

## Pictures held in memory

A path can also be a key from `pushrod::image_data`, which holds encoded images in memory: `IconWidget::new(pushrod::image_data::register(png_bytes), "Disk")`. An image resource's `ImageHandle::key()` works the same way, and a form loaded with an **icon resource** gives the widget its picture, selected picture, and caption (see [Loading forms](../forms/loading-forms.md)). Registered as `pushrod.icon` in the [widget registry](./registry.md).

## Notes

- Drawn as in the design mockup: the picture centered above a caption; a selected icon's caption is white on a black box 3 pixels wider than the text on each side.
- A caption wider than the icon is shortened with an ellipsis, and the selection box never extends past the widget.
- A disabled icon is dithered by the core; a focused icon gets the core's dotted outline.

## Design credits

Inspired by: Desktop icons on TOS, the classic Mac Finder, AmigaOS Workbench, and Windows. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Selecting by dragging a rectangle around several icons.
