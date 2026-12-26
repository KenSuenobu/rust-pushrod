// Pagination Page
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

//! The Pagination page: the roadmap mockup's first page, and a table of 500 rows shown a page
//! at a time.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::pagination::Pagination;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};
use pushrod_widgets::text::Text;

/// How many rows the sample table has in all.
const ROWS: u32 = 500;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("pagination.rs")));

/// Returns the sample rows of a page.
///
/// # Arguments
///
/// * `page` - The page, from 1.
/// * `per_page` - The rows on a page.
///
/// # Returns
///
/// Each row's number and name.
fn rows_of(page: u32, per_page: u32) -> Vec<[String; 2]> {
    let first = (page - 1).saturating_mul(per_page) + 1;

    (first..=ROWS.min(first.saturating_add(per_page - 1)))
        .map(|n| [n.to_string(), format!("Sample record {n}")])
        .collect()
}

/// Returns the line that says which rows are shown.
///
/// # Arguments
///
/// * `page` - The page, from 1.
/// * `per_page` - The rows on a page.
///
/// # Returns
///
/// Such as `Rows 101 to 125 of 500`.
fn shown(page: u32, per_page: u32) -> String {
    let first = (page - 1).saturating_mul(per_page) + 1;
    let last = ROWS.min(first.saturating_add(per_page - 1));

    format!("Rows {first} to {last} of {ROWS}")
}

/// The Pagination page.
#[derive(Debug)]
pub struct PaginationPage;

impl Page for PaginationPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Pagination"`.
    fn name(&self) -> &'static str {
        "Pagination"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.pagination"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.pagination"]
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
        "Long results, a page at a time."
    }

    /// Builds the page: a pagination on its first page, and one that pages through a table.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(600, 380));

        label(ui, root, 12, 8, 576, "First page:");

        let first = Pagination::new(20).rows_per_page(25).at(12, 30);

        ui.widgets().add_child(root, Box::new(first));

        label(
            ui,
            root,
            12,
            72,
            576,
            "Paging a table: click, or Tab and use the arrows.",
        );

        let table = TableView::new(VecTable::new(rows_of(5, 25)))
            .column(TableColumn::new("Row", 80))
            .column(TableColumn::new("Name", 340))
            .at(12, 96)
            .size(442, 200);

        ui.widgets().add_child(root, Box::new(table));

        let pager = Pagination::new(ROWS / 25)
            .page(5)
            .rows_per_page(25)
            .at(12, 308);

        ui.widgets().add_child(root, Box::new(pager));

        label(ui, root, 12, 346, 576, &shown(5, 25));

        root
    }

    /// Shows the rows of the page chosen under the table.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::ValueChanged { id } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();
        // The pagination under the table is the page's last one.
        let pager = children
            .iter()
            .rev()
            .copied()
            .find(|&child| ui.get::<Pagination>(child).is_some());

        if pager != Some(*id) {
            return;
        }

        let Some(pager) = ui.get_mut::<Pagination>(*id) else {
            return;
        };
        let per_page = pager.get_rows_per_page().unwrap_or(ROWS);

        pager.set_pages(ROWS.div_ceil(per_page));

        let page = pager.get_page();

        for child in children {
            if let Some(table) = ui.get_mut::<TableView>(child)
                && let Some(model) = table.model_mut::<VecTable>()
            {
                model.reset(rows_of(page, per_page));
            }
        }

        // The status line is the page's last text.
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
            .into_iter()
            .rev()
            .find(|&child| ui.get::<Text>(child).is_some());

        if let Some(status) = status.and_then(|child| ui.get_mut::<Text>(child)) {
            status.set_text(shown(page, per_page));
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
