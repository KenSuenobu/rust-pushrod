---
sidebar_position: 9.7
title: Editable list
description: "A short list the user maintains, with buttons to add, remove, and reorder its items, and editing in place."
---

# Editable list

`EditableList` (module `pushrod_extra_widgets::editable_list`, registered as `extra.editable_list`) is a short list the user maintains, with the buttons that change it underneath: search paths, ignored words, recipients. It builds on the [list view](../widgets/list-view.md), [glyph buttons](../widgets/glyph-button.md), and a [text field](../widgets/text-field.md).

![Three steps: two font folders with the minus, up, and down buttons disabled; plus adding a third row that is edited in place; and the new folder moved up with the up button](/img/screenshots/editable-list.png)

- **+** adds a row and starts editing it.
- **-** removes the selected rows.
- **Up and down** move the selected rows one place.
- **Double-click** or **F2** edits a row in place.
- **Drag** a row to move it. A line shows where it goes, and **Escape** cancels.

A button is disabled when it has nothing to do: **-** with no selection, and up or down when the selected rows are already at that end.

```mermaid
stateDiagram-v2
    [*] --> Showing
    Showing --> Editing: +, double-click, or F2
    Editing --> Showing: Return or focus moves away (ItemsChanged)
    Editing --> Showing: Escape
    Editing --> Editing: Return on a refused text
    Showing --> Showing: -, up, down, or drag (ItemsChanged)
```

## Creating it

```rust checked title="src/fonts.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::editable_list::{EditableList, EditableListCallbacks};

/// The font folders the application searches.
#[derive(Debug, Default)]
pub struct Settings {
    /// The folders, top to bottom.
    pub folders: Vec<String>,
}

/// Adds the list of font folders, which takes only absolute paths, each once.
///
/// # Arguments
///
/// * `engine` - The engine to add the list to.
///
/// # Returns
///
/// The list's ID.
pub fn build(engine: &mut Engine<Settings>) -> WidgetId {
    let folders = EditableList::new(["/usr/share/fonts", "/home/user/fonts"])
        .unique(true)
        .validate(|path| path.starts_with('/'))
        .at(10, 10)
        .size(220, 124);
    let folders = engine.add_widget(folders);

    engine.on_items_change(folders, |settings, ui, id| {
        if let Some(list) = ui.widgets().get_as::<EditableList>(id) {
            settings.folders = list.items();
        }
    });
    folders
}
```

| Builder | What it sets | Default |
|---|---|---|
| `EditableList::new(items)` | The items, top to bottom. They are not checked against the rules. | |
| `.validate(rule)` | A closure that returns `false` for a text the user may not add. | any text |
| `.unique(on)` | Refuses a text another row already has. | `false` |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, buttons included. Set it before adding the list, which creates its rows for that height. A width of at least 103 keeps the buttons apart. | 220, 124 |

In a form file, `extra.editable_list` takes the common properties, `items` (text, one item per line), and `unique` (bool). A form can't hold a `validate` closure.

## Methods

| Method | What it does |
|---|---|
| `items()` | Returns the items, top to bottom. A row **+** added is not an item until its text is kept. |
| `set_items(items)` | Replaces the items and ends any editing, without posting an event. |

The parts are `list` (the [list view](../widgets/list-view.md), which holds the selection), `add`, `remove`, `up`, and `down` (the buttons), `editor` (the text field), and `mark` (the line shown while dragging).

## Editing

**Return** keeps the text, and so does moving the focus elsewhere, such as clicking another row or a button. **Escape** leaves the row as it was, and drops a row **+** just added.

Space around the text is removed. An empty text is always refused, as is one `validate` or `unique` rejects. Return on a refused text keeps the editor open. If the focus moves away instead, the text is dropped: an old row keeps its text, and a new row goes away.

## Keyboard

| Key | What it does |
|---|---|
| **F2** | Edits the row with the keyboard cursor, when something is selected. |
| **Return** / **Escape** | While editing: keeps, or drops, the text. |
| Arrows, **Page Up** / **Page Down**, **Home** / **End**, **Shift**, typing | Move and extend the selection, as in a [list view](../widgets/list-view.md). |

**Tab** reaches the list and the buttons.

## Events

| Event | When | Callback |
|---|---|---|
| `ItemsChanged { id }` | The user adds, removes, edits, or moves an item | `on_items_change(id, \|state, ui, id\| ..)` |

`ItemsChanged` is a [custom event](../events/custom-events.md) whose payload is the struct of the same name. The callback comes from the `EditableListCallbacks` trait, implemented for `Engine`. Read the new list with `items()`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Editable List**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KEditListWidget, the macOS add/remove button bar under tables, Qt Designer's string list editor, GTK preferences lists. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
