---
sidebar_position: 9.6
title: Check list
description: "A list with a check box on every row, separate from the selection, with an optional header that checks or clears them all."
---

# Check list

`CheckList` (module `pushrod_extra_widgets::check_list`, registered as `extra.check_list`) is a list with a **check box on every row**, separate from the selection: the features to install, the columns to show, the files to export. It builds on the [list view](../widgets/list-view.md) and takes its rows from the same `ListModel`.

![Three steps: an Include all header with a mixed box over Documents, Pictures, Music, Videos, and Downloads, with Documents and Music checked; the box of Pictures clicked and checked (CheckChanged(1, true)); and Videos and Downloads selected and checked with Space, so the header is checked too](/img/screenshots/check-list.png)

- **Click a box** to check or clear that row. The selection stays as it is.
- **Press Space** to check the selected rows, or to clear them when they are all checked.
- **Header** (optional): its check box checks or clears every row, and shows the mixed dash while only some are checked.
- **Mixed rows** (optional): `set_mixed` shows a row partly checked. As with a [check box](../widgets/check-box.md), a click then checks it.

```mermaid
stateDiagram-v2
    [*] --> Cleared
    Cleared --> Checked: click the box, or Space
    Checked --> Cleared: click the box, or Space
    Cleared --> Mixed: set_mixed
    Checked --> Mixed: set_mixed
    Mixed --> Checked: click the box, or Space
```

## Creating it

```rust checked title="src/folders.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::check_list::{CheckList, CheckListCallbacks};
use pushrod_widgets::list_view::VecModel;

/// What the backup includes.
#[derive(Debug, Default)]
pub struct Backup {
    /// The rows checked or cleared so far, newest last.
    pub changes: Vec<(usize, bool)>,
}

/// Adds the folders to back up, with Documents checked.
///
/// # Arguments
///
/// * `engine` - The engine to add the check list to.
///
/// # Returns
///
/// The check list's ID.
pub fn build(engine: &mut Engine<Backup>) -> WidgetId {
    let mut folders = CheckList::new(VecModel::new(["Documents", "Pictures", "Music"]))
        .header("Include all")
        .at(10, 10)
        .size(220, 84);

    folders.set_checked(0, true);

    let folders = engine.add_widget(folders);

    engine.on_check_change(folders, |backup, _ui, _id, index, checked| {
        backup.changes.push((index, checked));
    });
    folders
}
```

| Builder | What it sets | Default |
|---|---|---|
| `CheckList::new(source)` | The rows, from any `ListModel`, all unchecked. | |
| `.header(label)` | A header row whose check box checks or clears all. An empty label means none. | none |
| `.selection_mode(mode)` | `SelectionMode::Single`, `Range`, or `Multiple`. | `Multiple` |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, header included. Set it before adding the check list, which creates its rows for that height. | 200, 200 |

In a form file, `extra.check_list` takes the common properties, `items` (text, one row per line), and `header` (text).

## Methods

| Method | What it does |
|---|---|
| `is_checked(index)` / `is_mixed(index)` / `checked_rows()` | Read the check marks. A mixed row is not checked. |
| `set_checked(index, on)` / `set_mixed(index)` | Set a row's mark, without posting an event. |
| `update_model::<M>(\|model\| ..)` | Changes the rows. Marks stay with their rows as rows are inserted and removed; a reset model starts unchecked. Returns `false` if the model is not an `M`. |

The parts are `list` (the [list view](../widgets/list-view.md), which holds the selection), `header`, and `box:0`, `box:1`, and so on (a [check box](../widgets/check-box.md) for each row in view).

## Keyboard

Tab moves between the list and the header's box.

| Key | What it does |
|---|---|
| **Space** | On the list: checks the selected rows, or clears them when all are checked. On the header: checks or clears all. |
| Arrows, **Page Up** / **Page Down**, **Home** / **End**, **Shift**, typing | Move and extend the selection, as in a [list view](../widgets/list-view.md). |

## Events

| Event | When | Callback |
|---|---|---|
| `CheckChanged { id, index, checked }` | The user checks or clears a row; one event for each row changed | `on_check_change(id, \|state, ui, id, index, checked\| ..)` |

`CheckChanged` is a [custom event](../events/custom-events.md) whose payload is the struct of the same name. The callback comes from the `CheckListCallbacks` trait, implemented for `Engine`. The check list also emits the standard `SelectionChanged { id }` and `Activated { id }`, so `engine.on_selection_change` and `engine.on_activate` work with its ID.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **Events from code:** `set_checked`, `set_mixed`, and `update_model` post no `CheckChanged`.
- **Right to left:** the boxes and text stay at the left, as the list view's row text does.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Check List**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Delphi TCheckListBox, Qt checkable list items, Win32 list views with check boxes, macOS tables with a check column, KDE settings lists. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
