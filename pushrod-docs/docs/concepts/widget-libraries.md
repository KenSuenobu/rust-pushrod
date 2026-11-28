---
sidebar_position: 3
title: Widget libraries
---

# Widget libraries

Pushrod separates the core from the widgets:

| Crate | Role |
|---|---|
| `pushrod` | The core: engine, widget tree and IDs, events and callbacks, input types, the `Backend` and `Painter` traits, and the `paint` helpers. It has no SDL dependency. The only widget it contains is the window's `RootWidget`. |
| `pushrod-widgets` | The standard widget set: simple, flat, and predictable, following the [design philosophy](../design-philosophy.md). |
| `pushrod-sdl2` | The SDL2 [backend](../platforms/backends.md). A widget library never depends on it; only applications do. |
| `pushrod-extra-widgets` | Larger and compound widgets (pickers, tree view, property grid, panels, dialogs), built only on the public APIs of `pushrod` and `pushrod-widgets`. `pushrod_extra_widgets::register` adds them under the `extra.` prefix. In the workspace, not released yet: see [The pushrod-extra-widgets crate](../extra-widgets/crate.md). |

`pushrod-widgets` uses only the core's public API. Anything it does, another crate can do too, so the look of an application isn't fixed by the core.

## How a library plugs in

Every widget library exposes a `register(&mut WidgetRegistry)` function that adds its widgets under its own type-name prefix (`pushrod.` for the standard set, `acme.` for the example below). An application, or Chassis, calls each library's `register` on the engine's registry, then loads forms by type name. A name registered again replaces the earlier constructor, so the last library registered wins.

```mermaid
flowchart LR
    App[Application] --> Std["pushrod_widgets::register"]
    App --> Ext["acme_widgets::register<br/>(adds acme.rating)"]
    App --> Rep["acme_widgets::register_replacements<br/>(replaces pushrod.button)"]
    Std --> Reg[(WidgetRegistry)]
    Ext --> Reg
    Rep --> Reg
    Form[Form file] --> Load["engine.load_form"]
    Reg --> Load
    Load --> Tree[Widget tree]
```

The example library in [`examples/widget-library/`](https://github.com/KenSuenobu/rust-pushrod/tree/main/examples/widget-library) (crate `acme-widgets`) shows both ways of working with the standard set. It depends on `pushrod` alone; its tests load a form that mixes standard widgets with its own.

## Extending the standard widgets

Add a crate (or a module in your application) that depends on `pushrod`, and on `pushrod-widgets` if it reuses or wraps standard widgets, and defines new widgets alongside the standard ones: a tree view, a graph view, a chart. They live in the same widget tree, use the same IDs, emit the same kinds of events, take keyboard focus, and work with the same callbacks. See [Creating widgets](../guides/creating-widgets.md).

The example's new widget is `Rating` (`acme.rating`), a row of stars. Like a standard widget it sets `Behavior::FOCUSABLE` so Tab reaches it, declares the events it wants with `set_event_mask`, and emits `ValueChanged`, so `on_value_change` callbacks run for it. Its registration declares its events too, so a designer can list them:

```rust
pub fn register(registry: &mut WidgetRegistry) {
    registry.register_with_events("acme.rating", RATING_EVENTS, |p| {
        let max = rating_max(p)?;
        let mut w = Rating::new(max);

        if let Some(value) = p.get_int("value") {
            w.set_value(u8::try_from(value).unwrap_or(u8::MAX));
        }

        Ok(Box::new(w))
    });
}
```

## Replacing the standard widgets

A crate can depend on `pushrod` alone and provide its own complete widget set: drop shadows, gradients, rounded corners, animation, or 3D containers. The core doesn't care how a widget paints its texture, as long as it draws only when invalidated. An application chooses which widget library to use in its `Cargo.toml`, and can mix libraries in one window.

A replacement library can register the **standard type names**. Forms saved with the standard widgets then load with the library's look, without changing the form files. The example's `ShadowButton` (a drop shadow, a gradient face, rounded corners) is registered as `pushrod.button`:

```rust
pub fn register_replacements(registry: &mut WidgetRegistry) {
    registry.register_with_events("pushrod.button", CLICKED, |p| {
        let label = p
            .get_text("text")
            .ok_or_else(|| Error::property("text", "required text property is missing"))?;

        Ok(Box::new(ShadowButton::new(label)))
    });
}
```

Register the standard set first and the replacements after it:

```rust
let mut engine: Engine<Log> = Engine::new(size(320, 200), 30);
let registry = engine.widget_registry();

pushrod_widgets::register(registry);
acme_widgets::register(registry);
acme_widgets::register_replacements(registry);

let form = engine.load_form(&file, "main")?;
```

To save forms that contain the library's widgets, the library also offers `register_form_types(&mut FormWriter)`, which tells the writer the type name each widget is saved as (`acme.rating`, and `pushrod.button` for `ShadowButton`).

The standard widgets stay simple on purpose. If you want something more graphically ambitious, build it as its own crate rather than changing `pushrod-widgets`.

## What a widget library relies on

- The `Widget` trait and `WidgetCore` (`pushrod::widget`)
- Events and the event context (`pushrod::event`)
- The `paint` helpers and the `Painter` trait (no SDL2 types)
- The input types (`pushrod::input`: `Key`, `Modifiers`, `MouseButton`)

A widget library depends on `pushrod` only, so it works with every [backend](../platforms/backends.md). Its tests can use the `HeadlessBackend` and need no display.

If a widget library needs something the core doesn't expose, that's a core issue: open one, rather than working around it.
