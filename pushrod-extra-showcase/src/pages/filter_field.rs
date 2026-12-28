// Filter Field Page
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

//! The Filter Field page, as in the roadmap mockup: a field bound to a tree of documents, where a
//! match keeps its parents open, and a field bound to a list of names.  Typing something that
//! is not there shows "No matches".  A line at the bottom reports what the filter found.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::filter_field::{FilterChanged, FilterField, FilteredList, FilteredTree};
use pushrod_extra_widgets::tree_view::{TreeView, VecTree};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::list_view::{ListView, VecModel};
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("filter_field.rs")));

/// The documents of the mockup's tree.
const DOCUMENTS: &str =
    "Documents\n\tLetters\n\t\tada.txt\n\tReports\n\t\tq3.txt\n\t\tq4.txt\nPictures";

/// The names in the list.
const NAMES: [&str; 8] = [
    "Ada", "Grace", "Alan", "Margaret", "Barbara", "Edsger", "Donald", "Dennis",
];

/// The Filter Field page.
#[derive(Debug)]
pub struct FilterFieldPage;

impl Page for FilterFieldPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Filter Field"`.
    fn name(&self) -> &'static str {
        "Filter Field"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.filter_field"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.filter_field"]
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
        "A search box that hides what does not match in a list, table, or tree."
    }

    /// Builds the page: a tree and a list, each with its filter field, and a status line.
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

        label(
            ui,
            root,
            10,
            10,
            460,
            "Type q4: the match keeps Documents and Reports open",
        );

        let field = FilterField::new().at(10, 34).size(460, 26);
        let filter = field.filter();
        let field = ui.widgets().add_child(root, Box::new(field));
        let tree = TreeView::new(FilteredTree::new(VecTree::outline(DOCUMENTS), 1, filter))
            .at(10, 66)
            .size(460, 130);
        let tree = ui.widgets().add_child(root, Box::new(tree));

        if let Some(field) = ui.get_mut::<FilterField>(field) {
            field.set_view(tree);
        }

        label(ui, root, 10, 206, 460, "A list: Down moves into it");

        let field = FilterField::new()
            .placeholder("Filter names")
            .at(10, 230)
            .size(460, 26);
        let filter = field.filter();
        let field = ui.widgets().add_child(root, Box::new(field));
        let list = ListView::new(FilteredList::new(VecModel::new(NAMES), filter))
            .at(10, 262)
            .size(460, 90);
        let list = ui.widgets().add_child(root, Box::new(list));

        if let Some(field) = ui.get_mut::<FilterField>(field) {
            field.set_view(list);
        }

        let mut status = Text::new("Type in a field to filter.")
            .at(10, 362)
            .size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports what a filter found on the status line.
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
        let Some(changed) = custom.payload::<FilterChanged>() else {
            return;
        };
        let message = match changed.matches {
            0 => format!("\"{}\": no matches", changed.text),
            1 => format!("\"{}\": 1 match", changed.text),
            n => format!("\"{}\": {n} matches", changed.text),
        };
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
