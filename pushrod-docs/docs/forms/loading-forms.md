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

## Reload a form in place

When the form file changes while the application runs, `Engine::reload_form(name, &file)` swaps the changed form into the window without rebuilding it, so what the user typed stays:

```rust
let reload = engine.reload_form("main", &changed_file)?;
let form = reload.handle().clone(); // use this handle from now on

println!(
    "{} kept, {} added, {} removed",
    reload.kept().len(),
    reload.added().len(),
    reload.removed().len()
);
```

The form must have been loaded by this engine (`load_form`, `load_form_into`, or `load_resource_form`). Every object of the new form is matched to a widget of the loaded form **of the same type**: by the name of its ID symbol first, and by its object number otherwise.

```mermaid
flowchart TD
    object["Object of the new form"] --> name{"An old widget has the same<br/>ID symbol name and type?"}
    name -->|yes| kept["Kept: the same widget and WidgetId"]
    name -->|no| number{"An unmatched old widget has the same<br/>object number and type?"}
    number -->|yes| kept
    number -->|no| added["Added: built from the form"]
    kept --> diff["Only what the file changed is applied"]
    old["Old widget that nothing matched"] --> removed["Removed; focus moves on"]
```

| The widget is | What happens |
| --- | --- |
| **Kept** (matched) | It is the same widget, with the same `WidgetId`: its text, checked state, selection, scroll offset, expanded state, focus, and callbacks stay. Only what the file changed is applied: a property whose value differs from the old file's, its position, size, flags, anchors, layout, and its place among its siblings. |
| **Added** | It is built from the form, as loading builds it. It has no callbacks, unless an earlier reload removed a widget with the same ID symbol name: then it gets that widget's callbacks back. |
| **Removed** | It is removed from the window. If it, or a widget inside it, had the keyboard focus, the focus moves to the nearest widget of the form that can take it: the next one after where it was, or else the one before. |

So a property the file did not change keeps its running value, and a property the file did change takes the file's value, even over something typed.

A widget that only reads a property when it is created can't take a change to that property. Such a widget is **replaced**: the old one is listed in `removed()`, the new one in `added()`, and the new one gets the old one's callbacks.

`FormReload` is the result:

| Method | Returns |
| --- | --- |
| `handle()` | The form's new `FormHandle`, with the object numbers and names of the new file |
| `kept()`, `added()`, `removed()` | The widgets, each with its `id` and its ID symbol `name` |
| `unbound_events()` | For each added widget that has an ID symbol: the events no callback is registered for (`widget`, `name`, `event`) |

The reload is **all or nothing**, like loading: the whole new form is built before the window is touched, so a file that can't be loaded returns the error of `load_form` and leaves the window, and the form in it, unchanged. A name no loaded form has is an `Error::FormFile`.

The form's stored validation is replaced only when the file changed it. Custom checks given with `Engine::register_check` are bound again; checks bound with `FormValidation::bind_custom` must be bound again. When the same form is loaded twice, the one loaded first is reloaded.

A tool can ask a running application to do this through the [devtools agent](../guides/devtools.md#reload-a-form): that is how [Chassis hot reload](../chassis/hot-reload.md) works.

## See also

- [Form file format](./form-file-format.md): the file this page loads.
- [Devtools](../guides/devtools.md#reload-a-form): reload a form of a running application from another program.
- [Generate ID constants](./generate-id-constants-from-a-form-file.md): names for the object numbers.
- [Widget registry and factory](./widget-registry-and-factory.md): how a type name becomes a widget.
