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

//! The Text Area page: an editable notes area with a selection across the words of a fictional
//! letter, and a read-only log of ten thousand lines written with `append`, to try scrolling
//! through a long text.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::text_area::{TextArea, TextPosition};

/// How many entries the log holds.
const LOG_ENTRIES: usize = 10_000;

/// Text Area: multi-line notes and a read-only log.
pub struct TextAreaPage;

impl Page for TextAreaPage {
    fn name(&self) -> &'static str {
        "Text Area"
    }

    fn group(&self) -> Group {
        Group::Forms
    }

    fn description(&self) -> &'static str {
        "Multi-line text: notes to edit, and a read-only log written with append."
    }

    fn browser_note(&self) -> Option<&'static str> {
        Some(crate::web::CLIPBOARD)
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 330));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Notes: type, select across lines, copy, paste, undo",
        );

        let mut notes = TextArea::new()
            .at(10, 36)
            .size(360, 110)
            .placeholder("Notes")
            .with_text("Dear Customer,\nThanks for the quick update\non the release.");

        // "quick update", as in the design mockup.
        notes.select(TextPosition::new(1, 15), TextPosition::new(1, 27));
        ui.widgets().add_child(root, Box::new(notes));

        label(
            ui,
            root,
            10,
            166,
            480,
            "Read-only log of 10,000 lines, written with append",
        );

        let mut log = TextArea::new().at(10, 192).size(360, 110).read_only(true);

        for entry in 1..=LOG_ENTRIES {
            let line = format!(
                "08:{:02}:{:02} Job {entry} finished",
                entry / 60 % 60,
                entry % 60
            );

            log.append(&if entry == 1 {
                line
            } else {
                format!("\n{line}")
            });
        }

        ui.widgets().add_child(root, Box::new(log));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("text_area.rs")
    }
}
