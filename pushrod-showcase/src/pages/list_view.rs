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

//! The List View page: single and multiple selection, an empty list, and a long list that scrolls.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::{ListView, SelectionMode, VecModel};

/// Fictional names for the short lists.
const FRUIT: [&str; 5] = ["Apple", "Banana", "Cherry", "Date", "Elderberry"];

/// List View: rows of text, selected by click or keyboard, with the events in the log below.
pub struct ListViewPage;

impl Page for ListViewPage {
    fn name(&self) -> &'static str {
        "List View"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.list_view"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A scrolling list of rows: single and multiple selection, an empty list, the keyboard."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 300));

        label(ui, root, 10, 10, 150, "Single");
        label(ui, root, 170, 10, 150, "Multiple (Ctrl-click)");
        label(ui, root, 340, 10, 150, "Empty (placeholder)");

        let mut single = ListView::new(VecModel::new(FRUIT))
            .at(10, 34)
            .size(150, 110);

        single.select(1);
        ui.widgets().add_child(root, Box::new(single));

        let mut multiple = ListView::new(VecModel::new(FRUIT))
            .at(170, 34)
            .size(150, 110)
            .selection_mode(SelectionMode::Multiple);

        multiple.select_range(0..2);
        ui.widgets().add_child(root, Box::new(multiple));
        ui.widgets().add_child(
            root,
            Box::new(
                ListView::new(VecModel::new(Vec::<String>::new()))
                    .at(340, 34)
                    .size(150, 110)
                    .placeholder("No files yet"),
            ),
        );

        label(
            ui,
            root,
            10,
            154,
            480,
            "A long list: scroll with the wheel, the bar, or the keys",
        );

        let long: Vec<String> = (1..=60).map(|n| format!("Item {n:02}")).collect();

        ui.widgets().add_child(
            root,
            Box::new(
                ListView::new(VecModel::new(long))
                    .at(10, 178)
                    .size(150, 110),
            ),
        );
        label(ui, root, 170, 180, 330, "Click a list, then press:");
        label(ui, root, 170, 202, 330, "Up / Down: move the selection");
        label(
            ui,
            root,
            170,
            224,
            330,
            "Home / End, Page Up / Page Down: jump",
        );
        label(
            ui,
            root,
            170,
            246,
            330,
            "Type a letter: jump to a matching row",
        );
        label(ui, root, 170, 268, 330, "Return or double-click: Activated");

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("list_view.rs")
    }
}
