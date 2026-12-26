---
sidebar_position: 4.76
title: Pagination
description: "A page navigator for long results: previous and next, page numbers with gaps, and rows per page."
---

# Pagination

Long result sets, such as the rows of a query or the hits of a search, are easier to use a page at a time. `Pagination` (module `pushrod_extra_widgets::pagination`, registered as `extra.pagination`) moves between the pages: previous and next buttons, the first and last pages, the neighbors of the current page, and `…` for the pages left out. It can also have a **Rows per page** field.

![Two paginations of 20 pages, each with Rows per page 25: on page 1, buttons 1 to 5, a gap, and 20; on page 5, button 1, a gap, 4, 5, 6, a gap, and 20](/img/screenshots/pagination.png)

```mermaid
flowchart LR
    Click["Click a button,<br/>or Space on it"] --> Page["PageChanged<br/>(ValueChanged)"]
    Rows["Type rows per page,<br/>then Return or Tab"] --> Size["PageSizeChanged<br/>(ValueChanged)"]
    Page --> App["Your application<br/>shows those rows"]
    Size --> App
```

## Creating one

The pagination holds only numbers. Show the rows of a page when it says the page changed, and give it the new number of pages when the rows per page change.

```rust checked title="src/results.rs"
use pushrod::engine::Engine;
use pushrod_extra_widgets::pagination::{Pagination, PaginationCallbacks};
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// How many results there are.
const RESULTS: u32 = 500;

/// Returns the rows of a page.
///
/// # Arguments
///
/// * `page` - The page, from 1.
/// * `rows` - The rows on a page.
fn rows_of(page: u32, rows: u32) -> Vec<[String; 1]> {
    let first = (page - 1) * rows + 1;

    (first..=RESULTS.min(first + rows - 1))
        .map(|n| [format!("Sample record {n}")])
        .collect()
}

/// Adds a table of results and the pagination under it.
///
/// # Arguments
///
/// * `engine` - The engine to add them to.
pub fn build(engine: &mut Engine<()>) {
    let table = engine.add_widget(
        TableView::new(VecTable::new(rows_of(1, 25)))
            .column(TableColumn::new("Name", 400))
            .at(20, 20)
            .size(444, 300),
    );
    let pager = engine.add_widget(
        Pagination::new(RESULTS.div_ceil(25))
            .rows_per_page(25)
            .at(20, 330),
    );

    engine.on_page_change(pager, move |_, ui, id, page| {
        let Some(pager) = ui.widgets().get_as::<Pagination>(id) else {
            return;
        };
        let rows = pager.get_rows_per_page().unwrap_or(25);

        if let Some(model) = ui
            .widgets()
            .get_as_mut::<TableView>(table)
            .and_then(TableView::model_mut::<VecTable>)
        {
            model.reset(rows_of(page, rows));
        }
    });
    engine.on_page_size_change(pager, move |_, ui, id, rows| {
        let Some(pager) = ui.widgets().get_as_mut::<Pagination>(id) else {
            return;
        };

        pager.set_pages(RESULTS.div_ceil(rows));

        let page = pager.get_page();

        if let Some(model) = ui
            .widgets()
            .get_as_mut::<TableView>(table)
            .and_then(TableView::model_mut::<VecTable>)
        {
            model.reset(rows_of(page, rows));
        }
    });
}
```

| Method | What it does |
|---|---|
| `Pagination::new(pages)` | On page 1 of `pages`, 26 pixels high and as wide as its buttons. 0 pages is taken as 1. |
| `.page(n)`, `set_page(n)`, `get_page()` | The current page, from 1. |
| `set_pages(n)`, `get_pages()` | The number of pages. The current page stays among them. |
| `.rows_per_page(n)`, `set_rows_per_page(n)`, `get_rows_per_page()` | Shows the field with `n` rows, up to 100,000; 0 removes it. |
| `.at(x, y)`, `.size(w, h)` | Position and size. |

Setting these from code emits no event. A pagination left at its default width is resized when the number of pages or the field changes.

In a form file, `extra.pagination` takes the common properties, `pages`, `page`, and `rows_per_page` (0 for no field).

The field is the `rows` part, a [text field](../widgets/text-field.md) you can retrieve and restyle.

## Which pages are shown

Seven pages or fewer are all shown. With more, there are always seven places between the arrows:

| Current page of 20 | Shown |
|---|---|
| 1 to 4 | 1 2 3 4 5 … 20 |
| 5 to 16, here 5 | 1 … 4 5 6 … 20 |
| 17 to 20 | 1 … 16 17 18 19 20 |

## Mouse and keyboard

| Input | What it does |
|---|---|
| Click a button | Shows that page, or the previous or next one. Releasing away from it does nothing. |
| Left, Up / Right, Down | Moves the focus outline to the previous or next button, wrapping around. Left and Right swap in a right-to-left window, where the row is mirrored. |
| Home / End | Moves the focus outline to the button of the first / last page. |
| Space, Return | Chooses the outlined button. |
| Tab | Goes from the buttons to the rows-per-page field. |
| Return, or leaving the field | Takes the rows per page typed. An empty field or 0 puts the old number back. |

The previous button on the first page and the next button on the last look like the others, but do nothing, and the arrow keys skip them.

A screen reader hears the page, such as "Page 5 of 20", and while the pagination has focus, the outlined button.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `PageChanged { id, page }` | A page is chosen | `on_page_change(id, \|state, ui, id, page\| ..)` |
| `PageSizeChanged { id, rows }` | Rows per page changed | `on_page_size_change(id, \|state, ui, id, rows\| ..)` |
| `ValueChanged { id }` | Either of the above | `on_value_change(id, \|state, ui\| ..)` |

`PageChanged` and `PageSizeChanged` are [custom events](../events/custom-events.md); their callbacks come from the `PaginationCallbacks` trait, implemented for `Engine`.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Pagination**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: Web and data-table pagination controls. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.
