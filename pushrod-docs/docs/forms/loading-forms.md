---
sidebar_position: 5
title: Loading forms
description: Build a form from a form file with Engine::load_form, find its widgets by object number or symbol name through a FormHandle, and attach callbacks without rebuilding the UI in code.
---

# Loading forms

A form file stores the widgets of a window. Your code does not rebuild them: it **loads** the form and **attaches callbacks**. `Engine::load_form(&file, "main")` creates every widget through the [widget registry](./widget-registry-and-factory.md), applies its properties, and returns a `FormHandle` that maps the file's object numbers to widget IDs.

```mermaid
flowchart LR
    F["Form file (FormFile)"] -->|"load_form(file, name)"| L[Loader]
    R["Widget registry"] -->|"create(type, properties)"| L
    L -->|"widgets added to the tree"| W[Widget tree]
    L --> H["FormHandle: object number and name to WidgetId"]
    L -->|"FormLoaded"| E["Engine event"]
    H -->|"form.id(OK)"| C["on_click(id, callback)"]
```

## Load a form

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::geometry::size;

/// The object number of the OK button, as an ID constant.
const OK: u32 = 1;

fn main() {
    // Normally the file is read from disk with `FormFile::from_bytes`.
    let mut file = FormFile::new();
    let mut panel = ObjectRecord::new("pushrod.panel");

    panel.width = 200;
    panel.height = 80;

    let root = file.add_object(None, panel);
    let mut button = ObjectRecord::new("pushrod.button");

    button.width = 60;
    button.height = 24;
    button
        .properties
        .push(Property::named("text", FormValue::Text("OK".into())));
    file.add_object(Some(root), button);
    file.add_form("main", root);
    file.add_symbol(SymbolKind::Id, OK, "OK_BUTTON");

    let mut engine: Engine<u32> = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());

    let form = engine.load_form(&file, "main").expect("the form is valid");
    let ok = form.id(OK).expect("the form has an OK button");

    engine.on_click(ok, |clicks, _ui| *clicks += 1);
    assert_eq!(form.named("OK_BUTTON"), Some(ok));
}
```

The runnable version is `pushrod-widgets/examples/form.rs`: `cargo run -p pushrod-widgets --example form`.

`Engine::widget_registry()` starts empty. Register the standard widgets with `pushrod_widgets::register`, and any of your own types, **before** loading.

## The form handle

| Method | Returns |
| --- | --- |
| `form.root()` | The widget made from the form's root object |
| `form.id(number)` | The widget for a form-local object number (an ID constant), or `None` |
| `form.widget(main::OK_BUTTON)` | The widget for a generated [`FormIndex` constant](./generate-id-constants-from-a-form-file.md), or `None` |
| `form.named("OK_BUTTON")` | The widget for a name in the file's symbol table, or `None` |
| `form.action("save")` | The number of an action symbol, or `None` |
| `form.action_names()`, `form.unbound_actions()` | The widgets with an `action` name, and the names no action had: see [Bind actions by name](./bind-actions-by-name-from-form-files.md) |
| `form.name()`, `form.len()` | The form's name and how many widgets it created |

`Engine::load_form_into(parent, &file, name)` loads the form as a child of another widget (a tab page, a container) instead of the window's root.

Inside a callback, where you hold the widget tree but not the engine, call the loader directly with a registry of your own: `pushrod::form::loader::load(ui.widgets(), &registry, parent, &file, name)`. It builds the form the same way and returns the same handle. Chassis builds the form it designs this way.

A form designer that adds an object to a form already loaded builds just that object with `pushrod::form::loader::load_object(ui.widgets(), &registry, parent, &file, name, number)`, which applies the object's properties, geometry, and flags as `load` does (but not its children), and records the new widget with `handle.insert(number, id, Some("TextField1"))`. `handle.remove(number)` forgets it again. Chassis places widgets from its palette this way.

## What the loader applies

For each object, in this order:

1. The **named properties** are passed to the registered constructor (`text`, `value`, ...). An image property becomes a text property holding the image's name in the file's image pool. A property that refers to a **string resource** becomes the string's text. One that refers to an **image resource** becomes a key that draws the image's bytes from memory (`pushrod::image_data`), so replacing the image changes every widget that uses its ID. One that refers to an **icon resource** becomes its image's key and also gives the widget the icon's caption (`text`) and `selected_image`, unless the object sets those itself.
2. The record's **origin** is applied, and its **size** when the width or height is not zero (zero keeps the widget's own size).
3. **Behavior** and **state** flags replace the widget's flags when not zero (zero keeps what the constructor set).
4. The container's **layout** and the child's **layout parameters** are applied.

Once every widget is added, the form's stored **validators** are installed (`WidgetCache::set_validation`), with their messages looked up in the engine's resources. See [Form validation](../concepts/validation.md#form-files).

| Layout kind | Layout | Parameters |
| --- | --- | --- |
| `0` | None: children keep their positions | |
| `1` | `Column` (top to bottom) | spacing, a margin on every side, and the alignment across (all optional) |
| `2` | `Row` (left to right) | spacing, a margin on every side, and the alignment across (all optional) |
| `3` | `FormLayout` (label and field rows) | spacing, a margin on every side, column spacing, label alignment (default end), and the width below which labels go above their fields (`0` never; all optional) |

Alignment codes, in a layout or a child layout: `0` start, `1` center, `2` end, `3` fill; a negative alignment in a layout leaves the default. In a `FormLayout`, the child layout's grid cell gives each child's place: column `0` (span `1`) is a label, column `1` (span `1`) a field, and anything else a full-width row. The rows are built from the children in order: a label and the field after it are one row (`add_row`), a field alone is a row with no label (`add_field_row`), and anything else a full-width row. In other layouts the grid cell is stored and not applied yet. The object's `anchors` are applied as [`Anchors`](../concepts/autoresizing.md); `0` means none, and a value with unknown bits is rejected.

## Errors

Loading is **all or nothing**: every widget is built before any is added, so a failed load leaves the window as it was. Each error names the object and, when there is one, the property:

| Problem | Error |
| --- | --- |
| A damaged or inconsistent file, or an unknown form name | `Error::FormFile`, naming the form |
| A type that is not registered | `Error::FormFile`: `object 3 (acme.missing): widget type "acme.missing" is not registered` |
| A missing or wrong property | `Error::Property`: `text: object 2 (pushrod.button): required text property is missing` |
| An unknown layout kind or alignment code | `Error::FormFile`: `object 0 (pushrod.panel): unknown layout kind 99` |
| An unknown parent for `load_form_into` | `Error::UnknownWidget` |

## Engine event

A successful load queues `EngineEvent::FormLoaded { form, root, widgets }` after the `WidgetAdded` events of the form's widgets. See [Engine events](../events/engine-events.md).

Widgets with an `action` property are bound to the registered action of that name, which queues `FormActionBound` (and `FormActionUnbound` once per unknown name); see [Bind actions by name](./bind-actions-by-name-from-form-files.md).

## See also

- [Form file format](./form-file-format.md): the file this page loads.
- [Generate ID constants](./generate-id-constants-from-a-form-file.md): names for the object numbers.
- [Widget registry and factory](./widget-registry-and-factory.md): how a type name becomes a widget.
