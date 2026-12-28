---
sidebar_position: 9.57
title: Data grid
description: "A table whose cells are edited in place: an editor for each column, spreadsheet keys, validation, and rows the user adds and deletes through the data source."
---

# Data grid

`DataGrid` (module `pushrod_extra_widgets::data_grid`, registered as `extra.data_grid`) is a **table whose cells are edited in place**: an order's lines, a list of contacts, a budget. The standard [table view](../widgets/table-view.md) is read-only on purpose; the data grid builds on it for data entry.

![Four steps: an order with Item, Qty, Price, and Paid columns, three rows, and a gray new-row line; F2 on the Qty of Pens puts a text field over the cell; Return keeps 12 and the cell cursor, a thick border, stands on Price (CellEdited); and a quantity of -3 is refused, the cell keeps its thick border and the message Qty must be positive shows below](/img/screenshots/data-grid.png)

- **It shows its rows in a table view**: the header, the columns that resize, the sort by a click on a header, and the scrolling are the table's.
- **A cell cursor** marks the cell the keyboard is on, with a thick border.
- **Each column has an editor**: text, number, check box, choice, or date.
- **Spreadsheet keys:** double-click, F2, or typing starts editing; Return keeps the value and moves down, Tab moves right, Escape drops it.
- **Validation:** a closure can refuse a value. The editor stays open and the cell keeps a thick border until the value is accepted or dropped.
- **Rows:** an optional `+ new row` line after the last row, and Delete for the selected rows.
- **Every change goes through the data source**, which can refuse it.

```mermaid
flowchart LR
    U[click, key, or typing] --> G[DataGrid]
    G -- cells in view --> S[GridSource]
    G -- set_cell / add_row / remove_rows --> S
    G -- shows the rows in --> T[table view]
    G -- places over the cell --> E[text field, choice button, or date picker]
    G -- CellEdited / RowAdded / RowsDeleted / CellRefused --> A[application callbacks]
```

## Creating it

```rust checked title="src/order.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::data_grid::{CellEditor, DataGrid, DataGridCallbacks, GridColumn};
use pushrod_widgets::table_view::VecTable;

/// What the user did in the grid.
#[derive(Debug, Default)]
pub struct Session {
    /// The cells edited so far, as row and column, newest last.
    pub edited: Vec<(usize, usize)>,
    /// How many times rows were added or deleted.
    pub row_changes: usize,
    /// Why the last value was refused.
    pub problem: Option<String>,
}

/// Adds an order whose quantities must be positive.
///
/// # Arguments
///
/// * `engine` - The engine to add the grid to.
///
/// # Returns
///
/// The grid's ID.
pub fn build(engine: &mut Engine<Session>) -> WidgetId {
    let order = VecTable::new([
        ["Paper", "4", "12.00", "true"],
        ["Pens", "10", "8.50", "false"],
        ["Stapler", "1", "15.25", "true"],
    ]);
    let grid = DataGrid::new(order)
        .column(GridColumn::new("Item", 140))
        .column(GridColumn::new("Qty", 60).editor(CellEditor::Number))
        .column(
            GridColumn::new("Price", 80)
                .editor(CellEditor::Number)
                .align(TextJustify::Right),
        )
        .column(GridColumn::new("Paid", 48).editor(CellEditor::CheckBox))
        .validate(|_row, column, text| {
            if column == 1 && text.parse::<f64>().is_ok_and(|qty| qty <= 0.0) {
                return Err("Qty must be positive".to_string());
            }

            Ok(())
        })
        .new_row(true)
        .deletable(true)
        .at(10, 10)
        .size(330, 126);
    let grid = engine.add_widget(grid);

    engine.on_cell_edit(grid, |session, _ui, edited| {
        session.edited.push((edited.row, edited.column));
        session.problem = None;
    });
    engine.on_rows_change(grid, |session, _ui, _id| session.row_changes += 1);
    engine.on_cell_refuse(grid, |session, _ui, refused| {
        session.problem = Some(refused.message.clone());
    });
    grid
}
```

