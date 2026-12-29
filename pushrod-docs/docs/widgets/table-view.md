---
sidebar_position: 18.7
title: Table View
description: A multi-column list with a header row, resizable columns, click-to-sort headers, per-column alignment, and a model that supplies the cells; only the visible rows and columns are ever drawn.
---

# Table View

`TableView` (module `pushrod_widgets::table_view`): a multi-column list of rows from a `TableModel`. Files with a size and a date, orders, and logs are records with several fields, and they need columns. It selects, scrolls, and activates rows the way a [List View](list-view.md) does, and adds a header row whose cells sort and resize.

It is a [composite widget](../guides/composite-widgets.md). It keeps a header cell for each column, a small pool of row widgets (enough to fill its height) that it rebinds to the model as it scrolls, and a [scroll bar](scroll-bar.md). A table of 10,000 rows (or 10,000,000) costs as much as a table of ten, and a row only asks the model for the columns that are in view.

![The Table View page of the showcase: columns Name, Size, and Modified, sorted by Size descending with a black triangle at the right of its header, and a row selected in black](/img/screenshots/showcase-page-table-view.png)

```mermaid
flowchart LR
    M["TableModel<br/>row_count, cell, sort, take_changes"] -- "cells for the rows and columns in view" --> V["TableView"]
    V -- "rebinds only the rows in view" --> R["Row pool<br/>(row:0 ... row:n)"]
    H["Click a header"] -- "sort(column, ascending)" --> M
    H -- "SortChanged" --> A["Application callbacks"]
    D["Drag a header's right edge"] -- "ColumnResized" --> A
    U["Click, key, wheel, scroll bar"] --> V
    V --> E["SelectionChanged, Activated, ViewportChanged"]
```

## Creating it

Give the table a model, position and size it, then add a column for each field. `VecTable` is a ready-made model that keeps its rows in memory and sorts them.

```rust checked title="src/files.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// A table of fictional files.
pub fn files() -> Engine<()> {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 30);

    engine.add_widget(
        TableView::new(VecTable::new([
            ["Report.txt", "12", "2026-01-04"],
            ["Notes.txt", "3", "2026-01-09"],
            ["Photo.png", "2048", "2026-01-15"],
        ]))
        .at(20, 20)
        .size(300, 126)
        .column(TableColumn::new("Name", 130))
        .column(TableColumn::new("Size", 80).align(TextJustify::Right))
        .column(TableColumn::new("Modified", 90).sortable(false)),
    );
    engine
}
```

