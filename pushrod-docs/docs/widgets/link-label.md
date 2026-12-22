---
sidebar_position: 12
title: Link Label
description: Underlined text in the link color that activates on a click, Return, or Space, and can open a URL.
---

# Link Label

`LinkLabel` (module `pushrod_widgets::link_label`): clickable text that looks like a link. Use it for secondary actions such as "Learn more" or "Forgot password?", which read better as links than as buttons. The text is underlined and drawn in the link color; the pointer becomes a hand over it, and with the keyboard focus it has a dotted outline.

![A Link Label page: a link with a URL target, a link without one, a visited link, and a link that is never marked visited](/img/screenshots/showcase-page-link-label.png)

## Creating it

```rust checked title="src/dialog.rs"
use pushrod::engine::Engine;
use pushrod_widgets::link_label::LinkLabel;

/// A fictional sign-in dialog: "Learn more" opens a web page, while "Forgot password?" only runs
/// the application's own callback.
pub fn sign_in_links(engine: &mut Engine<u32>) {
    let more = engine.add_widget(
        LinkLabel::with_target("Learn more", "https://example.com/docs").at(20, 20),
    );
    let forgot = engine.add_widget(LinkLabel::new("Forgot password?").at(20, 50).size(150, 20));

    // Runs before the browser opens; calling `ui.cancel_open_url()` here would stop it.
    engine.on_activate(more, |count, _ui| *count += 1);
    engine.on_activate(forgot, |count, _ui| *count += 1);
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `LinkLabel::new(text)` | text | required | A link without a target. |
| `LinkLabel::with_target(text, url)` | text, URL | required | A link that opens `url` in the system browser. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `150, 20` | Width and height in pixels. |
| `font(font)` / `font_color(color)` | `Font` / `Color` | default font, link blue | The text's font and unvisited color. |
| `track_visited(track)` | `bool` | `true` | Whether activating the link marks it visited. |

## Methods

| Method | Does |
|---|---|
| `get_text()` / `set_text(text)` | The text; setting it invalidates the widget. |
| `target()` / `set_target(target)` | The URL opened on activation (`None` for none). |
| `is_visited()` / `set_visited(visited)` | Whether the link is drawn in the visited color. |
| `activate(ctx)` | Activates the link as a click would. |

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Activated { id }` | The link is clicked, or **Return** or **Space** is pressed while it has the focus | `engine.on_activate(id, ..)` |

It also re-emits `PointerPressed`, `PointerReleased`, `PointerEntered` and `PointerExited`, so `on_press`, `on_release` and `on_hover` work as they do for a Button. Like every widget it can still receive application-defined custom events in `handle_event`.

### Opening a URL

With a target, the link asks the engine to open the URL in the system browser (through the backend's `open_url`). The engine does it **after** the `on_activate` callbacks have run, so a callback can stop it by calling `ui.cancel_open_url()`, for example to ask the user first or to open the page in the application. A failure to open the URL is logged as a warning. A link without a target only emits `Activated`.

## Notes

- Once activated, a link is drawn in the visited color. Turn that off with `track_visited(false)`, or set it yourself with `set_visited`.
- The pointer shows as `PointerShape::Link` (a hand) over the whole widget.
- The background is transparent until set with `set_color`. A color set for a state with `set_style` overrides the link and visited colors.
- A screen reader announces it as a button named by its text.
- Registered as `pushrod.link_label` with properties `text`, `target` (optional), and `visited`.

## Design credits

Inspired by: Link labels in Windows, Qt, and GTK. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

Theming of the link colors (see the [roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTENSIBLE_WIDGET_LIBRARY.md)).