| Builder | What it sets | Default |
|---|---|---|
| `DataGrid::new(source)` | The rows, from any `GridSource`, such as a `VecTable`. There are no columns yet. | |
| `.column(GridColumn)` | Adds a column at the right. Add every column before adding the grid to a window. | |
| `.validate(\|row, column, text\| ..)` | A rule for new values: `Ok(())` accepts the text, `Err(message)` refuses it. | Every value is accepted |
| `.new_row(bool)` | Shows the `+ new row` line after the last row. | `false` |
| `.deletable(bool)` | Lets Delete delete rows. | `false` |
| `.at(x, y)` | The position. | 0, 0 |
| `.size(w, h)` | The size, the frame and the header included. Set it before adding the grid: rows are created for this height. | 330, 126: the header and five rows |

In a form file, `extra.data_grid` takes the common properties, `columns` (text, the titles separated by commas, each optionally followed by a colon and its editor: `text`, `number`, `check`, or `date`; such as `Item, Qty:number, Paid:check`), `rows` (text, one row per line, its cells separated by tabs), `new_row` (bool), and `deletable` (bool).

## Columns and editors

`GridColumn::new(title, width)` makes a left-aligned column of text. `.editor(CellEditor)` sets how its cells are edited, `.align(TextJustify)` aligns its title and cells, and `.read_only(true)` shows its cells without ever editing them.

| Editor | The cell holds | Edited with |
|---|---|---|
| `CellEditor::Text` | Any text. | A [text field](../widgets/text-field.md) over the cell. |
| `CellEditor::Number` | A number. | A text field. Text that is not a number is refused. |
| `CellEditor::CheckBox` | `true` or `false`. | A click on the box, or Space. There is no editor to open. |
| `CellEditor::choice([..])` | One of the choices. | A [choice button](../widgets/choice-button.md) over the cell, whose list opens at once. |
| `CellEditor::Date` | A day written as `2026-11-24`, or nothing. | A [date picker](date-picker.md) over the cell, which shows the date in the locale's format. |

The cells are text, as in a table view: a check box cell holds the text `true` or `false`, and a date cell holds the day in the form `2026-11-24` whatever the locale.

## The source

`GridSource` is the trait the grid reads and writes. It is a `TableModel`, which gives the row count and each cell's text (see [table view](../widgets/table-view.md)), with three more methods:

| Method | What it does |
|---|---|
| `set_cell(row, column, text)` | Replaces a cell's text with what the user entered. Returns `false` to refuse it. |
| `add_row()` | Adds an empty row, for the new-row line, and returns its index. Returns `None` to refuse. The default refuses. |
| `remove_rows(rows)` | Deletes rows, given in ascending order. Returns `false` to refuse. The default refuses. |

`VecTable` implements all of them, and takes every change. Implement the trait for a database or a file to check what it is given.

## Reading and changing it

| Method | What it does |
|---|---|
| `row_count()`, `cell(row, column)` | How many rows the source has, and a cell's text. |
| `columns()` | The columns, left to right. |
| `cursor()` | The cell the keyboard is on, as a row and a column. With a new-row line, the row may be `row_count()`: the line itself. |
| `set_cursor(row, column)` | Puts the cell cursor on a cell and scrolls it into view. Returns `false` if there is no such cell. |
| `editing()` | The cell being edited, or `None`. |
| `start_editing(row, column)` | Starts editing a cell, as F2 does. Returns `false` if there is no such cell, or its column is read-only. |
| `refused()` | Why the value in the open editor was refused, while the cell is marked. |
| `update_source::<T>(\|source\| ..)` | Changes the source, then shows the result. Any editing ends without keeping its value. Returns `false` if the source is not a `T`. |