| Setter | Type | Default | Meaning |
|---|---|---|---|
| `TableView::new(model)` | `impl TableModel` | required | The rows. |
| `at(x, y)` | `i32`, `i32` | `0, 0` | The upper left-hand corner, relative to the parent. |
| `size(width, height)` | `u32`, `u32` | `300, 200` | The size, including the frame, the header, and the scroll bar. Also sizes the row pool to the height. `n` whole rows need a height of `header_height + n × row_height + 2`. |
| `column(column)` | `TableColumn` | none | Adds a column at the right. |
| `max_columns(n)` | `usize` | `16` | Reserves header cells, so `add_column` can add that many columns later. |
| `selection_mode(mode)` | `SelectionMode` | `Single` | `Single`, `Range`, or `Multiple`, the same as in a [List View](list-view.md#selection). |
| `row_height(pixels)` | `u32` | `20` | The height of each row. Call it before `size`. |
| `kinetic(settings)` | `KineticSettings` | on | How the rows coast after a flick; `KineticSettings::disabled()` turns coasting off. `set_kinetic` and `kinetic_settings` change and read it later. See [Gestures](../events/gestures.md#smooth-and-kinetic-scrolling). |
| `header_height(pixels)` | `u32` | `24` | The height of the header row. Call it before `size`. |
| `max_visible_rows(rows)` | `usize` | the height's rows | Reserve a larger pool so the table can be made taller later. |
| `row_style(callback)` | `Fn(usize) -> RowStyle` | none | Styles each row from the model, as in a [List View](list-view.md#styling-rows). |
| `cell_painter(column, painter)` | `Fn(&mut dyn Painter, Rect, &str, Color)` | none | Draws that column's cells with a callback in place of their text, such as a [sparkline](../extra-widgets/sparkline.md#in-a-table). The painter gets the area inside the cell's padding, the cell's text, and the color to draw in (white on a selected row), and is clipped to the cell. Call it before adding the table to the engine. |

### Columns

A `TableColumn` is `TableColumn::new(title, width)` and can be changed with these builders; its fields are public too.

| Builder | Default | Meaning |
|---|---|---|
| `align(justify)` | `TextJustify::Left` | How the title and the cells are aligned: `Left`, `Center`, or `Right`. Right suits numbers. |
| `sortable(bool)` | `true` | Whether a click on the header sorts. |
| `min_width(pixels)` | `24`, or the width if smaller | The narrowest a drag can make the column. |

Columns are laid end to end from the left edge. A column that starts past the table's right edge is not drawn and its cells are not fetched, and the last column shown is cut off at the edge. The table does not scroll sideways.

## The model

A `TableModel` gives the number of rows and the text of each cell, and reports its changes as ranges, so the table adjusts its selection and scroll position instead of starting over.

```rust checked title="src/times_table.rs"
use pushrod_widgets::table_view::TableModel;

/// A multiplication table of a million rows that are never stored: each cell is worked out when
/// the table asks for it.
pub struct Times;

impl TableModel for Times {
    fn row_count(&self) -> usize {
        1_000_000
    }

    fn cell(&self, row: usize, column: usize) -> String {
        ((row + 1) * (column + 1)).to_string()
    }
}
```

| `TableModel` method | Meaning |
|---|---|
| `row_count()` | The number of rows. |
| `cell(row, column)` | The text of one cell. It must be cheap: it runs for the cells in view. |
| `sort(column, ascending)` | Sort the rows by a column. Optional; the default does nothing. |
| `take_changes()` | The `ModelChange`s (`Inserted`, `Removed`, `Changed`, `Reset`) since the last call. Optional; the default reports none. They mean the same as for a [List View](list-view.md#the-model). |

`VecTable` has `new(rows)`, `push`, `insert`, `remove`, `set(row, column, text)`, and `reset`, and reports each change. Its `sort` compares two cells as numbers when both are numbers and otherwise as text without regard to case, and keeps equal rows in order. Change a model through the table so it reads the changes before the next frame:

```rust checked title="src/add_file.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::button::Button;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// A button that adds a fictional file at the top of the table.
pub fn add_file() -> Engine<()> {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 30);
    let table = engine.add_widget(
        TableView::new(VecTable::new([["Report.txt", "12"]]))
            .at(20, 60)
            .size(240, 126)
            .column(TableColumn::new("Name", 140))
            .column(TableColumn::new("Size", 80)),
    );
    let button = engine.add_widget(Button::new("Add").at(20, 20).size(80, 24));

    engine.on_click(button, move |_state, ui| {
        if let Some(model) = ui.get_mut::<TableView>(table).and_then(|t| t.model_mut::<VecTable>()) {
            model.insert(0, ["Notes.txt", "3"]);
        }
    });
    engine
}
```

## Sorting

A click on a sortable header asks the model to sort, `sort(column, true)` the first time. Clicking the same header again reverses it, and clicking another column starts that one ascending. The header of the sorted column shows a filled triangle, 8 by 8 pixels, 8 pixels in from the cell's right edge: pointing up for ascending, down for descending.

The table never reorders rows itself, so a model that sorts on a server or from an index works the same as `VecTable`. Because the rows move, the table clears its selection and the cursor.

Receive the sort as the custom event `SortChanged { id, column, ascending }`:

```rust checked title="src/sorted.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::table_view::{SortChanged, TableColumn, TableView, VecTable};

/// The application state: how the table was last sorted.
#[derive(Default)]
pub struct Sorted {
    pub column: usize,
    pub ascending: bool,
}

/// Remembers how the table was sorted.
pub fn sorted() -> Engine<Sorted> {
    let mut engine: Engine<Sorted> = Engine::new(size(400, 300), 30);

    engine.add_widget(
        TableView::new(VecTable::new([["b"], ["a"]]))
            .at(20, 20)
            .size(200, 126)
            .column(TableColumn::new("Letter", 120)),
    );
    engine.on_custom::<SortChanged, _>(|state, _ui, _source, sort| {
        state.column = sort.column;
        state.ascending = sort.ascending;
    });
    engine
}
```

## Resizing

Press near the right edge of a header (the last five pixels) and drag. The column follows the pointer and never gets narrower than its `min_width`; the columns after it move with it. When the button goes up, the table posts `ColumnResized { id, column, width }` if the width changed. A press on the edge never sorts. Over that edge the pointer shows the [column-resize shape](../events/pointer-shapes.md).

In outline [drawing mode](../platforms/drawing-modes.md) the column stays as it is while you drag: a dotted outline of the column at its new width follows the pointer, and the column is resized, and `ColumnResized` posted, once on release.

## Selection

Rows are selected exactly as in a [List View](list-view.md#selection): a click selects, Shift-click extends a run in `Range` and `Multiple` modes, and Ctrl-click (Command on macOS) toggles a row in `Multiple` mode. Read the selection after `SelectionChanged`:

```rust checked title="src/picked.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod_widgets::list_view::SelectionMode;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// The application state: the rows last selected.
#[derive(Default)]
pub struct Picked {
    pub rows: Vec<usize>,
    pub opened: u32,
}

/// Records the selection, and counts double-clicks and Return.
pub fn picked() -> Engine<Picked> {
    let mut engine: Engine<Picked> = Engine::new(size(400, 300), 30);
    let table = engine.add_widget(
        TableView::new(VecTable::new([["Apple", "3"], ["Banana", "5"], ["Cherry", "9"]]))
            .at(20, 20)
            .size(240, 126)
            .selection_mode(SelectionMode::Range)
            .column(TableColumn::new("Fruit", 140))
            .column(TableColumn::new("Count", 80)),
    );

    engine.on_selection_change(table, move |picked, ui| {
        if let Some(t) = ui.get::<TableView>(table) {
            picked.rows = t.selected_rows();
        }
    });
    engine.on_activate(table, |picked, _ui| picked.opened += 1);
    engine
}
```

## Empty state

While the model has no rows, the table shows its placeholder below the header, centered in gray and wrapped at the word. The headers stay visible, so the user still sees the columns:

```rust
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

let table = TableView::new(VecTable::new(Vec::<[&str; 1]>::new()))
    .column(TableColumn::new("Name", 110))
    .placeholder("No matches");

assert_eq!(table.get_placeholder(), Some("No matches"));
```

`placeholder_widget(widget)` shows a widget of your own instead. `set_placeholder` and the `placeholder` [property](../forms/property-introspection.md) change the text later. See the [List View](list-view.md#empty-state) for the rules, which are the same.

## Methods

| Method | Does |
|---|---|
| `columns()` | The columns, left to right. |
| `add_column(column)` | Adds a column at the right. Returns `false` if every header cell is in use (see `max_columns`). |
| `remove_column(index)` | Removes a column and returns it. A sort and a cell painter on a later column follow it; those on the removed column are forgotten. |
| `set_column_title(index, title)` / `set_column_width(index, width)` | Changes a column. A width is never below the column's `min_width`. |
| `sorted_by()` / `sort_by(column, ascending)` | The sort now in effect, as `Some((column, ascending))`; and sorting from code, as a header click would, without `SortChanged`. |
| `selected_rows()` / `is_selected(row)` | The selected model rows, in ascending order; whether one row is selected. |
| `select(row)` / `select_range(rows)` / `clear_selection()` | Changes the selection. |
| `cursor_row()` | The row that has the keyboard cursor. |
| `top_row()` / `scroll_to_row(row)` | The first visible row, and scrolling to make another the first. |
| `visible_rows()` / `row_count()` | How many whole rows fit below the header and inside the frame, and how many the model has. |
| `get_selection_mode()` / `set_selection_mode(mode)` | The selection mode. |
| `get_row_height()` / `set_row_height(pixels)` | The row height. |
| `get_header_height()` / `set_header_height(pixels)` | The header height. |
| `model::<M>()` / `model_mut::<M>()` | The model as its own type. `model_mut` schedules the table to read the changes the model reports. |
| `apply_change(change)` | Tells the table about a change a model cannot report itself. |
| `typed_parts()` | The parts, as a `TableViewParts` (from the `TypedParts` trait). |

Changing the selection, the scroll position, the sort, or a width from code emits nothing; only the user does.

## Common methods

Every widget also has the methods of the `Widget` trait: `get_id`, `get_parent`, `get_origin`/`set_origin`, `get_size`/`set_size`, `get_color`/`set_color`, `is_hidden`/`set_hidden`, `is_enabled`/`set_enabled`, and `is_invalidated`/`set_invalidated`. See [Creating widgets](../guides/creating-widgets.md). `row_height` and `header_height` are also [properties](../forms/property-introspection.md).

## Parts

| Name | Field of `TableViewParts` | Widget | Default look |
|---|---|---|---|
| `"header:0"`, `"header:1"`, ... | `headers` | `HeaderCell` | White with black text, a one-pixel black line on its right edge and bottom, inverted while pressed, and a filled triangle at the right when the table is sorted by it. The first `columns().len()` show columns; the rest are hidden. |
| `"row:0"`, `"row:1"`, ... | `rows` | `TableRow` | White with black text and light lines between columns; a selected row is black with white text; the keyboard cursor has a one-pixel inner border while the table is focused. The first `visible_rows()` show rows; the rest are hidden. |
| `"scroll"` | `scroll` | [`ScrollBar`](scroll-bar.md) | Along the whole right edge, beside the header too, its border on the frame. Hidden when every row fits. |

The table draws a one-pixel black frame; the header and the rows sit inside it.

Every part can be retrieved with `typed_parts()` and restyled with the normal widget methods. A `HeaderCell` also has `text()`, `set_text(..)`, and `sorted()`:

```rust checked title="src/restyle_header.rs"
use pushrod::color::Color;
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::composite::TypedParts;
use pushrod::widget::Widget;
use pushrod_widgets::table_view::{HeaderCell, TableColumn, TableView, VecTable};

/// Gives the first header a pale blue background.
pub fn restyle_header() -> Engine<()> {
    let mut engine: Engine<()> = Engine::new(size(400, 300), 30);
    let table = engine.add_widget(
        TableView::new(VecTable::new([["Apple"]]))
            .at(20, 20)
            .size(200, 126)
            .column(TableColumn::new("Fruit", 120)),
    );
    let headers = engine
        .widgets()
        .get_as::<TableView>(table)
        .map(|t| t.typed_parts().headers)
        .unwrap_or_default();

    if let Some(header) = headers.first().and_then(|&id| engine.widgets().get_as_mut::<HeaderCell>(id)) {
        header.set_color(Color::RGB(200, 220, 255));
    }
    engine
}
```

The header and row widgets are recycled or bound to a column: a header you restyle keeps that style, and a row you restyle with `set_color` or `set_style` keeps that style for whatever model row it next shows. To style by model row, use a `row_style` callback. Text set on a header cell lasts until the table's own title for that column changes (`set_column_title`).

## Events and callbacks

| Event | Emitted when | Callback |
|---|---|---|
| `Event::SelectionChanged { id }` | The user (or a model change, or a sort) changes the selection. Read it with `selected_rows()`. | `engine.on_selection_change(id, ..)` |
| `Event::Activated { id }` | Double-click on a row, or Return with a cursor row. | `engine.on_activate(id, ..)` |
| `Event::ViewportChanged { id, offset }` | The table scrolls. `offset.y` is the first visible row. | `engine.on_viewport_change(id, ..)` |
| `SortChanged { id, column, ascending }` | A header click sorts. | `engine.on_custom::<SortChanged, _>(..)` or `engine.on_event(..)` |
| `ColumnResized { id, column, width }` | A drag on a header's edge ends with a different width. | `engine.on_custom::<ColumnResized, _>(..)` or `engine.on_event(..)` |

`SortChanged` and `ColumnResized` are [custom events](../events/custom-events.md) (the table is their source), delivered only to the application's callbacks.

## How it responds

| Input | Does |
|---|---|
| Click on a header | Sorts by that column, if it is sortable. |
| Drag a header's right edge | Resizes the column. |
| Click on a row | Selects the row. |
| Double-click on a row | Selects the row and activates. |
| Shift-click, Ctrl-click | Extends or toggles the selection. |
| Wheel, one notch | Scrolls three rows. |
| Trackpad, two fingers | Scrolls by fractions of a notch (a row moves once they add up); after a flick the rows coast and slow down, never while motion is reduced. |
| Touch screen | A finger dragged scrolls the rows rather than selecting; a tap selects. |
| Up / Down | Moves the cursor and the selection one row. Shift extends. |
| Page Up / Page Down | Moves by a page less one row. |
| Home / End | To the first or the last row. |
| Return | Activates the cursor row. |
| Ctrl+A (Command+A) | Selects every row, except in single mode. |

## Notes

- **The table needs the keyboard focus for keys.** A click on a row or a header focuses it.
- **The pools are sized when the table is created.** Reserve rows with `max_visible_rows` if the table will grow taller, and header cells with `max_columns` if it will get more than 16 columns. A taller table than its pool shows only the pool's rows.
- **Rows are one line of text with a fixed height.** Longer text is shortened with an ellipsis.
- **There is no sideways scrolling.** Make the columns fit the width, or the last ones are cut off.
- **Unlike a list, a table has no type-ahead.**
- **Model changes are read before the next frame.** Change a `VecTable` through `model_mut`, or call `apply_change` for a model that cannot report its own changes.
- Shift-click and Ctrl-click need the backend to report the modifier keys (see [Backends](../platforms/backends.md)); the SDL2 backend does.

## In form files and Chassis

The table is registered as `pushrod.table_view`, so a form file can hold one and the Chassis palette lists it under **Lists**. Its [properties](../forms/property-introspection.md) include `columns`, the titles separated by commas (a title cannot contain a comma). A column added this way is 100 pixels wide. The rows come from your code (`model_mut::<VecTable>()`); while you design, Chassis can show [sample data](../chassis/sample-data.md).

## Try it

`cargo run -p pushrod-widgets --example table_view` drives a 10,000-row table headlessly and prints what it does. The Pushrod Showcase has a Table View page: `cargo run -p pushrod-showcase`.

## Design credits

Inspired by: Report-style lists in Windows; table views in Qt, GTK, and the Mac. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
