// Charts page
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

//! The Charts page: the roadmap mockup's line chart, grouped bars, and donut, an area chart
//! with a legend, a check box that shows all four as tables, and a line that reports what the
//! pointer is over and what was clicked.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::charts::{
    AreaSeries, BarSeries, Chart, DonutChart, LineSeries, PointClicked, PointHovered, SliceClicked,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("charts.rs")));

/// The mockup's months.
const MONTHS: [&str; 6] = ["Jun", "Jul", "Aug", "Sep", "Oct", "Nov"];

/// The mockup's first series.
const ORDERS: [f64; 6] = [12.0, 18.0, 15.0, 24.0, 30.0, 27.0];

/// The mockup's second series.
const RETURNS: [f64; 6] = [8.0, 10.0, 14.0, 13.0, 19.0, 22.0];

/// The Charts page.
#[derive(Debug)]
pub struct ChartsPage;

/// Returns what a value of a chart is, such as `Oct: 30 orders`.
fn value_text(ui: &mut ShowcaseUi<'_>, id: WidgetId, series: usize, index: usize) -> String {
    let Some(chart) = ui.get::<Chart>(id) else {
        return String::new();
    };
    let Some(found) = chart.get_series().get(series) else {
        return String::new();
    };
    let category = chart
        .get_categories()
        .get(index)
        .cloned()
        .unwrap_or_default();
    let value = found.values().get(index).copied().unwrap_or_default();

    format!("{category}: {value} {}", found.name())
}

impl Page for ChartsPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Charts"`.
    fn name(&self) -> &'static str {
        "Charts"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.charts", "extra.donut_chart"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.charts", "extra.donut_chart"]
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
        "Line, bar, area, and donut charts whose series are told apart without color."
    }

    /// Builds the page: the mockup's three charts, an area chart, a check box, and a status
    /// line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(610, 480));

        label(
            ui,
            root,
            10,
            10,
            590,
            "Rest the pointer on a value for its tooltip; click a point, a bar, or a slice",
        );

        // 1. Two lines: a filled dot and a hollow square tell them apart.
        let lines = Chart::new()
            .categories(MONTHS)
            .series(LineSeries::new("orders", ORDERS))
            .series(LineSeries::new("returns", RETURNS))
            .at(10, 34)
            .size(290, 200);

        ui.widgets().add_child(root, Box::new(lines));

        // 2. Grouped bars: a dark fill and a hollow one.  `.stacked(true)` would stack them.
        let bars = Chart::new()
            .categories(MONTHS)
            .series(BarSeries::new("orders", ORDERS))
            .series(BarSeries::new("returns", RETURNS))
            .at(310, 34)
            .size(290, 200);

        ui.widgets().add_child(root, Box::new(bars));

        // 3. A donut, with its legend.
        let shares = DonutChart::new()
            .slice("Hardware", 45.0)
            .slice("Software", 30.0)
            .slice("Support", 25.0)
            .at(10, 242)
            .size(290, 200);

        ui.widgets().add_child(root, Box::new(shares));

        // 4. Two areas and a legend.
        let areas = Chart::new()
            .categories(MONTHS)
            .series(AreaSeries::new("orders", ORDERS))
            .series(AreaSeries::new("returns", RETURNS))
            .legend(true)
            .at(310, 242)
            .size(290, 200);

        ui.widgets().add_child(root, Box::new(areas));

        let tables = CheckBox::new("Show as tables").at(10, 450).size(150, 20);

        ui.widgets().add_child(root, Box::new(tables));

        let mut status = Text::new("Nothing clicked yet.").at(170, 451).size(430, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Shows the charts as tables while the check box is checked, and reports the value under
    /// the pointer and the point or slice clicked on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();

        let message = match event {
            Event::Toggled { id, checked }
                if children.contains(id) && ui.get::<CheckBox>(*id).is_some() =>
            {
                for &child in &children {
                    if let Some(chart) = ui.get_mut::<Chart>(child) {
                        chart.set_table(*checked);
                    } else if let Some(donut) = ui.get_mut::<DonutChart>(child) {
                        donut.set_table(*checked);
                    }
                }

                return;
            }
            Event::Custom(custom) => {
                if let Some(hovered) = custom.payload::<PointHovered>() {
                    let value = value_text(ui, hovered.id, hovered.series, hovered.index);

                    format!("PointHovered: {value}")
                } else if let Some(clicked) = custom.payload::<PointClicked>() {
                    let value = value_text(ui, clicked.id, clicked.series, clicked.index);

                    format!("PointClicked: {value}")
                } else if let Some(clicked) = custom.payload::<SliceClicked>() {
                    let slice = ui
                        .get::<DonutChart>(clicked.id)
                        .and_then(|donut| donut.get_slices().get(clicked.index))
                        .map(|(name, _)| name.clone())
                        .unwrap_or_default();

                    format!("SliceClicked: {slice}")
                } else {
                    return;
                }
            }
            _ => return,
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
