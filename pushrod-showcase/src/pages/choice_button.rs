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

//! The Choice Button page: a pop-up list, a click-to-cycle button, and a disabled one.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::choice_button::{ChoiceButton, ChoiceMode};

/// Choice Button: pick one of several options compactly.
pub struct ChoiceButtonPage;

impl Page for ChoiceButtonPage {
    fn name(&self) -> &'static str {
        "Choice Button"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Pick one option from a pop-up list, or cycle through them with each click."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 220));

        label(ui, root, 10, 10, 480, "Pop-up list: press, then choose");
        label(ui, root, 20, 40, 50, "Size:");
        ui.widgets().add_child(
            root,
            Box::new(
                ChoiceButton::new(["Small", "Medium", "Large"])
                    .select(1)
                    .at(70, 36)
                    .size(140, 24),
            ),
        );

        label(
            ui,
            root,
            10,
            80,
            480,
            "Click to cycle; Shift-click goes back",
        );
        label(ui, root, 20, 110, 50, "Align:");
        ui.widgets().add_child(
            root,
            Box::new(
                ChoiceButton::new(["Left", "Center", "Right"])
                    .mode(ChoiceMode::Cycle)
                    .at(70, 106)
                    .size(110, 24),
            ),
        );

        label(ui, root, 10, 150, 480, "Disabled");

        let mut disabled = ChoiceButton::new(["Automatic", "Manual"])
            .at(70, 176)
            .size(140, 24);

        disabled.set_enabled(false);
        ui.widgets().add_child(root, Box::new(disabled));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("choice_button.rs")
    }
}
