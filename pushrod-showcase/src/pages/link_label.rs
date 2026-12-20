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

//! The Link Label page: a link with a target, one without, and one that is already visited.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::link_label::LinkLabel;

/// Link Label: underlined text that activates on a click, Return, or Space.
pub struct LinkLabelPage;

impl Page for LinkLabelPage {
    fn name(&self) -> &'static str {
        "Link Label"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.link_label"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Underlined text in the link color: click, Return, or Space activates it, and a URL target opens the browser."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 190));

        label(
            ui,
            root,
            10,
            10,
            480,
            "A link with a URL target (opens the browser)",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                LinkLabel::with_target("Learn more about Pushrod", "https://example.com/docs")
                    .at(10, 34)
                    .size(220, 20),
            ),
        );

        label(
            ui,
            root,
            10,
            70,
            480,
            "A link without a target (only emits Activated)",
        );
        ui.widgets().add_child(
            root,
            Box::new(LinkLabel::new("Forgot password?").at(10, 94).size(220, 20)),
        );

        label(
            ui,
            root,
            10,
            130,
            480,
            "A visited link, and one that never turns visited",
        );

        let mut visited = LinkLabel::new("Visited link").at(10, 154).size(120, 20);

        visited.set_visited(true);
        ui.widgets().add_child(root, Box::new(visited));
        ui.widgets().add_child(
            root,
            Box::new(
                LinkLabel::new("Not tracked")
                    .track_visited(false)
                    .at(150, 154)
                    .size(120, 20),
            ),
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("link_label.rs")
    }
}
