---
sidebar_position: 6.5
title: Property bindings
description: Keep two widget properties in sync, one-way or two-way, without callbacks that copy values.
---

# Property bindings

Much callback code only copies one value to another: the slider's value shows in a label, the check box enables a field. A **property binding** declares that once, and Pushrod does the copying.

```mermaid
flowchart LR
    S["Source property<br/>slider.value"] -- "transform" --> T["Target property<br/>label.text"]
    T -. "transform_back<br/>(two-way only)" .-> S
```

## A slider bound to a label

```rust checked title="src/main.rs"
use pushrod::prelude::*;
use pushrod::registry::PropertyValue;
use pushrod_widgets::prelude::*;

fn main() {
    let mut engine: Engine = Engine::new(size(320, 80), 30);
    let slider = engine.add_widget(Slider::new(0.0, 100.0).value(40.0).at(10, 10).size(200, 24));
    let label = engine.add_widget(Text::new("").at(230, 12).size(80, 20));

    let binding = engine
        .bind(slider, "value", label, "text")
        .transform(|value| match value {
            PropertyValue::Float(number) => PropertyValue::Text(format!("{number:.0}")),
            other => other.clone(),
        })
        .build();

    // The label shows the slider's value from the start.
    assert_eq!(engine.widgets().get_as::<Text>(label).unwrap().get_text(), "40");

    // The label stops following; it keeps the text it has.
    assert!(engine.unbind(binding));
}
```

Run `cargo run -p pushrod-sdl2 --example bindings` to try one-way and two-way bindings in a window.

## Making a binding

`engine.bind(source, source_property, target, target_property)` returns a `BindingBuilder`. The property names are those `Widget::properties()` lists: see [Property introspection](../forms/property-introspection.md). Nothing is bound until `build()`.

| Method | Does |
|---|---|
| `transform(f)` | Converts each source value for the target. `f` is given a `&PropertyValue` and returns a `PropertyValue`, or an `Option` of one; `None` leaves the target as it is. |
| `two_way()` | Also copies changes of the target back to the source. |
| `transform_back(f)` | Converts each target value for the source, and makes the binding two-way. |
| `build()` | Makes the binding, copies the source's current value to the target, and returns the `BindingId`. |

Without a transform a value is copied as it is, so both properties must hold the same kind of value. A whole number is accepted where a fractional one is expected.

## Two-way bindings

A two-way binding with a `transform` usually needs the opposite `transform_back`. Return `None` for a value that can't be converted, such as a half-typed number:

```rust checked title="src/two_way.rs"
use pushrod::prelude::*;
use pushrod::registry::PropertyValue;

/// Keeps a slider and a text field showing the same number.
fn bind_number(engine: &mut Engine, slider: WidgetId, field: WidgetId) {
    engine
        .bind(slider, "value", field, "text")
        .transform(|value| match value {
            PropertyValue::Float(number) => PropertyValue::Text(format!("{number:.0}")),
            other => other.clone(),
        })
        .two_way()
        .transform_back(|value| match value {
            PropertyValue::Text(text) => text.parse().ok().map(PropertyValue::Float),
            _ => None,
        })
        .build();
}
```

## When values are copied

A binding looks at its source when the source reports a change:

- `EngineEvent::PropertyChanged`: a property set by name with `set_widget_property`, or by another binding.
- The events a widget emits when the user changes it: `ValueChanged`, `Toggled`, `TextChanged`, `SelectionChanged`, `EditingFinished`, `ViewportChanged`, `Resized`, `Moved`, `Shown`, `Hidden`, and the widget's own [custom events](./custom-events.md).
- The end of an [animation](../concepts/animation.md), not each of its steps.

The copy is made before the callbacks for that event run, so callbacks see both values in step. Bindings also work with [your own event loop](../guides/handling-events.md#two-ways-to-handle-events).

:::caution[Setters called directly are not seen]
`ui.get_mut::<Slider>(id)` followed by `set_value(5.0)` reports no change, so bindings do not copy it until the slider next reports one. Use `ui.set_widget_property(id, "value", &PropertyValue::Float(5.0))` for a bound property.
:::

The target is set by name, so it emits `PropertyChanged`, not `ValueChanged` or `TextChanged`: `on_value_change` and `on_text_change` callbacks on the target do not run.

## No infinite loops

Only a value that **really changed** is copied:

- A two-way binding never copies its own result back. A slider at 40.4 bound to a field showing "40" stays at 40.4.
- When several bindings form a circle, a change travels around it once. It never passes through the same binding twice, even if the transforms never agree.

## Binding from a callback

`ui.bind(..)` is `engine.bind(..)` for widgets created while the application runs: call it from a callback, and finish it with `build()`.

## Unbinding

`engine.unbind(id)`, or `ui.unbind(id)` in a callback, takes a binding out and returns `true` if it existed. Both properties keep their values. Removing either widget takes its bindings out too.

## Engine events and errors

| Engine event | Emitted when |
|---|---|
| `BindingAdded { binding, source, target }` | A binding was made. |
| `BindingRemoved { binding }` | A binding was taken out, by you or with one of its widgets. |
| `PropertyChanged { id, name }` | A binding copied a value that changed the receiving property. |
| `Error { error }` | The source widget or property does not exist, or the receiving widget refused a value (no such property, read only, or the wrong kind). The binding stays, and tries again at the next change. |

See [Engine events](./engine-events.md).
