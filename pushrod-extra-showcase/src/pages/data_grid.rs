// Data Grid Page
// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The Data Grid page, as in the roadmap mockup: an order whose cells are edited in place, with
//! a quantity that must be positive, a new-row line, and Delete; and a list of tasks with a
//! choice, a date, and a check box in each row.  A line at the bottom reports what was edited,
//! added, deleted, or refused.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::data_grid::{
    CellEdited, CellEditor, CellRefused, DataGrid, GridColumn, RowAdded, RowsDeleted,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::table_view::VecTable;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("data_grid.rs")));

/// The Data Grid page.
#[derive(Debug)]
pub struct DataGridPage;

impl Page for DataGridPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Data Grid"`.
    fn name(&self) -> &'static str {
        "Data Grid"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.data_grid"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.data_grid"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "A table whose cells are edited in place, with typed editors and rows to add and delete."
    }

    /// Builds the page: the two grids and a line reporting what happened.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 364));

        label(
            ui,
            root,
            10,
            10,
            460,
            "An order: double-click, press F2, or type to edit a cell",
        );
        label(
            ui,
            root,
            10,
            172,
            460,
            "Tasks: a choice, a date, and a check box in each row",
        );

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
            .at(10, 34)
            .size(330, 126);

        ui.widgets().add_child(root, Box::new(grid));

        let tasks = VecTable::new([
            ["Order paper", "Done", "2026-11-20", "true"],
            ["Call the printer", "Doing", "2026-11-24", "false"],
            ["Send the invoices", "To do", "", "false"],
        ]);
        let grid = DataGrid::new(tasks)
            .column(GridColumn::new("Task", 170))
            .column(
                GridColumn::new("Status", 100)
                    .editor(CellEditor::choice(["To do", "Doing", "Done"])),
            )
            .column(GridColumn::new("Due", 130).editor(CellEditor::Date))
            .column(GridColumn::new("Billed", 58).editor(CellEditor::CheckBox))
            .at(10, 196)
            .size(460, 126);

        ui.widgets().add_child(root, Box::new(grid));

        let mut status = Text::new("Nothing edited yet.").at(10, 334).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the cell edited, the row added, the rows deleted, or why a value was refused on
    /// the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Custom(custom) = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();
        let message = if let Some(edited) = custom.payload::<CellEdited>() {
            let Some(grid) = ui.get::<DataGrid>(edited.id) else {
                return;
            };
            let title = &grid.columns()[edited.column].title;

            format!(
                "{title} of row {}: {}",
                edited.row + 1,
                grid.cell(edited.row, edited.column)
            )
        } else if let Some(added) = custom.payload::<RowAdded>() {
            format!("Added row {}", added.row + 1)
        } else if let Some(deleted) = custom.payload::<RowsDeleted>() {
            let Some(grid) = ui.get::<DataGrid>(deleted.id) else {
                return;
            };

            format!("Deleted: {} rows left", grid.row_count())
        } else if let Some(refused) = custom.payload::<CellRefused>() {
            refused.message.clone()
        } else {
            return;
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(message);
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
