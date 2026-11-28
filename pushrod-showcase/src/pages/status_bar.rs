// Status Bar showcase page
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

//! The Status Bar page: a message with a permanent field, several fields, and an empty bar.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::status_bar::StatusBar;

/// Status Bar: a strip for a message and permanent fields.
pub struct StatusBarPage;

impl Page for StatusBarPage {
    fn name(&self) -> &'static str {
        "Status Bar"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A strip at the bottom of a window: a message area that can clear itself after a timeout, and permanent fields such as the cursor position."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(ui, root, 10, 10, 500, "A message and a permanent field");

        let saved = StatusBar::new()
            .at(10, 34)
            .size(460, 24)
            .message("Saved report.txt")
            .field("Ln 12, Col 4", 110);

        ui.widgets().add_child(root, Box::new(saved));

        label(ui, root, 10, 80, 500, "Three fields");

        let editor = StatusBar::new()
            .at(10, 104)
            .size(460, 24)
            .message("Ready")
            .field("UTF-8", 70)
            .field("LF", 50)
            .field("Ln 12, Col 4", 110);

        ui.widgets().add_child(root, Box::new(editor));

        label(ui, root, 10, 150, 500, "No message yet");

        let empty = StatusBar::new().at(10, 174).size(460, 24);

        ui.widgets().add_child(root, Box::new(empty));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("status_bar.rs")
    }
}
