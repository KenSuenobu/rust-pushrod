// Tree View Page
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

//! The Tree view page: the roadmap mockup's folders, whose items can be dragged; files with
//! columns; a tree that is computed as it is opened; and a line that reports what happened.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::paint::TextJustify;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::tree_view::{
    ItemActivated, ItemCollapsed, ItemExpanded, ItemMoved, TreeSource, TreeView, VecTree,
};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::list_view::SelectionMode;
use pushrod_widgets::table_view::TableColumn;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("tree_view.rs")));

/// The folders and files of the roadmap's mockup.
const FOLDERS: &str = "Documents\n\tLetters\n\t\tinvitation.txt\n\tReports\n\t\tq3.txt\n\t\tq4.txt\nPictures\n\tharbor.png";

/// Files with their sizes in KB and their kinds.
const FILES: &str = "notes-app\n\tsrc\n\t\tmain.rs\t4\tRust\n\t\twindow.rs\t18\tRust\n\tCargo.toml\t1\tTOML\n\tREADME.md\t3\tMarkdown\nsample-game\n\tassets\n\t\ttitle.png\t212\tImage\n\tlevels.txt\t27\tText";

/// The numbers up to 999,999,999: each holds the ten that start with it.  None are stored.
#[derive(Debug)]
pub struct Numbers;

impl TreeSource for Numbers {
    /// Returns the ten numbers that start with another one.
    ///
    /// # Arguments
    ///
    /// * `parent` - The number, or `None` for 1 to 9.
    ///
    /// # Returns
    ///
    /// The numbers, in order.
    fn children(&self, parent: Option<u64>) -> Vec<u64> {
        match parent {
            Some(number) => (number * 10..number * 10 + 10).collect(),
            None => (1..10).collect(),
        }
    }

    /// Returns whether a number holds others.
    ///
    /// # Arguments
    ///
    /// * `item` - The number.
    ///
    /// # Returns
    ///
    /// `true` for a number of fewer than nine digits.
    fn has_children(&self, item: u64) -> bool {
        item < 100_000_000
    }

    /// Returns a number as text.
    ///
    /// # Arguments
    ///
    /// * `item` - The number.
    /// * `_column` - Not used: the tree has no columns.
    ///
    /// # Returns
    ///
    /// The digits.
    fn text(&self, item: u64, _column: usize) -> String {
        item.to_string()
    }
}

/// The Tree view page.
#[derive(Debug)]
pub struct TreeViewPage;

impl Page for TreeViewPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Tree View"`.
    fn name(&self) -> &'static str {
        "Tree View"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.tree_view"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.tree_view"]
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
        "Items inside items: file trees, outlines, and settings categories."
    }

    /// Builds the page: folders whose items can be dragged, files with columns, numbers that are
    /// computed as they are opened, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 380));

        label(ui, root, 10, 10, 190, "Drag an item to move it:");
        let folders = TreeView::new(VecTree::outline(FOLDERS))
            .draggable(true)
            .size(196, 162)
            .at(10, 34);

        label(
            ui,
            root,
            226,
            10,
            320,
            "Columns; Shift and Ctrl select more:",
        );
        let mut files = TreeView::new(VecTree::outline(FILES))
            .selection_mode(SelectionMode::Multiple)
            .column(TableColumn::new("Name", 170))
            .column(TableColumn::new("KB", 60).align(TextJustify::Right))
            .column(TableColumn::new("Kind", 88))
            .size(320, 286)
            .at(226, 34);

        files.expand_all();

        label(ui, root, 10, 210, 190, "Numbers, made as opened:");
        let numbers = TreeView::new(Numbers).size(196, 86).at(10, 234);

        for tree in [folders, files, numbers] {
            ui.widgets().add_child(root, Box::new(tree));
        }

        let mut status = Text::new("Nothing opened yet.").at(10, 350).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the item that was just expanded, collapsed, activated, or moved.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (id, item, what) = if let Some(e) = event.payload::<ItemExpanded>() {
            (e.id, e.item, "Expanded")
        } else if let Some(e) = event.payload::<ItemCollapsed>() {
            (e.id, e.item, "Collapsed")
        } else if let Some(e) = event.payload::<ItemActivated>() {
            (e.id, e.item, "Activated")
        } else if let Some(e) = event.payload::<ItemMoved>() {
            (e.id, e.item, "Moved")
        } else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let name = ui
            .get::<TreeView>(id)
            .map(|tree| match tree.source::<VecTree>() {
                Some(source) => source.text(item, 0),
                None => item.to_string(),
            })
            .unwrap_or_default();

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("{what}: {name}"));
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
