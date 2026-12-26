// Check List Page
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

//! The Check List page, as in the roadmap mockup: a list of folders under an "Include all"
//! header, and a longer list of features without one, with a partly installed (mixed) row.  A
//! line at the bottom reports the last change.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::check_list::{CheckChanged, CheckList};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::list_view::VecModel;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("check_list.rs")));

/// The Check List page.
#[derive(Debug)]
pub struct CheckListPage;

impl Page for CheckListPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Check List"`.
    fn name(&self) -> &'static str {
        "Check List"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.check_list"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.check_list"]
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
        "A list with a check box on every row, separate from the selection."
    }

    /// Builds the page: the two check lists and a line reporting the last change.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 220));

        label(ui, root, 10, 10, 220, "With a header");
        label(ui, root, 250, 10, 220, "Scrolls, with a mixed row");

        let folders = ["Documents", "Pictures", "Music", "Videos", "Downloads"];
        let mut include = CheckList::new(VecModel::new(folders))
            .header("Include all")
            .at(10, 34)
            .size(220, 124);

        include.set_checked(0, true);
        include.set_checked(2, true);
        ui.widgets().add_child(root, Box::new(include));

        let features = [
            "Editor",
            "Debugger",
            "Profiler",
            "Documentation",
            "Samples",
            "Language packs",
            "Command-line tools",
            "Fonts",
        ];
        let mut install = CheckList::new(VecModel::new(features))
            .at(250, 34)
            .size(220, 122);

        install.set_checked(0, true);
        install.set_mixed(3);
        ui.widgets().add_child(root, Box::new(install));

        let mut status = Text::new("Nothing changed yet.").at(10, 180).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each row checked or cleared on the status line.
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
        let Some(changed) = custom.payload::<CheckChanged>() else {
            return;
        };
        let Some(list) = ui.get::<CheckList>(changed.id) else {
            return;
        };
        let message = format!(
            "Row {} {}; {} checked.",
            changed.index + 1,
            if changed.checked {
                "checked"
            } else {
                "cleared"
            },
            list.checked_rows().len()
        );
        // The status line is the page's last text.
        let children = ui.widgets().children_of(root).to_vec();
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