The parts are `table` (the [table view](../widgets/table-view.md), which draws the cells and holds the selected rows), `editor` (the text field), `choice` (the choice button), `date` (the date picker), each shown while it edits a cell, and `cursor:0` to `cursor:3` (the four sides of the cell cursor).

## Mouse and keyboard

The keyboard focus is on the grid itself; the cell cursor shows while it has the focus.

| Input | What it does |
|---|---|
| **Click** a cell | Moves the cell cursor there. No row is selected. |
| **Shift-click** a row | Selects the rows from the cursor's to this one. |
| **Ctrl-click** (**Command-click** on macOS) | Adds the row to the selection, or takes it out. |
| **Arrow keys**, **Page Up** / **Page Down** | Move the cell cursor. **Shift+Up** and **Shift+Down** select rows. |
| **Home** / **End** | Go to the first or last column. |
| **Double-click**, **F2**, or typing | Starts editing the cell. Typing replaces what the cell holds; double-click and F2 select it. |
| **Click** a check box, or **Space** on it | Checks or clears it. |
| **Return** while editing | Keeps the value and moves down. |
| **Tab** / **Shift+Tab** while editing | Keeps the value and moves right or left; past the end of a row, to the next or the previous row. |
| **Escape** while editing | Leaves the cell as it was. |
| **Click** elsewhere while editing | Keeps the value. |
| **Delete** | With `.deletable(true)`, deletes the selected rows, or the cursor's row when none is selected. |
| **Click** a header | Sorts by that column, as in a table view. While a cell is edited, the click only ends the editing. |

Editing the `+ new row` line asks the source for a new row, and edits that row.

```mermaid
stateDiagram-v2
    [*] --> Moving
    Moving --> Editing: double-click, F2, or typing
    Editing --> Moving: Return, Tab (CellEdited)
    Editing --> Moving: Escape
    Editing --> Editing: value refused (CellRefused)
    Moving --> Moving: Delete (RowsDeleted)
    Moving --> Editing: edit the new-row line (RowAdded)
```

## Validation

A value is refused when:

- it does not suit the column's editor (`Not a number`, `Not a date`),
- the `validate` closure returns `Err(message)`, or
- the source's `set_cell` returns `false`.

After **Return** or **Tab**, the editor stays open and the cell gets a thick border; `refused()` gives the message. Another value, or **Escape**, clears it. After a click elsewhere, the cell is left as it was. Either way the grid posts `CellRefused` with the message, for the application to show.

## Events

| Event | When | Callback |
|---|---|---|
| `CellEdited { id, row, column }` | The user changed a cell, and the source took the value | `on_cell_edit(id, \|state, ui, edited\| ..)` |
| `RowAdded { id, row }` | The user edited the new-row line, and the source added a row | `on_rows_change(id, \|state, ui, id\| ..)` |
| `RowsDeleted { id }` | The user pressed Delete, and the source deleted the rows | `on_rows_change(id, \|state, ui, id\| ..)` |
| `CellRefused { id, row, column, message }` | A value the user entered was refused | `on_cell_refuse(id, \|state, ui, refused\| ..)` |

All four are [custom events](../events/custom-events.md) whose payload is the struct of the same name; their callbacks come from the `DataGridCallbacks` trait, implemented for `Engine`. A value that is the same as before changes nothing and posts nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **Events from code:** `set_cursor`, `start_editing`, and `update_source` post nothing, except that a check box changed by `start_editing` posts `CellEdited`, as a click on it does.
- **Selected rows:** they are the table's. Read them from the `table` part with `TableView::selected_rows`; a Ctrl-click emits the table's `SelectionChanged`.
- **Sorting:** a click on a header asks the source to sort, as `TableModel::sort` describes. The new-row line stays last.
- **Scrolling while editing:** scrolling the cell being edited out of view keeps its value, as a click elsewhere does.
- **Right to left:** the columns keep their order, as in a table view.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Data Grid**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Delphi TStringGrid and TDBGrid, Qt QTableView with item delegates, Win32 grid controls, GTK editable cell renderers. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
