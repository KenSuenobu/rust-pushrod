---
sidebar_position: 18.8
title: Expander
description: A titled section that shows or hides its contents when its header is clicked, with a disclosure triangle; it resizes itself as it opens and closes.
---

# Expander

`Expander` (module `pushrod_widgets::expander`): a titled section that shows or hides its contents when its header is clicked. Advanced options clutter a dialog; hiding them behind a disclosure keeps the simple case simple.

It is a [composite widget](../guides/composite-widgets.md). It draws its own header (a triangle and the title) and has one part, a `Panel` named `"content"`, where you add the controls to show and hide.

![The Expander page of the showcase: an Advanced options expander, open, holding two check boxes, with a Save button below it](/img/screenshots/showcase-page-expander.png)

```mermaid
flowchart LR
    C["Click the header"] --> T["Toggle"]
    K["Space"] --> T
    M["Mnemonic (Alt+letter)"] --> T
    T --> R["Resized: header only,<br/>or header + content"]
    T --> H["Content hidden or shown<br/>(controls keep IDs and state)"]
    T --> E["Toggled"]
```

## Creating it

```rust checked title="src/options.rs"
use pushrod::engine::Engine;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::expander::Expander;

/// A fictional options form: advanced options behind an expander.
pub fn advanced_options(engine: &mut Engine) {
    let advanced = engine.add_widget(Expander::new("_Advanced options").at(20, 20).size(260, 90));

    // The content panel exists once the expander is in a window.
    let content = engine
        .widgets()
        .get_as::<Expander>(advanced)
        .and_then(Expander::content);

    if let Some(content) = content {
        engine.add_child_widget(content, CheckBox::new("Verbose log").at(8, 8).size(200, 20));
        engine.add_child_widget(content, CheckBox::new("Keep backups").at(8, 36).size(200, 20));
    }
}
```

Listen for changes with `engine.on_toggle(id, |state, ui, expanded| ..)`; `expanded` is the new state.

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `Expander::new(title)` | `impl Into<String>` | required | The text after the triangle. A `_` before a letter makes it the mnemonic. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | Upper left-hand corner, relative to the parent. |
| `size(w, h)` | `u32`, `u32` | `200, 122` | Width, and the height **when expanded** (header plus content). |
| `expanded(bool)` | `bool` | `false` | Starts expanded. |
| `font(font)` | `Font` | default font | The title's font. |
| `font_color(color)` | `Color` | black | The title's color. |

## Methods

| Method | Does |
|---|---|
| `is_expanded()` / `set_expanded(bool)` | The state. `set_expanded` resizes the expander and shows or hides the content; it emits no event. |
| `content()` | The content panel's ID (`None` before the expander is in a window). Add controls with `Engine::add_child_widget`. |
| `content_height()` / `set_content_height(h)` | The height of the content when it is shown, not counting the header. |
| `set_title(text)` / `get_title()` | The title. |
| `is_pressed()` | `true` while the mouse button is down on the header. |
| `toggle(ctx)` | Toggles as a click would, sliding the height, and emits `Toggled`. |

The header is `HEADER_HEIGHT` (22 pixels) tall.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md). Use `size` or `set_content_height` rather than `set_size` to change the height of an expander: it chooses its own height from its state.

## Parts

| Name | Type | Is |
|---|---|---|
| `"content"` | `Panel` | The area under the header. It takes the expander's color, sits inside its border, and is `content_height()` tall; hidden while collapsed. |

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::Toggled { id, checked }` | The header is clicked, Space is pressed while it has focus, or its mnemonic is used; `checked` is the new *expanded* state. | `engine.on_toggle(id, ..)` |
| `Event::FocusGained` / `FocusLost { id }` | Keyboard focus moves to or from it. | `engine.on_focus_change(id, ..)` |

## How it responds

- **Click** the header (the triangle, the title, or the space beside them), **Space** while it has keyboard focus, or **Alt plus the mnemonic letter** toggles it.
- Collapsed, the expander is as tall as its header and the content is hidden. Expanded, it is as tall as its header plus its content.
- A click, Space, or the mnemonic **slides** the height to its new value over 180 ms with ease-out, by [animating](../concepts/animation.md) the `height` property; the content stays visible until a collapsing expander is down to its header. `is_expanded` and `Toggled` report the new state at once. With `engine.set_reduced_motion(true)` it resizes at once.
- Hidden content is not drawn, receives no mouse events, and is skipped by the Tab key. The controls in it are only hidden, never removed, so they keep their IDs, values, and callbacks.
- It is drawn on a light gray background (`expander::BACKGROUND`) with a one-pixel gray border; `set_color` changes the background, and the content follows it. A style's `border_color` recolors the border, and `border_width: Some(0)` removes it, for flat sections stacked in a side panel. A check box or other control inside is white until you give it the same color with `set_color`.
- While the mouse button is held down on the header it is drawn inverted: filled black, with the triangle and title in white.

## Notes

- **Following siblings.** Changing the expander's height marks the layout of its parent as needing work. When the parent has a layout, such as a `Column`, the widgets after the expander move up and down with it. Without one, move them yourself in the `Toggled` callback.
- Collapsing while the keyboard focus is on a control inside the content clears the keyboard focus, as the control is no longer visible.
- Setting `expanded` through the property list (`engine.set_widget_property(id, "expanded", ..)`) works like `set_expanded`: it resizes the expander at once, without animating, and emits no `Toggled`.

## Try it

`cargo run -p pushrod-widgets --example expander` drives a form with an expander headlessly and prints where the button under it ends up. The Pushrod Showcase has an Expander page: `cargo run -p pushrod-showcase`.

## Design credits

Inspired by: Disclosure triangles on the Mac; GTK expanders. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
