---
sidebar_position: 9.58
title: Filter field
description: "A search box that hides the rows of a list, table, or tree that do not match what is typed, and keeps the parents of a match in a tree."
---

# Filter field

`FilterField` (module `pushrod_extra_widgets::filter_field`, registered as `extra.filter_field`) is a **search box bound to a list, table, or tree**. As you type, the view hides the rows that do not match, so no application has to wire a field to a view by hand with its own matching rules.

![Three steps: a filter field above a tree of Documents, Letters, Reports, q3.txt, and q4.txt; q4 typed, so only Documents, Reports, and q4.txt remain (FilterChanged, 1 match); and zz typed, so the view says No matches](/img/screenshots/filter-field.png)

- **The field** is a standard [text field](../widgets/text-field.md) with a magnifier at its start, the clear button at its end, and the placeholder `Filter`.
- **Matching** ignores case and looks for the text anywhere in a row. An empty field matches everything. A closure replaces the rule.
- **Lists, tables, and trees:** a table matches when any of its cells do, or any of the columns you choose. A tree keeps every parent of a match and opens it.
- **Down** moves the focus from the field into the view.
- **No matches:** the view shows one row that says so.

A view shows what its data gives it, so the filtering happens in the data. Wrap the data the view is made from in `FilteredList`, `FilteredTable`, or `FilteredTree`, and give the wrapper the field's `Filter`. The field tells the view to read its data again whenever the text changes.

```mermaid
flowchart LR
    T[typing] --> F[FilterField]
    F -- query --> S[Filter]
    S --> W[FilteredList / FilteredTable / FilteredTree]
    F -- read the data again --> V[bound view]
    V -- rows --> W
    F -- FilterChanged --> A[application callbacks]
```

## Creating it

The wrapper needs the field's filter, and the field needs the view's ID, so make the field first and bind it once the view exists:

```rust checked title="src/names.rs"
use pushrod::engine::Engine;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::filter_field::{FilterField, FilterFieldCallbacks, FilteredList};
use pushrod_widgets::list_view::{ListView, VecModel};

/// What the user searched for.
#[derive(Debug, Default)]
pub struct Session {
    /// The text of the last search, and how many names matched.
    pub last: Option<(String, usize)>,
}

/// Adds a list of names with a filter field above it.
///
/// # Arguments
///
/// * `engine` - The engine to add them to.
///
/// # Returns
///
/// The filter field's ID and the list's ID.
pub fn build(engine: &mut Engine<Session>) -> (WidgetId, WidgetId) {
    let field = FilterField::new().at(12, 12).size(240, 26);
    let filter = field.filter();
    let field = engine.add_widget(field);
    let names = FilteredList::new(VecModel::new(["Ada", "Grace", "Alan"]), filter);
    let list = engine.add_widget(ListView::new(names).at(12, 44).size(240, 120));

    engine
        .widgets()
        .get_as_mut::<FilterField>(field)
        .unwrap()
        .set_view(list);
    engine.on_filter_change(field, |session, _ui, changed| {
        session.last = Some((changed.text.clone(), changed.matches));
    });
    (field, list)
}
```

`FilterField::bind(view)` makes a field for a view whose ID is already known. For a table, use `FilteredTable::new(model, column_count, filter)`; for a tree, `FilteredTree::new(source, column_count, filter)`.

## Choosing what matches

| Builder method | Effect |
|---|---|
| `matcher(\|query, text\| ..)` | replaces the rule; it gets what was typed and the text of a row or cell, and is not called while the field is empty |
| `columns([0, 2])` | a table or tree matches only in these columns; all by default |
| `no_match_text("Nothing here")` | the text of the row shown when nothing matches; `No matches` by default |
| `placeholder("Filter names")` | what the field shows while empty; `Filter` by default |

Rows shown by a wrapper are numbered as the view sees them. `FilteredList::source_index` and `FilteredTable::source_index` give the row of your own data a view row stands for (and `None` for the "No matches" row); `inner` and `inner_mut` give your data back. A tree's items keep their own numbers.

## Events and callbacks

| Event emitted | When | Application callback |
|---|---|---|
| `FilterChanged { id, text, matches }` | Text edited, once the view shows the matching rows | `on_filter_change(id, ..)` |

`FilterChanged` is a [custom event](../events/custom-events.md); its callback comes from the `FilterFieldCallbacks` trait, implemented for `Engine`. `matches` counts the rows that match; in a tree, the parents kept only because they hold a match are not counted. Changes made from code emit nothing.

Like every Pushrod widget, it can also receive application-defined custom events in `handle_event` and emit its own.

## Notes

- **Trees are searched whole:** a `FilteredTree` looks at up to 100 000 items each time the text changes.
- **A tree opens the parents of matches** and leaves them open when the field is cleared.
- **After changing your data** with `inner_mut`, the view filters again on its next frame; for a tree, call `TreeView::refresh` too.
- **Selection:** the view forgets its selection when the rows shown change.

## Try it

Run `cargo run -p pushrod-extra-showcase` and pick **Filter Field**: see [The Extra Showcase](extra-showcase.md).

## Design credits

Inspired by: KDE KTreeWidgetSearchLine, GTK GtkSearchEntry with filter models, macOS search fields in source lists. Names, look, and behavior are Pushrod's own. See [where the designs come from](../design-philosophy.md#where-the-designs-come-from) for every widget.

## Planned

- Highlighting the matched text in the rows.
- Golden screenshots from the Showcase tour; until then the image above is the design mockup.
