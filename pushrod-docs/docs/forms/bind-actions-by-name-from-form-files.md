---
sidebar_position: 10
title: Bind actions by name from form files
description: Give a widget in a form file an action name, and loading the form binds it to the registered action of that name. Names no action has are reported once.
---

# Bind actions by name from form files

A designer should be able to connect a button to `save` without a code change. Any object in a form file may carry an **`action`** property: the name of an [action](../events/actions-and-keyboard-shortcuts.md). When `Engine::load_form` loads the form, each widget with that property is bound to the registered action of the same name, so the action's label, enabled state, and checked state flow to it, and a click triggers it.

```mermaid
flowchart LR
    F["Form file: button with action = save"] -->|"load_form"| L[Loader]
    A["engine.add_action(Action::new('Save').named('save'))"] --> B
    L --> B{"Action named save?"}
    B -->|yes| Y["Widget bound; FormActionBound"]
    B -->|no| N["Name reported once; FormActionUnbound"]
```

## Name an action, then load

Give the action its name with `Action::named`, and register it **before** loading the form.

```rust checked title="src/main.rs"
use pushrod::action::Action;
use pushrod::engine::Engine;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property};
use pushrod::geometry::size;

fn main() {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));
    let mut button = ObjectRecord::new("pushrod.button");

    button.width = 60;
    button.height = 24;
    button
        .properties
        .push(Property::named("text", FormValue::Text("Save".into())));
    button
        .properties
        .push(Property::named("action", FormValue::Text("save".into())));
    file.add_object(Some(root), button);
    file.add_form("main", root);

    let mut engine: Engine<u32> = Engine::new(size(320, 200), 30);

    pushrod_widgets::register(engine.widget_registry());

    let save = engine.add_action(Action::new("Save").named("save"));

    engine.on_action(save, |saved, _ui| *saved += 1);

    let form = engine.load_form(&file, "main").expect("the form is valid");
    let (button, name) = form.action_names()[0].clone();

    assert_eq!(name, "save");
    assert_eq!(engine.actions().bound_action(button), Some(save));
    assert!(form.unbound_actions().is_empty());
}
```

The runnable version is `pushrod-widgets/examples/form.rs`: `cargo run -p pushrod-widgets --example form`.

## Names no action has

A name with no registered action is **reported once**, however many widgets carry it, and the widgets stay unbound. The load itself still succeeds.

| Where | What |
| --- | --- |
| `form.unbound_actions()` | The unknown names, each once, in the order first met |
| `EngineEvent::FormActionUnbound { form, name }` | One per unknown name |
| `EngineEvent::FormActionBound { form, widget, action }` | One per widget that was bound |

Both events are queued after `FormLoaded`. Actions registered after the load are not bound to a form that was already loaded; bind those with `engine.bind_widget(action, widget)`.

## See also

- [Loading forms](./loading-forms.md): the loader and the form handle.
- [Actions and keyboard shortcuts](../events/actions-and-keyboard-shortcuts.md): defining actions.
- [Engine events](../events/engine-events.md): every event the engine queues.
