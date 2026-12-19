//! The `TableViewPage` form: a header row, sortable and resizable columns, and per-column
//! alignment.
//!
//! The form holds the labels and a host panel where the table goes.  A form file cannot hold a
//! table view yet, so [`setup`] puts one in the panel.

use crate::app::{AppState, put, remember};
use crate::generated::ids::table_view_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::paint::TextJustify;
use pushrod_widgets::list_view::SelectionMode;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// Puts the table of files in its host panel.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();
    let mut table = TableView::new(VecTable::new([
        ["Report.txt", "12", "2026-01-04"],
        ["Notes.txt", "3", "2026-01-09"],
        ["Budget.csv", "48", "2026-01-12"],
        ["Photo.png", "2048", "2026-01-15"],
        ["Draft.md", "7", "2026-01-21"],
        ["Archive.zip", "512", "2026-02-02"],
        ["Todo.txt", "1", "2026-02-09"],
        ["Slides.pdf", "96", "2026-02-14"],
    ]))
    .selection_mode(SelectionMode::Multiple)
    .column(TableColumn::new("Name", 150))
    .column(TableColumn::new("Size", 80).align(TextJustify::Right))
    .column(TableColumn::new("Modified", 110).sortable(false));

    table.sort_by(1, false);
    table.select(1);

    if let Some(table) = put(cache, form, w::TABLE_HOST, table) {
        // The name is what the column widths and the sort order are remembered under.
        remember(cache, table, "table_view.files");
    }
}
