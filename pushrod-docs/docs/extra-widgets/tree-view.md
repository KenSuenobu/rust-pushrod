---
sidebar_position: 9.5
title: Tree view
description: "Items inside items with triangles that open and close them: file trees, outlines, and settings categories."
---

# Tree view

Folders hold files, chapters hold sections, and settings have categories. A plain list cannot show what belongs to what. `TreeView` (module `pushrod_extra_widgets::tree_view`, registered as `extra.tree_view`) indents each item under the one it is in, with a triangle that opens and closes it. It asks for the children of an item only when the item is opened, so the tree can be as large as a disk.

![A tree view in four states: Documents and Pictures, both closed; Documents opened by a click on its triangle, showing Letters and Reports indented below it; Reports opened too, with q3.txt selected, drawn white on black; and q4.txt being dragged, with a black line between Documents and Letters where it would go](/img/screenshots/tree-view.png)

```mermaid
flowchart LR
    User["click, key, or drag"] --> View[TreeView]
    View -->|"children of an item, once it is opened"| Source[TreeSource]
    View -->|"text of the rows in view"| Source
    View -->|"move_item, when dropped"| Source
    View -->|"SelectionChanged, ItemExpanded, ItemCollapsed,<br/>ItemActivated, ItemMoved"| App[your callbacks]
```

## Creating one

```rust checked title="src/folders.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::tree_view::{TreeSource, TreeView, TreeViewCallbacks, VecTree};

/// Adds a tree of folders, and remembers the name of each file opened.
///
/// # Arguments
///
/// * `engine` - The engine to add it to, whose state is the names.
pub fn build(engine: &mut Engine<Vec<String>>) {
    let mut items = VecTree::new();
    let documents = items.add(None, ["Documents"]);
    let reports = items.add(Some(documents), ["Reports"]);

    items.add(Some(reports), ["q3.txt"]);
    items.add(Some(reports), ["q4.txt"]);
    items.add(None, ["Pictures"]);

    let tree = engine.add_widget(
        TreeView::new(items)
            .draggable(true)
            .at(12, 12)
            .size(196, 122),
    );

    engine.on_item_activate(tree, |opened, ui, id, item| {
        let view = ui.widgets().get_as::<TreeView>(id);

        if let Some(items) = view.and_then(|view| view.source::<VecTree>()) {
            opened.push(items.text(item, 0));
        }
    });
}
```

| Method | Does |
|---|---|
| `new(source)` | A view of the items in a source, all closed. |
| `expand(item)`, `collapse(item)`, `is_expanded(item)` | Opens or closes an item, or tells whether it is open. |
| `expand_all()` | Opens the closed items, those nearest the top level first, 500 at most (`EXPAND_ALL_LIMIT`). Call it again to go on. |
| `select(item)` | Selects one item and scrolls to it. Returns `false` if it is in a closed item. |
| `selected_items()`, `set_selected_items([..])` | The selected items, top to bottom. |
| `shown_items()`, `row_rect(item)` | The items that have a row, and where a row is drawn. |
| `selection_mode(mode)` | `Single` (the default), `Range`, or `Multiple`, as in a [list view](../widgets/list-view.md). |
| `column(TableColumn::new(..))` | Adds a column, and shows a header. |
| `draggable(true)` | Lets the user move items. |
| `row_height(24)` | The height of a row; 20 by default. |
| `source::<T>()`, `source_mut::<T>()` | The source, to read or to change. After a change, items that are still there stay open and selected. |
| `refresh()` | Reads the items again, when the data behind the source changed by itself. |
| `at`, `size` | Position and size. The default is 200 by 200. |

Changes made from code emit no events.

## Where the items come from

`VecTree` keeps its items in memory, and can be dragged and sorted. Sorting puts numbers first, by value, and then text. `VecTree::outline` makes one from text, with a tab for each level and between columns:

```rust
let items = VecTree::outline("Documents\n\tq3.txt\t12 KB\nPictures");
```

For anything else, implement `TreeSource`. You choose a number for each item, which must be unique and stay the same:

```rust checked title="src/numbers.rs"
use pushrod_extra_widgets::tree_view::TreeSource;

/// The numbers up to a million: each holds the ten that start with it.  None are stored.
pub struct Numbers;

impl TreeSource for Numbers {
    /// Returns what is in a number, once it is opened.
    ///
    /// # Arguments
    ///
    /// * `parent` - The number, or `None` for the top level.
    ///
    /// # Returns
    ///
    /// The numbers, in order.
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        match parent {
            Some(number) => (number * 10..number * 10 + 10).collect(),
            None => (1..10).collect(),
        }
    }

    /// Returns whether a number gets a triangle.
    ///
    /// # Arguments
    ///
    /// * `item` - The number.
    ///
    /// # Returns
    ///
    /// `true` for a number of fewer than six digits.
    fn has_children(&self, item: u64) -> bool {
        item < 100_000
    }

    /// Returns the text of a number.
    ///
    /// # Arguments
    ///
    /// * `item` - The number.
    /// * `_column` - The column; this tree has only one.
    ///
    /// # Returns
    ///
    /// Its digits.
    fn text(&self, item: u64, _column: usize) -> String {
        item.to_string()
    }
}
```

| `TreeSource` method | Asked |
|---|---|
| `children(parent)` | When an item is opened. `None` asks for the top level. |
| `text(item, column)` | For each row in view. |
| `has_children(item)` | For each row in view. By default it loads the children; replace it when that is slow. `true` for a folder that turns out to be empty does no harm. |
| `can_move(item, parent)` | While an item is dragged. `false` shows no line there. |
| `move_item(item, parent, index)` | When an item is dropped. By default it refuses. |
| `sort(column, ascending)` | When a header is clicked. By default it does nothing. |

## Using it

| Input | What happens |
|---|---|
| Click a triangle | Opens or closes the item, without selecting it. |
| Click a row | Selects it. **Shift** selects up to it, and **Ctrl** (**Command** on macOS) adds or removes it, if the selection mode allows. |
| Double-click a row, or **Return** | Activates the item. |
| **Right** | Opens the item, or goes to the first item in it. |
| **Left** | Closes the item, or goes to the item it is in. |
| `*` | Opens every item. |
| **Up**, **Down**, **Page Up**, **Page Down**, **Home**, **End** | Move the selection. **Shift** extends it. |
| **Ctrl+A** (**Command+A**) | Selects every row, if the selection mode allows. |
| Letters | Go to the next row that starts with them. |
| Drag a row | Moves the item, if the view is `draggable`. |

Closing an item that holds the selection selects the item itself, so what is selected always has a row. In a right-to-left window the view is mirrored, and **Left** opens and **Right** closes.

**Dragging.** A black line shows where the item goes, and starts under the text of the item it will be in. Drag right to put it deeper, and left to put it less deep. Over a closed item, dragging right puts it in there and opens it. Hold the pointer above or below the rows to scroll. **Escape** cancels. One item is moved at a time, with everything in it.

**Columns.** The first column holds the tree, and the others show the source's `text` for the column. Click a header to sort, and again to reverse the order. Drag the right edge of a header to resize its column. For a column that goes on past the view, drag the end of the header in view. See [`TableColumn`](../widgets/table-view.md) for alignment, smallest width, and columns that do not sort.

## Forms

| Property | Type | Default |
|---|---|---|
| `items` | text, one item per line, with a tab for each level and between columns | empty |
| `columns` | text, titles separated by commas | empty |
| `selection_mode` | `single`, `range`, or `multiple` | `single` |
| `row_height` | number | `20` |
| `draggable` | bool | `false` |

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `SelectionChanged { id }` | The user changes the selection | `on_selection_change(id, \|state, ui\| ..)` |
| `ItemExpanded { id, item }` | The user opens an item | `on_expand(id, \|state, ui, id, item\| ..)` |
| `ItemCollapsed { id, item }` | The user closes an item | `on_collapse(id, \|state, ui, id, item\| ..)` |
| `ItemActivated { id, item }`, with `Activated { id }` | Double-click or Return | `on_item_activate(id, \|state, ui, id, item\| ..)`, or `on_activate` |
| `ItemMoved { id, item, parent, index }` | The user moved an item by dragging it | `on_item_move(id, \|state, ui, moved\| ..)` |
| `TreeSorted { id, column, ascending }` | The user clicks a header | `on_custom::<TreeSorted, _>(..)` |
| `TreeColumnResized { id, column, width }` | The user resized a column | `on_custom::<TreeColumnResized, _>(..)` |
| `ViewportChanged { id, offset }` | The rows scroll; `offset.y` is the first row in view | `on_event` |

The scroll bar is the part `scroll`, which an application can retrieve.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Tree View**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Qt QTreeView, GTK tree views, macOS NSOutlineView, KDE, Motif XmContainer (outline mode), AmigaOS hierarchical listbrowser, Win32 tree view. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
