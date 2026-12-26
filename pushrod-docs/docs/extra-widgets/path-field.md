---
sidebar_position: 4.99
title: Path field
description: "A text field for a file or folder path, with a Browse button, drop support, and a missing-path mark."
---

# Path field

Settings and import screens often ask for a path. A bare text field invites typos; a bare button hides the path. `PathField` (module `pushrod_extra_widgets::path_field`, registered as `extra.path_field`) is both: a [text field](../widgets/text-field.md) and a `…` button that opens the [file chooser](../widgets/file-chooser.md) at the current path.

![A folder field in four states: idle, showing /home/user/projects beside a button; the button inverted while the chooser is open; a dotted outline around the field while a folder is dragged over it; and, for a path that does not exist, the line "Folder not found" under the field](/img/screenshots/path-field.png)

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Idle: type or drop a path (PathChanged)
    Idle --> Browsing: button
    Browsing --> Idle: choose (PathChanged)
    Browsing --> Idle: cancel
```

## Creating one

```rust checked title="src/output.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::path_field::{PathField, PathFieldCallbacks, PathKind};
use std::path::PathBuf;

/// Adds a field for the folder to export to.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the chosen folder.
pub fn build(engine: &mut Engine<PathBuf>) {
    let output = engine.add_widget(
        PathField::new()
            .kind(PathKind::Folder)
            .must_exist(true)
            .at(70, 14),
    );

    engine.on_path_change(output, |chosen, _ui, _id, path| *chosen = path);
}
```

| Method | Does |
|---|---|
| `kind(PathKind)` | `Open` (the default) for a file that exists, `Save` for a name to save under, `Folder` for a folder. It sets which chooser the button opens. |
| `path(path)`, `set_path(path)` | Sets the path. No event is emitted. |
| `get_path()` | The path; empty while there is none. |
| `filters("*.png, *.bmp")` | The files the chooser lists and completion offers. A typed or dropped path is not held to them. |
| `must_exist(true)` | Marks a path with nothing there. |
| `is_missing()` | Whether the path is marked. |
| `completion(true)` | Completes names while typing. |
| `at`, `size` | Position and size. The default is 244 by 44. |

## Using it

| Input | What happens |
|---|---|
| Type in the field | The path changes with each character. |
| Press the `…` button | Opens the chooser in the field's kind, at the current path. It lists the path if that is a folder; otherwise the nearest folder above it, with the path's last part as the name. A `Folder` field leaves the name empty, so **Choose** takes the folder listed. |
| Drop a file or folder on the field or button | Takes the first one that suits the kind: a folder for `Folder`, anything but a folder otherwise. |

The chooser is always Pushrod's own, also when the application has chosen [native dialogs](../widgets/file-chooser.md#native-chooser-on-windows-and-macos).

With `completion`, typing at the end of the path fills in the rest of the first name that matches, and selects it: type on to replace it, or press **End** to keep it. Deleting never fills a name back in.

With `must_exist`, **File not found** or **Folder not found** shows under the field. An empty path is not marked. The path is looked for when it changes and when the field loses the focus. A field less than 44 pixels high has no room for the line.

## Forms

| Property | Type | Default |
|---|---|---|
| `kind` | text: `open`, `save`, or `folder` | `open` |
| `filters` | text, patterns separated by commas | empty |
| `must_exist` | bool | `false` |
| `completion` | bool | `false` |
| `path` | text | empty |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PathChanged { id, path }` | The user types, chooses, or drops another path | `on_path_change(id, \|state, ui, id, path\| ..)` |
| `ValueChanged { id }` | At the same time | `on_value_change(id, \|state, ui\| ..)`; read the path with `get_path` |

The text field and button are the parts `field` and `button`, which an application can retrieve and restyle.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Path Field**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KUrlRequester, AmigaOS getfile.gadget and MUI Popasl, GTK file chooser buttons, Delphi TButtonedEdit. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
