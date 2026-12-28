// Dual List Page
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

//! The Dual List page, as in the roadmap mockup: the columns of a file list, with Type to move
//! across and order, and a list of fields to export with a filter field over each list.  A line
//! at the bottom reports the chosen items after each change.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::dual_list::{ChosenChanged, DualList};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("dual_list.rs")));

/// The fields of the second dual list.
const FIELDS: [&str; 9] = [
    "Title",
    "Author",
    "Year",
    "Publisher",
    "Pages",
    "Language",
    "Rating",
    "Edition",
    "Series",
];

/// The Dual List page.
#[derive(Debug)]
pub struct DualListPage;

impl Page for DualListPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Dual List"`.
    fn name(&self) -> &'static str {
        "Dual List"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.dual_list"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.dual_list"]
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
        "Two lists side by side: move items across, and order the chosen ones."
    }

    /// Builds the page: the mockup's dual list, one with filter fields, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 440));

        label(
            ui,
            root,
            10,
            10,
            460,
            "Select Type and press >, double-click a row, or drag it across",
        );

        let columns = DualList::new(["Size", "Type", "Owner"], ["Name", "Modified"])
            .at(10, 34)
            .size(420, 150)
            .chosen_label("Shown columns");

        ui.widgets().add_child(root, Box::new(columns));

        label(ui, root, 10, 198, 460, "With a filter field over each list");

        let fields = DualList::new(FIELDS, ["Title"])
            .at(10, 222)
            .size(460, 170)
            .filters(true)
            .chosen_label("Export these");

        ui.widgets().add_child(root, Box::new(fields));

        let mut status = Text::new("Move an item to see the chosen list.")
            .at(10, 410)
            .size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the chosen items on the status line.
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
        let Some(changed) = custom.payload::<ChosenChanged>() else {
            return;
        };
        let Some(chosen) = ui.get::<DualList>(changed.id).map(DualList::chosen) else {
            return;
        };
        let message = format!("Chosen: {}", chosen.join(", "));
        // The status line is the page's last text.
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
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
