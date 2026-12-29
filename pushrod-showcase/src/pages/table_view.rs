//! The Table View page: columns that sort and resize, over fictional files.

use super::{label, page_root, remember};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::SelectionMode;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// Table View: a header row, sortable and resizable columns, and per-column alignment.
pub struct TableViewPage;

impl Page for TableViewPage {
    fn name(&self) -> &'static str {
        "Table View"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Rows with several fields: click a header to sort, drag its edge to resize."
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.table_view"]
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Click a header to sort; drag its right edge to resize",
        );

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
        .at(10, 36)
        .size(360, 154)
        .selection_mode(SelectionMode::Multiple)
        .column(TableColumn::new("Name", 150))
        .column(TableColumn::new("Size", 80).align(TextJustify::Right))
        .column(TableColumn::new("Modified", 110).sortable(false));

        table.sort_by(1, false);
        table.select(1);
        let table = ui.widgets().add_child(root, Box::new(table));

        remember(ui, table, "table_view.files");

        ui.widgets().add_child(
            root,
            Box::new(
                TableView::new(VecTable::new(Vec::<[&str; 1]>::new()))
                    .at(380, 36)
                    .size(130, 154)
                    .column(TableColumn::new("Name", 110))
                    .placeholder("No matches"),
            ),
        );

        label(
            ui,
            root,
            10,
            200,
            480,
            "Size sorts as numbers, Name as text; Modified is not sortable",
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("table_view.rs")
    }
}
