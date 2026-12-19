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

//! The Combo Box page: a combo box of fonts, one with a long list, and a disabled one.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::combo_box::ComboBox;

/// Combo Box: a text field with a drop-down list of suggestions.
pub struct ComboBoxPage;

impl Page for ComboBoxPage {
    fn name(&self) -> &'static str {
        "Combo Box"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Type any text, or pick a suggestion from the list; typing narrows the list."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 240));

        label(ui, root, 10, 10, 480, "Type to filter, or press the arrow");
        label(ui, root, 20, 40, 50, "Font:");
        ui.widgets().add_child(
            root,
            Box::new(
                ComboBox::new(["Courier", "Courier New", "Geneva", "Helvetica", "Times"])
                    .with_text("Helvetica")
                    .at(70, 36)
                    .size(176, 26),
            ),
        );

        label(ui, root, 10, 80, 480, "A long list scrolls");
        label(ui, root, 20, 110, 50, "Size:");
        ui.widgets().add_child(
            root,
            Box::new(
                ComboBox::new((6..=72).map(|points| points.to_string()))
                    .with_text("12")
                    .max_visible_rows(5)
                    .at(70, 106)
                    .size(90, 26),
            ),
        );

        label(ui, root, 10, 150, 480, "Disabled");

        let mut disabled = ComboBox::new(["Automatic", "Manual"])
            .with_text("Automatic")
            .at(70, 176)
            .size(176, 26);

        disabled.set_enabled(false);
        ui.widgets().add_child(root, Box::new(disabled));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("combo_box.rs")
    }
}
