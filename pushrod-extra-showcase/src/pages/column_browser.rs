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

//! The Column Browser page, as in the roadmap mockup: a browser of folders whose columns scroll
//! sideways as the path gets deeper, and one with a preview pane that describes the selected
//! file.  A line at the bottom reports the path selected or opened.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::column_browser::{ColumnBrowser, PathActivated, PathSelected};
use pushrod_extra_widgets::tree_view::VecTree;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("column_browser.rs")));

/// The mockup's folders: one item per line, a tab deeper for each level.
const FOLDERS: &str = "Applications\nLibrary\nSystem\nUsers\n\tuser\n\t\tDesktop\n\
\t\tDocuments\n\t\t\tletter.txt\n\t\t\treport.txt\n\t\tMusic\n\t\tProjects\n\
\t\t\tnotes-app\n\t\t\tpushrod\n\t\t\t\tCargo.toml\n\t\t\t\tREADME.md\n\t\t\t\tsrc\n\
\t\t\t\texamples\n\t\t\tsample-game\n\tguest\n\tshared";

/// A project's files: the name, then a tab and what the preview pane says about the file.
const FILES: &str = "docs\n\tguide.md\tMarkdown document, 12 KB\n\
\tchanges.md\tMarkdown document, 3 KB\nsrc\n\tmain.rs\tRust source, 2 KB\n\
\twidgets\n\t\tbutton.rs\tRust source, 9 KB\n\t\tlist.rs\tRust source, 14 KB\n\
Cargo.toml\tProject manifest, 1 KB\nREADME.md\tMarkdown document, 4 KB";

/// The Column Browser page.
#[derive(Debug)]
pub struct ColumnBrowserPage;

impl Page for ColumnBrowserPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Column Browser"`.
    fn name(&self) -> &'static str {
        "Column Browser"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.column_browser"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.column_browser"]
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
        "Columns of lists: selecting an item in one column fills the next."
    }

    /// Builds the page: the two browsers and a line reporting the path.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(480, 356));

        label(
            ui,
            root,
            10,
            10,
            421,
            "Folders: the columns scroll sideways",
        );
        label(ui, root, 10, 170, 421, "With a preview pane");

        let folders = ColumnBrowser::new(VecTree::outline(FOLDERS))
            .at(10, 34)
            .size(421, 124);

        ui.widgets().add_child(root, Box::new(folders));

        let files = ColumnBrowser::new(VecTree::outline(FILES))
            .preview(|source, item| format!("{}\n\n{}", source.text(item, 0), source.text(item, 1)))
            .at(10, 194)
            .size(421, 124);

        ui.widgets().add_child(root, Box::new(files));

        let mut status = Text::new("Nothing selected yet.").at(10, 330).size(460, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the path selected or opened on the status line.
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
        let (verb, id) = if let Some(selected) = custom.payload::<PathSelected>() {
            ("Selected", selected.id)
        } else if let Some(activated) = custom.payload::<PathActivated>() {
            ("Opened", activated.id)
        } else {
            return;
        };
        let Some(browser) = ui.get::<ColumnBrowser>(id) else {
            return;
        };
        let path = browser.selected_texts().join(" / ");
        let message = if path.is_empty() {
            "Nothing selected.".to_string()
        } else {
            format!("{verb}: {path}")
        };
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
