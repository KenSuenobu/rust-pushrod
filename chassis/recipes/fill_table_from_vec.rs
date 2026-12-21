// title: Fill a table from a Vec
// summary: Replaces the rows of a table with a Vec of rows, one cell per column.
// use: pushrod_widgets::table_view::TableView
// use: pushrod_widgets::table_view::VecTable
// widget: table pushrod.table_view OrdersTable
// helper: widget_named
let rows = vec![["Order 1001", "Pending"], ["Order 1002", "Shipped"]];

if let Some(model) = widget_named(ui.widgets(), "{{table}}")
    .and_then(|id| ui.get_mut::<TableView>(id))
    .and_then(|table| table.model_mut::<VecTable>())
{
    model.reset(rows);
}
