// Icon Grid Page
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

//! The Icon Grid page, as in the roadmap mockup: the eight documents in four columns, to select
//! with clicks and the rubber band, rename with F2, and drag into a new order; and a folder of
//! four hundred files whose cells are made only as they scroll into view.  A line at the bottom
//! reports what was selected, opened, or renamed.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::icon_grid::{IconActivated, IconGrid, IconItem, Renamed};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("icon_grid.rs")));

/// The document icon of the mockup: a box with a gray bar.
const DOCUMENT: &[u8] = include_bytes!("../../../assets/icon-grid/document.png");

/// The mockup's documents.
const DOCUMENTS: [&str; 8] = [
    "Report", "Notes", "Budget", "Photo", "Draft", "Plan", "Ideas", "Todo",
];

/// How many files the second grid shows.
const FILES: usize = 400;

/// The Icon Grid page.
#[derive(Debug)]
pub struct IconGridPage;

impl Page for IconGridPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Icon Grid"`.
    fn name(&self) -> &'static str {
        "Icon Grid"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.icon_grid"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.icon_grid"]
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
        "Icons with captions in a grid: rubber-band selection, rename in place, drag and drop."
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
        let root = page_root(ui, size(480, 388));
        let document = pushrod::image_data::register(DOCUMENT);

        label(
            ui,
            root,
            10,
            10,
            460,
            "Documents: drag a band, press F2 to rename, drag icons to reorder",
        );
        label(
            ui,
            root,
            10,
            190,
            460,
            "Four hundred files: only the cells in view are made",
        );

        let documents: Vec<IconItem> = DOCUMENTS
            .iter()
            .map(|caption| IconItem::new(document.clone(), *caption))
            .collect();
        let grid = IconGrid::new(documents).at(10, 34).size(330, 140);

        ui.widgets().add_child(root, Box::new(grid));

        let files: Vec<IconItem> = (1..=FILES)
            .map(|n| IconItem::new(document.clone(), format!("File {n:03}")))
            .collect();
        let grid = IconGrid::new(files).at(10, 214).size(460, 140);

        ui.widgets().add_child(root, Box::new(grid));

        let mut status = Text::new("Nothing selected yet.").at(10, 362).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the selection, the icon opened, or the new caption on the status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let children = ui.widgets().children_of(root).to_vec();
        let message = match event {
            Event::SelectionChanged { id } if children.contains(id) => {
                let Some(grid) = ui.get::<IconGrid>(*id) else {
                    return;
                };
                let captions: Vec<String> = grid
                    .selection()
                    .into_iter()
                    .filter_map(|index| grid.caption(index))
                    .collect();

                if captions.is_empty() {
                    "Nothing selected.".to_string()
                } else {
                    format!("Selected: {}", captions.join(", "))
                }
            }
            Event::Custom(custom) => {
                if let Some(activated) = custom.payload::<IconActivated>() {
                    let Some(grid) = ui.get::<IconGrid>(activated.id) else {
                        return;
                    };

                    format!(
                        "Opened: {}",
                        grid.caption(activated.index).unwrap_or_default()
                    )
                } else if let Some(renamed) = custom.payload::<Renamed>() {
                    format!("Renamed to {}", renamed.text)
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
