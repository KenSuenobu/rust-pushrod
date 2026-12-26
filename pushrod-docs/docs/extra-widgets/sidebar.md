---
sidebar_position: 9.9
title: Sidebar
description: "A list of sections under headings that switches the page beside it, with icons, counts, and an optional filter field."
---

# Sidebar

`Sidebar` (module `pushrod_extra_widgets::sidebar`, registered as `extra.sidebar`) is a **list of sections that switches the page beside it**: settings windows and tools with more pages than a row of [tabs](../widgets/tab-view.md) holds.

![The Showcase's Sidebar page: Appearance and Notifications under a Personal heading, Storage and Updates (with a count of 3) under System, beside the Appearance page; and a second sidebar with a filter field over a scrolling list](/img/screenshots/sidebar.png)

- **Items** have a label, an optional icon, and an optional count.
- **Headings** name the group of items after them, are drawn in capitals, and cannot be chosen.
- **Pages:** bound to a container with a [stack layout](../layouts/stack.md), choosing an item shows its page.
- **Filter:** `.filter_field(true)` adds a search field that narrows a long list.

```mermaid
flowchart LR
  C[Click an item, or move with the keys] --> S[Select it] --> P[Show its page in the stack]
  S --> E[SelectionChanged]
```

## Creating it

```rust checked title="src/settings.rs"
use pushrod::engine::Engine;
use pushrod::layout::Stack;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::sidebar::{Sidebar, SidebarItem};
use pushrod_widgets::panel::Panel;

/// What the settings window remembers.
#[derive(Debug, Default)]
pub struct Settings {
    /// The item last chosen.
    pub page: Option<usize>,
}

/// Adds a sidebar and the pages it switches.
///
/// # Arguments
///
/// * `engine` - The engine to add them to.
///
/// # Returns
///
/// The sidebar's ID.
pub fn build(engine: &mut Engine<Settings>) -> WidgetId {
    let pages = engine.add_widget(Panel::new().at(170, 10).size(210, 154));

    // One child for each item, in the items' order.
    for _ in 0..3 {
        engine.add_child_widget(pages, Panel::new().size(210, 154));
    }

    if let Some(panel) = engine.widgets().get_mut(pages) {
        panel.set_layout(Box::new(Stack::new()));
    }

    let sidebar = engine.add_widget(
        Sidebar::new([
            SidebarItem::heading("Personal"),
            SidebarItem::new("Appearance"),
            SidebarItem::heading("System"),
            SidebarItem::new("Storage"),
            SidebarItem::new("Updates").count(3),
        ])
        .stack(pages)
        .at(10, 10)
        .size(150, 154),
    );

    engine.on_selection_change(sidebar, move |settings, ui| {
        settings.page = ui
            .widgets()
            .get_as::<Sidebar>(sidebar)
            .and_then(Sidebar::selected);
    });
    sidebar
}
```

Items are numbered from 0, **headings not counted**: above, `Appearance` is 0 and `Storage` is 1. Item `n` shows child `n` of the stack's container. The first item is selected to begin with.

| Builder | What it sets | Default |
|---|---|---|
| `Sidebar::new(items)` | The items and headings, from the top. | |
| `.stack(container)` | The container whose pages the items show. | none |
| `.filter_field(shown)` | A search field above the list. | `false` |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, the filter field included. | 150, 200 |

| Item | What it makes |
|---|---|
| `SidebarItem::new(label)` | An item that can be chosen. |
| `SidebarItem::heading(title)` | A heading. |
| `.icon(path)` | An image file or installed icon name, drawn 12 pixels square. |
| `.count(n)` | A number at the item's right. |

In a form file, `extra.sidebar` takes the common properties, `items` (text, one row per line: `# Title` for a heading; otherwise the label, optionally followed by a tab and a count, then a tab and an icon), `selected` (int), and `filter` (bool). A form cannot name the stack: bind it in code.

## Methods

| Method | What it does |
|---|---|
| `selected()` | The selected item, or `None` with no items. |
| `select(index)` | Selects an item, shows its page, and scrolls to it, without an event. |
| `set_count(index, count)` | Changes an item's count; `None` removes it. |

The parts are `filter` (a [text field](../widgets/text-field.md)), `list` (the rows), and `scroll` (a [scroll bar](../widgets/scroll-bar.md), shown when the rows do not fit).

## Keyboard

| Key | What it does |
|---|---|
| **Up** / **Down** | Selects the previous or next item. These work from the filter field too. |
| **Page Up** / **Page Down** | Moves a screenful. |
| **Home** / **End** | Selects the first or last item. |
| **Tab** | Moves between the filter field and the list. |

## Events

| Event | When | Callback |
|---|---|---|
| `SelectionChanged { id }` | The user chooses an item | `on_selection_change(id, \|state, ui\| ..)` |
| `SelectionChanged { id, index }` | The same, with the item's number | `on_custom::<SelectionChanged, _>(..)` |

The first is the standard [event](../events/event-reference.md). The second is a [custom event](../events/custom-events.md) whose payload is `pushrod_extra_widgets::sidebar::SelectionChanged`. Showing another page also emits the engine's `PageChanged`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **One way:** the sidebar sets the stack's page. It does not follow `WidgetCache::set_current`, so choose pages with `select`.
- **Filter:** matches any part of a label, whatever the case. It hides rows only: the selected item and its page stay.
- **Events from code:** `select` emits nothing.
- **Disabled:** a disabled sidebar ignores the mouse and keys. `select` still works.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Sidebar**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: macOS source lists, GTK GtkStackSidebar, KDE KPageWidget's list mode, libadwaita's sidebar, Windows navigation panes. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour.
