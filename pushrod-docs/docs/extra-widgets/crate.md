---
sidebar_position: 2
title: The pushrod-extra-widgets crate
description: "Adding pushrod-extra-widgets to an application, registering its widgets under the extra. prefix, and the rules the crate follows."
---

# The pushrod-extra-widgets crate

`pushrod-extra-widgets` (crate `pushrod_extra_widgets`) holds Pushrod's larger and compound widgets. It sits beside the [standard widgets](../widgets) and depends only on the public APIs of `pushrod` and `pushrod-widgets`, like any third-party [widget library](../concepts/widget-libraries.md). Its one function, `register`, adds every extra widget to the widget registry under the `extra.` type-name prefix, so form files and Chassis load them by type name.

:::note Not released yet
The crate is in the workspace, built, tested, and documented, but not on crates.io: its first release is the extra-widgets MVP. Widgets are added one at a time, each with its own page in this section. So far: the [popover](popover.md) (`extra.popover`), the [drawer](drawer.md) (`extra.drawer`), the [command palette](command-palette.md) (`extra.command_palette`), the [breadcrumb bar](breadcrumb-bar.md) (`extra.breadcrumb_bar`), the [drag value](drag-value.md) (`extra.drag_value`), the [property grid](property-grid.md) (`extra.property_grid`), the [log view](log-view.md) (`extra.log_view`), and the [rich text view](rich-text-view.md) (`extra.rich_text_view`).
:::

![Left: the application depends on pushrod-widgets and pushrod-extra-widgets, which both depend on the pushrod core. Right: a widget registry listing pushrod.button and pushrod.list_view next to extra.tree_view, extra.property_grid, and extra.drawer](/img/screenshots/extra-widgets-crate.png)

```mermaid
flowchart LR
    App[Application] --> Std["pushrod_widgets::register<br/>(pushrod. names)"]
    App --> Ext["pushrod_extra_widgets::register<br/>(extra. names)"]
    Std --> Reg[(WidgetRegistry)]
    Ext --> Reg
    Form[Form file] --> Load["engine.load_form"]
    Reg --> Load
    Load --> Tree[Widget tree]
```

## Adding it

In a workspace checkout, depend on it by path next to the core, the standard widgets, and a backend:

```toml title="Cargo.toml"
[dependencies]
pushrod = { path = "../rust-pushrod" }
pushrod-widgets = { path = "../rust-pushrod/pushrod-widgets" }
pushrod-extra-widgets = { path = "../rust-pushrod/pushrod-extra-widgets" }
pushrod-sdl2 = { path = "../rust-pushrod/pushrod-sdl2" }
```

## Registering the widgets

Register the standard widgets first, then the extra widgets, then load forms:

```rust checked title="src/forms.rs"
use pushrod::engine::Engine;
use pushrod::error::Result;
use pushrod::form::{FormFile, FormHandle};

/// Registers the standard and extra widgets, then loads the form named `main`.
///
/// # Arguments
///
/// * `engine` - The engine whose registry receives the widgets and whose tree gets the form.
/// * `file` - The form file to load from.
///
/// # Returns
///
/// The loaded form, which maps the file's object numbers to widget IDs.
///
/// # Errors
///
/// Returns an error if the form uses a type name that is not registered, or a property is
/// missing or invalid.
pub fn load_main<S>(engine: &mut Engine<S>, file: &FormFile) -> Result<FormHandle> {
    let registry = engine.widget_registry();

    pushrod_widgets::register(registry);
    pushrod_extra_widgets::register(registry);

    engine.load_form(file, "main")
}
```

| Function | What it does |
|---|---|
| `pushrod_extra_widgets::register(&mut WidgetRegistry)` | Adds every extra widget under the `extra.` prefix: today [`extra.popover`](popover.md), [`extra.drawer`](drawer.md), [`extra.command_palette`](command-palette.md), [`extra.breadcrumb_bar`](breadcrumb-bar.md), [`extra.drag_value`](drag-value.md), [`extra.property_grid`](property-grid.md), [`extra.log_view`](log-view.md), and [`extra.rich_text_view`](rich-text-view.md); later `extra.tree_view` and the rest. It never adds a `pushrod.` name, so it never replaces a standard widget, and calling it twice is harmless. |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| (none) | Infrastructure only | `register(&mut WidgetRegistry)` |

The crate itself emits no events. Each extra widget documents its own events on its page; like every Pushrod widget, they can also receive application-defined custom events in `handle_event` and emit their own, and every internal action emits an engine event.

## Rules for the crate

- **Same look.** Flat fills, one-pixel borders, and text, following the [design philosophy](../design-philosophy.md): inverted when pressed or selected, dithered when disabled, a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.
- **Built from parts.** Compound widgets reuse standard widgets as [parts](../guides/composite-widgets.md) that applications can retrieve and restyle, rather than redrawing them.
- **Only public APIs.** Anything the crate needs that the core doesn't expose is a core issue, fixed in the core first.
- **Checked like the rest.** CI runs `cargo fmt`, `cargo clippy`, the tests, `scripts/check_docs.py` (a full doc header on every non-private item), and rustdoc on it. `scripts/check_widget_pages.py` fails when a module in `pushrod-extra-widgets/src/` has no page in this section.

## Planned

The order of work, the mockups, and every planned widget are in the [extra widgets roadmap](https://github.com/KenSuenobu/rust-pushrod/blob/main/docs/ROADMAP_EXTRA_WIDGETS.md). The next step adds each extra widget to the Pushrod Showcase ([#253](https://github.com/KenSuenobu/rust-pushrod/issues/253)), and the first widget is the popover ([#254](https://github.com/KenSuenobu/rust-pushrod/issues/254)).
