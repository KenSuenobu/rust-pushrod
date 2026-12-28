---
sidebar_position: 9.59
title: Dual list
description: "Available and chosen lists side by side, with buttons to move items between them and order the chosen list."
---

# Dual list

`DualList` (module `pushrod_extra_widgets::dual_list`, registered as `extra.dual_list`) **picks and orders a subset of some items** with both lists in view: what is available on the left, what is chosen on the right. Use it for the columns to show, the buttons of a toolbar, or the fields to export, where check boxes would not show the order.

![Three steps: Type selected in the Available list; the > button moves it to the Shown columns list (ChosenChanged); and the up button moves it above Modified (ChosenChanged)](/img/screenshots/dual-list.png)

- **Two lists** (each a [list view](../widgets/list-view.md)) with a label over each, and four buttons between them: `>` adds the selected rows, `>>` adds all, `<` removes the selected rows, `<<` removes all.
- **Up and down buttons** beside the chosen list move the selected rows one place.
- **Double-click** a row, or press **Return**, to move the row with the keyboard cursor to the other list.
- **Drag** the selected rows to the other list. Drop them on the chosen list where you want them; dropped on a row's upper half they go before it. Dragging inside the chosen list orders it.
- **Buttons are disabled when they have nothing to do:** `>` and `<` with nothing selected, `>>` and `<<` with an empty list, up and down when no selected row can move.
- **Filter fields:** `filters(true)` puts a [filter field](filter-field.md) over each list. While a list is filtered, `>>` and `<<` move only the rows that show, and up and down move a row past the next row that shows.

Items moved across land at the end of the other list (or where they were dropped), and are selected there, so the user sees what moved. When several separate rows are selected and moved up or down, the first of them stays selected.

```mermaid
flowchart LR
    A[available list] -- "> / >> / double-click / drag" --> C[chosen list]
    C -- "< / << / double-click / drag" --> A
    C -- "up / down / drag" --> C
    C -- ChosenChanged --> P[application callbacks]
```

## Creating it

```rust checked title="src/columns.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::dual_list::{DualList, DualListCallbacks};

/// The columns the user chose.
#[derive(Debug, Default)]
pub struct Session {
    /// The chosen columns, in order, after the last change.
    pub columns: Vec<String>,
}

/// Adds a dual list for the columns of a file list.
///
/// # Arguments
///
/// * `engine` - The engine to add it to.
///
/// # Returns
///
/// The dual list's ID.
pub fn build(engine: &mut Engine<Session>) -> WidgetId {
    let columns = DualList::new(["Size", "Type", "Owner"], ["Name", "Modified"])
        .at(12, 12)
        .size(420, 150)
        .chosen_label("Shown columns");
    let id = engine.add_widget(columns);

    engine.on_chosen_change(id, |session, ui, id| {
        session.columns = ui.widgets().get_as::<DualList>(id).unwrap().chosen();
    });
    id
}
```

## Reading and setting the items

| Method | What it does |
|---|---|
| `available()` and `chosen()` | the items of each list, in order, including any a filter hides |
| `set_items(available, chosen)` | replaces both lists and clears the selections; no event |
| `available_label(text)` and `chosen_label(text)` | the labels over the lists; `Available` and `Chosen` by default |
| `filters(true)` | a filter field over each list; set it before the dual list is added |

Items are plain text, and the same text may be in both lists.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `ChosenChanged { id }` | Items moved or reordered | `on_chosen_change(id, ..)` |

`ChosenChanged` is a [custom event](../events/custom-events.md); its callback comes from the `DualListCallbacks` trait, implemented for `Engine`. Read the new lists with `chosen()`. Changes made from code emit nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Parts

`available` and `chosen` (the list views, which hold the selections), `available_label` and `chosen_label`, `add`, `add_all`, `remove`, and `remove_all`, `up` and `down`, and with filters `available_filter` and `chosen_filter`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Dual List**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KActionSelector, Windows column choosers, toolbar customizers in many toolkits. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- A line showing where a dragged row will land in the chosen list.
- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
