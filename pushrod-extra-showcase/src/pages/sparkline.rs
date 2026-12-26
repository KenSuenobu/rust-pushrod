// Sparkline Page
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

//! The Sparkline page: the roadmap mockup's three rows, bars, min and max markers with a
//! reference line, and the same trends drawn in a table's cells.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::sparkline::Sparkline;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::separator::Separator;
use pushrod_widgets::table_view::{TableColumn, TableView, VecTable};

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("sparkline.rs")));

/// The Sparkline page.
#[derive(Debug)]
pub struct SparklinePage;

impl Page for SparklinePage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Sparkline"`.
    fn name(&self) -> &'static str {
        "Sparkline"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.sparkline"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.sparkline"]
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
        "A trend the size of a word, for a table cell or a line of text."
    }

    /// Builds the page: the mockup's rows, bars, markers, and a table that draws a column as
    /// sparklines.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(600, 360));
        let rows: [(&str, [f64; 8]); 3] = [
            ("Orders", [3.0, 5.0, 4.0, 6.0, 8.0, 7.0, 9.0, 12.0]),
            ("Returns", [4.0, 3.0, 3.0, 2.0, 3.0, 2.0, 1.0, 1.0]),
            ("Signups", [2.0, 2.0, 5.0, 3.0, 6.0, 4.0, 7.0, 6.0]),
        ];

        label(
            ui,
            root,
            12,
            8,
            576,
            "Trend only, no axes; the last point marked. One scale, 0 to 12.",
        );

        for (n, (name, values)) in rows.into_iter().enumerate() {
            let y = 36 + n as i32 * 38;

            label(ui, root, 12, y, 90, name);
            label(ui, root, 320, y, 40, &values[7].to_string());

            for widget in [
                Box::new(Sparkline::new(values).range(0.0, 12.0).at(117, y - 3)) as Box<dyn Widget>,
                Box::new(Separator::horizontal(356).at(12, y + 30)),
            ] {
                ui.widgets().add_child(root, widget);
            }
        }

        label(ui, root, 400, 36, 190, "Bars");
        label(ui, root, 400, 98, 190, "Min, max, and a target");

        let orders = rows[0].1;
        let signups = rows[2].1;

        for sparkline in [
            Sparkline::new(orders).bars(true).at(400, 58),
            Sparkline::new(signups)
                .min_max(true)
                .reference(5.0)
                .at(400, 120),
        ] {
            ui.widgets().add_child(root, Box::new(sparkline));
        }

        label(ui, root, 12, 160, 576, "In a table's cells:");

        let cells = rows.map(|(name, values)| {
            let trend: Vec<String> = values.iter().map(f64::to_string).collect();

            [name.to_string(), trend.join(", "), values[7].to_string()]
        });
        let table = TableView::new(VecTable::new(cells))
            .row_height(38)
            .column(TableColumn::new("Name", 108))
            .column(TableColumn::new("Trend", 183).sortable(false))
            .column(TableColumn::new("Last", 60))
            .cell_painter(1, Sparkline::new([]).range(0.0, 12.0).cell_painter())
            .at(12, 182)
            .size(356, 140);

        ui.widgets().add_child(root, Box::new(table));

        root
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
