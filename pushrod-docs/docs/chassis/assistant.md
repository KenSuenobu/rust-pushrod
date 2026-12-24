---
sidebar_position: 8
title: Working with an AI assistant
description: Chassis's command catalog names every designer command, with typed arguments and a JSON schema, so an AI assistant, a script, or a test can run it with data, through undo, and see what changed.
---

# Working with an AI assistant

An AI assistant, a script, or a test can't click menus or drag widgets. To drive Chassis it has to call each command **by name, with data**, and know which arguments each command takes. The **command catalog** gives it that. The catalog is the base the assistant features build on: the MCP server and its tools come later, and they run their commands through it.

The catalog lists every designer command. Each one has:

- a **name**, such as `form.add_widget`, `widget.set_property`, or `edit.undo`
- a **one-line description**
- a **JSON schema** of its arguments, derived from the command's typed argument struct

## The commands

| Name | Arguments | What it does |
|---|---|---|
| `form.create` | `name` | Adds an empty form to the project, as **Project ▸ Add Form…** does. |
| `form.open` | `name` | Opens a form of the project in the Designer. |
| `form.add_widget` | `type`, `x`, `y`; optional `width`, `height`, `name`, `container` | Places a widget on the open form, in the form or in a container. |
| `widget.set_property` | `widget`, `property`, `value` | Sets one property of a widget on the open form, as the inspector does. |
| `<menu>.<command>` | none | Runs a menu command, as its menu item does. |

Every command in the menus is in the catalog. Its name is the menu and the command, in lower case with underscores:

| Menu command | Catalog name |
|---|---|
| **File ▸ Save** | `file.save` |
| **Edit ▸ Undo**, **Edit ▸ Select All** | `edit.undo`, `edit.select_all` |
| **View ▸ Show Grid** | `view.toggle_grid` |
| **Form ▸ Align Left**, **Form ▸ Bring to Front** | `form.align_left`, `form.bring_to_front` |
| **Project ▸ Add Form…** | `project.add_form` |
| **Run ▸ SDL3** | `run.backend_sdl3` |
| **Help ▸ About Chassis** | `help.about` |

A menu command runs only when its menu item is enabled. For example, `edit.redo` is refused while there is nothing to redo.

### Arguments

`form.add_widget` takes:

- **`type`**: the palette name, such as `Button` or `Text Field`, or the registered name, such as `pushrod.button`. Case doesn't matter.
- **`x`, `y`**: the position in pixels, from the container's upper left-hand corner.
- **`width`, `height`** (optional): the size. When left out, the widget gets its type's own size, as when it is dropped from the palette.
- **`name`** (optional): the widget's name, such as `SaveButton`. When left out, the widget is numbered from its type, as `Button1`, `Button2`, and so on.
- **`container`** (optional): the name of the group box, frame, or panel to put the widget in. When left out, the widget goes on the form itself.

`widget.set_property` takes the widget's name (or the open form's name, for the form itself), the property's name, and the value. The value is JSON of the property's kind:

| Property kind | JSON value |
|---|---|
| true or false | `true`, `false` |
| whole number | `120` |
| number | `0.5` |
| text | `"Save"`, or a resource reference such as `"@strings.SAVE_TEXT"` |
| color | `"#336699"`, or `"#33669980"` with transparency |

## Running a command

`Catalog::run` takes a command's name and its arguments as a JSON object:

```rust
use chassis::commands::catalog::Catalog;
use serde_json::json;

let catalog = Catalog::new();
let outcome = catalog.run(
    state,
    ui,
    "form.add_widget",
    &json!({ "type": "Button", "x": 16, "y": 24 }),
)?;
```

`run` does three things, in this order:

1. **It checks the arguments.** The arguments must match the schema: no missing fields and no unknown ones. The widget type must be in the widget registry, the widget and property must exist, and the value must be of the property's kind. A widget of the type, made fresh, must also accept the value. When a check fails, nothing changes.
2. **It runs the command through undo.** `form.create`, `form.add_widget`, and `widget.set_property` are each one undo step. **Edit ▸ Undo**, or the `edit.undo` command, takes the step back, as it does for a change made with the mouse.
3. **It reports what changed.** The outcome lists each change. As JSON, it reads:

```json
{
  "command": "form.add_widget",
  "changes": [
    { "kind": "widget_added", "form": "ContactDialog", "name": "Button2", "type": "pushrod.button", "object": 3 }
  ]
}
```

| Change | What it holds |
|---|---|
| `form_created` | the new form's name |
| `form_opened` | the opened form's name |
| `widget_added` | the form, the new widget's name, its type, and its object number in the resource file |
| `property_changed` | the widget, the property, and its `old` and `new` values |
| `ran` | for a menu command, the undo step it made (`undo_step`), if any |

```mermaid
flowchart LR
    caller[Assistant, script, or test] -->|name and JSON| run[Catalog::run]
    run --> check[Check the arguments against the registry and the form]
    check -->|refused| error[Readable error, with a suggestion]
    check --> edit[Undoable edit]
    check --> menu[Menu command]
    edit --> undo[Undo stack]
    menu --> undo
    undo --> outcome[Outcome: what changed]
```

## Errors

An error says what was wrong. For a near miss, it also says what was probably meant:

| Asked for | Error |
|---|---|
| `form.add_widget` with `"type": "Buton"` | `` `Buton` is not a widget type; did you mean `Button`? `` |
| `form.add_widgte` | `` `form.add_widgte` is not a command; did you mean `form.add_widget`? `` |
| `widget.set_property` on `Buton1` | `` `Buton1` is not a widget on the open form; did you mean `Button1`? `` |
| `widget.set_property` with `"property": "txet"` | `` `txet` is not a property of `Button1`; did you mean `text`? `` |
| `"property": "enabled", "value": "yes"` | `` `widget.set_property`: `enabled` takes true or false, not "yes" `` |
| `form.add_widget` without `y` | `` `form.add_widget`: missing field `y` `` |
| `edit.redo` with nothing to redo | `` `edit.redo` cannot run now: its menu item is disabled `` |

A near miss is a name a few letters away: a letter left out, added, changed, or two letters swapped. Case doesn't count.

## Several commands as one undo step

`Catalog::run_group` runs several commands in order and records them as **one undo step**, under the name you give it:

```rust
use chassis::commands::catalog::{Catalog, Step};
use serde_json::json;

let steps = vec![
    Step {
        command: "form.add_widget".into(),
        arguments: json!({ "type": "Button", "x": 16, "y": 16, "name": "SaveButton" }),
    },
    Step {
        command: "widget.set_property".into(),
        arguments: json!({ "widget": "SaveButton", "property": "text", "value": "Save" }),
    },
];

Catalog::new().run_group(state, ui, "Add a Save button", &steps)?;
```

- A later step can use what an earlier one made, such as the new `SaveButton`.
- One **Edit ▸ Undo** takes the whole group back.
- If a step fails, the steps before it are taken back, nothing is recorded, and the error names the step: `` step 2: `colour` is not a property of `SaveButton`; did you mean `color`? ``
- A group can hold the edits (`form.create`, `form.add_widget`, `widget.set_property`) and `form.open`. Menu commands run on their own.

## Listing the catalog

`Catalog::entries` lists every command, and `Catalog::to_json` writes the list as JSON, one object per command with its `name`, `description`, and `input_schema`. This is the shape a tool list takes.
