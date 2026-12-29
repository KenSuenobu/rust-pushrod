---
sidebar_position: 19
title: Registry
description: Registers every standard widget that can be built from properties alone under the pushrod. prefix.
---

# Registry

`register` (module `pushrod_widgets::registry`, also `pushrod_widgets::register`): adds the standard widgets to a `WidgetRegistry` so form files can create them by type name. It is not a widget itself. For how the registry works, see [Widget registry and factory](../forms/widget-registry-and-factory.md).

## Using it

```rust checked title="src/main.rs"
use pushrod::registry::{Properties, WidgetRegistry};

fn main() {
    let mut registry = WidgetRegistry::new();

    pushrod_widgets::register(&mut registry);

    let ok = registry
        .create("pushrod.button", &Properties::new().with_text("text", "OK").with_int("width", 80))
        .unwrap();

    assert_eq!(ok.get_size().w, 80);
}
```

## Registered type names

Every type also accepts `x`, `y`, `width`, `height`, `hidden`, and `color`.

| Type name | Properties |
|---|---|
| `pushrod.button` | `text` |
| `pushrod.check_box` | `text`, `checked` |
| `pushrod.radio_button` | `text`, `checked` |
| `pushrod.switch` | `text`, `checked` |
| `pushrod.text` | `text` |
| `pushrod.boxed_label` | `text` |
| `pushrod.group_box` | `title` |
| `pushrod.glyph_button` | `glyph` (one character) |
| `pushrod.image` | `path` |
| `pushrod.icon` | `path`, `text` (the caption, optional), `selected_image` (optional) |
| `pushrod.image_button` | `image` (path), `text` (optional) |
| `pushrod.link_label` | `text`, `target` (a URL, optional), `visited` |
| `pushrod.progress_bar` | `max` (default 100), `value` |
| `pushrod.spinner` | `running`, `hide_when_stopped` |
| `pushrod.slider` | `min` (default 0), `max` (default 100), `step`, `value`, `vertical` |
| `pushrod.separator` | `vertical` |
| `pushrod.text_field` | none |
| `pushrod.frame` | none |
| `pushrod.panel` | none |
| `pushrod.list_view` | `items` (one row per line), `selection_mode` (`single`, `range`, or `multiple`), `row_height`, `sample_rows` (one row per line, cells separated by tabs; shown instead of `items`) |
| `pushrod.table_view` | `columns` (titles separated by commas; default `Name, City, Email`), `selection_mode`, `row_height`, `header_height`, `sample_rows` |
| `pushrod.tab_view` | `pages` (one tab title per line) |
| `pushrod.scroll_bar` | `vertical` (default `true`), `value`, `page_size`, `step` |
| `pushrod.validation_summary` | `title` (optional) |
| `pushrod.spacer` | none: an empty widget with a stretch of 1, which takes the spare space in a row or column (`Spacer::stretch()`) |

## Notes

- A missing required property (for example `text` on a button) is an `Error::Property`, not a panic.
- Widgets that need code, not data (`CustomPaint`), or that are built from other widgets (`Container`, `Alert`) are not registered. `UNREGISTERED` in `pushrod_widgets::registry` lists every other public widget type that is left out, with the reason, and a test fails when a public widget type is in neither place.
- Calling `register` again, or registering one of these names afterward, replaces the constructor, so another library can restyle a standard widget for existing forms.
