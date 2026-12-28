---
sidebar_position: 9.55
title: Column browser
description: "Columns of lists, side by side: selecting an item in one column fills the next, so the whole path to the selection stays in view."
---

# Column browser

`ColumnBrowser` (module `pushrod_extra_widgets::column_browser`, registered as `extra.column_browser`) shows a hierarchy as **columns of lists, side by side**. Selecting an item in one column fills the next column with what is in it, so the whole path to the selection stays in view: file trees, categories, and other deep hierarchies.

![Four steps: the root column with Applications, Library, System, and Users, which has an arrow; Users selected, so a second column shows user, guest, and shared (SelectionChanged); user selected, so a third column shows Desktop, Documents, Music, and Projects (SelectionChanged); and a deep path scrolled to the newest column, with a scroll bar under the columns and Cargo.toml activated (Activated)](/img/screenshots/column-browser.png)

- **Each column is a [list view](../widgets/list-view.md)**, and the columns stand in a [container](../widgets/container.md) that scrolls sideways once they no longer fit.
- **An arrow** at the right of a row marks an item with more inside it.
- **Selecting** an item with more inside opens the next column. Selecting in an earlier column closes the columns after it.
- **Scrolling:** after every change, the browser scrolls sideways so the selection is in view, and the newest column too when both fit.
- **Resizing:** drag the line at a column's right edge.
- **Preview pane** (optional): describes the selected item when there is nothing inside it.

The items come from a `TreeSource`, the trait a [tree view](tree-view.md) reads, so the same source can feed both. The browser asks for the children of an item only once the item is selected.

```mermaid
flowchart LR
    U[click or key] --> L[list view of a column]
    L -- its selection --> B[ColumnBrowser]
    B -- children of the selected item --> S[TreeSource]
    B -- fills --> N[list view of the next column]
    B -- PathSelected / PathActivated --> A[application callbacks]
```

## Creating it

```rust checked title="src/folders.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::column_browser::{ColumnBrowser, ColumnBrowserCallbacks};
use pushrod_extra_widgets::tree_view::VecTree;

/// What the user did in the browser.
#[derive(Debug, Default)]
pub struct Session {
    /// The path selected now, as the source numbers its items.
    pub path: Vec<u64>,
    /// The files opened so far, newest last.
    pub opened: Vec<u64>,
}

/// Adds a browser of a project's folders, with `src` selected.
///
/// # Arguments
///
/// * `engine` - The engine to add the browser to.
///
/// # Returns
///
/// The browser's ID.
pub fn build(engine: &mut Engine<Session>) -> WidgetId {
    // One item per line, a tab deeper for each level; a tab after the name starts its details.
    let files = VecTree::outline(
        "docs\n\tguide.md\tMarkdown document, 12 KB\nsrc\n\tmain.rs\tRust source, 2 KB\nREADME.md",
    );
    let mut browser = ColumnBrowser::new(files)
        .column_width(160)
        .preview(|source, item| format!("{}\n\n{}", source.text(item, 0), source.text(item, 1)))
        .at(10, 10)
        .size(481, 124);

    // src is the third line of the outline, so it is item 2.
    browser.select_path(&[2]);

    let browser = engine.add_widget(browser);

    engine.on_path_change(browser, |session, _ui, _id, path| {
        session.path = path.to_vec();
    });
    engine.on_path_activate(browser, |session, _ui, _id, path| {
        session.opened.extend(path.last());
    });
    browser
}
```

| Builder | What it sets | Default |
|---|---|---|
| `ColumnBrowser::new(source)` | The items, from any `TreeSource`, such as a `VecTree`. Column 0 of the source's text is shown. Nothing is selected. | |
| `.column_width(pixels)` | The width of the columns, and of the preview pane; at least `MIN_COLUMN_WIDTH` (40). | `DEFAULT_COLUMN_WIDTH` (140) |
| `.preview(\|source, item\| ..)` | Adds the preview pane. The closure returns the text that describes an item with nothing inside it. | none |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, the scroll bar under the columns included. | 421, 124 |

In a form file, `extra.column_browser` takes the common properties, `items` (text, one item per line, with a tab before it for each level), and `column_width` (int).

## The path

The selection is a **path**: the selected item of each column, from the first column on, as the source numbers its items. An empty path means nothing is selected.

| Method | What it does |
|---|---|
| `selected_path()` | The path. |
| `selected_item()` | The last item of the path, or `None`. |
| `selected_texts()` | The text of each item of the path, for a path line or a window title. |
| `select_path(&[..])` | Selects a path, opens a column for each item on it, and scrolls it into view. Returns `false`, changing nothing, if an item is not among the children of the one before it. Emits nothing. |
| `column_count()` | How many columns are shown: one for the top level, and one for each selected item with something inside it. |
| `column_lists()` | The ID of each column's list view, from the left. |
| `get_column_width()` / `set_column_width(pixels)` | The width of the columns. Setting it also resets the columns the user resized. |
| `width_of_column(column)` / `resize_column(column, pixels)` | The width of one column, as the user changes it by dragging its edge. |
| `update_source::<T>(\|source\| ..)` | Changes the source, then reads it again. A selected item that is gone ends the path there. Returns `false` if the source is not a `T`. |
| `refresh()` | Reads the items again, after the source changed by itself. |
| `has_preview()` | Whether the browser has a preview pane. |

The parts are `container` (the [container](../widgets/container.md) the columns scroll in), and `left_edge` and `right_edge` (the lines that close the frame while a column is cut off). The list views are children of the container's content; get them with `column_lists()`.

## Mouse and keyboard

The keyboard focus is in one column's list view. Tab moves from column to column, and so do Left and Right.

| Input | What it does |
|---|---|
| **Click** a row | Selects the item. If there is more inside it, the next column shows that. |
| **Up** / **Down**, **Page Up** / **Page Down**, **Home** / **End**, typing | Move the selection in the column, as in a [list view](../widgets/list-view.md). The next column follows. |
| **Right** | Goes to the next column, and selects its first item if nothing is selected there. Does nothing on an item with nothing inside it. |
| **Left** | Goes back to the column before, and clears the selection of the column it leaves. |
| **Double-click**, or **Return**, on an item with nothing inside it | Activates the item. |
| **Drag** the line at a column's right edge | Resizes the column. The pointer shows the column-resize shape there. |

## Events

| Event | When | Callback |
|---|---|---|
| `PathSelected { id, path }` | The user changes the selection | `on_path_change(id, \|state, ui, id, path\| ..)` |
| `PathActivated { id, path }` | Double-click or Return on an item with nothing inside it | `on_path_activate(id, \|state, ui, id, path\| ..)` |

Both are [custom events](../events/custom-events.md) whose payload is the struct of the same name; `path` is the selected path. The callbacks come from the `ColumnBrowserCallbacks` trait, implemented for `Engine`.

The browser also emits the standard `SelectionChanged { id }` with every `PathSelected`, and `Activated { id }` with every `PathActivated`, so `engine.on_selection_change` and `engine.on_activate` work with its ID; read the path with `selected_path()`.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **Events from code:** `select_path`, `update_source`, and `refresh` emit nothing.
- **Empty folders:** a source may say an item has children when it turns out to have none; the column that opens is then empty.
- **Height:** making the browser taller than it was when it was added creates its list views again, so they have a row for every line.
- **Right to left:** the columns keep running from left to right.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Column Browser**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: NeXTSTEP NSBrowser, the macOS Finder's column view, Motif-era file managers. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
