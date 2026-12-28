---
sidebar_position: 9.92
title: Document tabs
description: "A tab bar for open documents: close buttons, a modified mark, drag to reorder, a context menu, and overflow arrows with a tab list."
---

# Document tabs

`DocumentTabs` (module `pushrod_extra_widgets::document_tabs`, registered as `extra.document_tabs`) is **a tab bar for open documents**, as in an editor. It looks like the standard [tab view](../widgets/tab-view.md), but the tab view switches fixed pages; documents are opened and closed, reordered, marked modified, and can be too many to fit.

![Four steps: lib.rs modified, with a dot; the pointer over notes.md shows its close glyph (CloseRequested(2) on click); lib.rs dragged to the front (TabMoved); and four tabs that overflow, with scroll arrows and a tab list](/img/screenshots/document-tabs.png)

- **Close glyph:** each tab has a × at its end, shown on the active tab and on the tab under the pointer. Clicking it asks to close the tab.
- **Modified mark:** a tab marked with `set_modified(index, true)` shows a dot in place of the ×; the dot turns into the × while the pointer is on it.
- **Middle-click** a tab to ask to close it.
- **Drag a tab** sideways to reorder it. The tab passes a neighbor once the pointer is where it would land, and `TabMoved` is posted when the button is released.
- **Context menu** (right-click, a long press, or the Menu key): **Close**, **Close Others**, and **Close to the Right** (off on the last tab). Each asks to close every tab it names, highest position first, so the application can remove them one after the other without the positions shifting.
- **Overflow:** when the tabs don't fit, ◀ and ▶ appear at the right end of the strip to scroll by one tab, and ▼ opens a menu listing every tab. The wheel over the strip scrolls too. Choosing a tab scrolls it into sight.
- **Keyboard:** Ctrl+Tab and Ctrl+Shift+Tab go to the next and previous tab, wrapping around, from the bar or from anything in its page. While the bar has the focus, Left, Right, Home, and End move between the tabs.
- **The page** is a part: an empty panel under the tabs where the application puts the active document's editor.

**Closing asks the application first.** The bar never closes a tab on its own. It posts `CloseRequested`, and the application's answer is its `can_close`: it calls `remove_tab(index)` when the document can go, or keeps it, for example to ask about unsaved changes first. When the active tab is removed, the next one (or, for the last, the previous one) becomes active.

```mermaid
flowchart LR
    X[click ×, middle-click, or context menu] -- CloseRequested --> A{application: can close?}
    A -- yes --> R["remove_tab(index)"]
    A -- no --> K[tab stays open]
    R --> N[neighbor becomes active] -- TabActivated --> P[application shows its document]
    C[click a tab, tab list, keyboard] -- TabActivated --> P
    D[drag a tab] -- TabMoved --> O[application reorders its documents]
```

## Creating it

```rust checked title="src/editor.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::document_tabs::{DocumentTabs, DocumentTabsCallbacks};

/// What the editor knows about its open documents.
#[derive(Debug, Default)]
pub struct Editor {
    /// The document shown, by its tab's position.
    pub shown: usize,
}

/// Adds tabs for three documents, one of them with unsaved changes.
///
/// # Arguments
///
/// * `engine` - The engine to add them to.
///
/// # Returns
///
/// The tabs' ID.
pub fn build(engine: &mut Engine<Editor>) -> WidgetId {
    let mut tabs = DocumentTabs::new(["main.rs", "lib.rs", "notes.md"])
        .at(12, 12)
        .size(460, 300);

    tabs.set_modified(1, true);

    let id = engine.add_widget(tabs);

    engine.on_tab_activate(id, |editor, _ui, _id, index| editor.shown = index);

    // The editor's `can_close`: a document with unsaved changes stays open.
    engine.on_tab_close_request(id, |_editor, ui, id, index| {
        if let Some(tabs) = ui.get_mut::<DocumentTabs>(id)
            && !tabs.is_modified(index)
        {
            tabs.remove_tab(index);
        }
    });
    id
}
```

## Reading and changing the tabs

| Method | What it does |
|---|---|
| `new(titles)` | a bar with a tab for each title, 400 by 200, the first tab active and nothing modified |
| `tab_count()` and `title(index)` | how many tabs there are, and a tab's title |
| `set_title(index, title)` | retitles a tab, which widens or narrows to fit |
| `add_tab(title)` | opens a tab at the right end and returns its position; the first tab of an empty bar becomes active |
| `remove_tab(index)` | closes a tab: what the application calls in answer to `CloseRequested` |
| `active()` and `set_active(index)` | the active tab; setting it scrolls it into sight and posts `TabActivated` |
| `is_modified(index)` and `set_modified(index, bool)` | the modified mark |
| `overflows()` | whether the scroll arrows and the tab list show |
| `tab_rect(index)` | where a tab is drawn, relative to the bar, to place a popover or a tooltip beside it; `None` while it is scrolled out of sight |
| `page()` and `menu()` | the parts |

When registered by name, `extra.document_tabs` takes `tabs` (text, one title per line), `active` (int, default 0), and `modified` (text, the positions of the modified tabs separated by commas, such as `1, 3`).

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `TabActivated { id, index }` | Tab chosen | `on_tab_activate(id, ..)` |
| `CloseRequested { id, index }` | Close clicked | `on_tab_close_request(id, ..)` |
| `TabMoved { id, from, to }` | Tab dragged | `on_tab_move(id, ..)` |

All three are [custom events](../events/custom-events.md); their callbacks come from the `DocumentTabsCallbacks` trait, implemented for `Engine`. The close callback is `on_tab_close_request`, because `Engine` already has an `on_close_request` for closing the window.

- `TabActivated` is posted whenever another document becomes active: a click, the tab list, the keyboard, `set_active`, or the removal of the active tab. Dragging the active tab is not a change, and neither is the first tab of a new bar.
- `CloseRequested` leaves the tab in place until the application removes it.
- `TabMoved` comes after the drag; the bar has already moved the tab.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Parts

`page` (the panel under the tabs, for the active document's editor) and `menu` (the context menu and the tab list).

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Document Tabs**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QTabBar (closable, movable), GTK notebooks and libadwaita's tab bar, KDE editors, macOS window tabs, code editors. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
