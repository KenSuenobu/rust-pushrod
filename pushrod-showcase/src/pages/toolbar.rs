// Toolbar showcase page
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

//! The Toolbar page: tool buttons from actions (one checked, one disabled), icons, and a narrow
//! toolbar whose extra buttons are in its `>>` menu.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::action::Action;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_widgets::toolbar::{ToolButtonStyle, Toolbar};

/// The picture the icon buttons show.
const ICON: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../assets/image-button-icon.png"
);

/// Toolbar: a row of tool buttons made from actions.
pub struct ToolbarPage;

impl Page for ToolbarPage {
    fn name(&self) -> &'static str {
        "Toolbar"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A row of tool buttons made from actions: Bold stays pressed, Paste is disabled, and a narrow toolbar moves what does not fit into a >> menu."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 250));

        label(
            ui,
            root,
            10,
            10,
            500,
            "Bold is toggled on and Paste is disabled",
        );

        let text = Toolbar::new()
            .at(10, 34)
            .size(420, 36)
            .button_style(ToolButtonStyle::TextOnly)
            .action(&Action::new("New"))
            .action(&Action::new("Open"))
            .action(&Action::new("Save"))
            .separator()
            .action(&Action::new("B").checkable(true))
            .action(&Action::new("I").checkable(false))
            .separator()
            .action(&Action::new("Paste").enabled(false));

        ui.widgets().add_child(root, Box::new(text));

        label(ui, root, 10, 90, 500, "Icons, with the text as the tooltip");

        let mut icons = Toolbar::new()
            .at(10, 114)
            .size(420, 36)
            .button_style(ToolButtonStyle::IconOnly);

        for name in ["New", "Open", "Save"] {
            icons = icons.action(&Action::new(name).icon(ICON).tooltip(name));
        }

        ui.widgets().add_child(root, Box::new(icons));

        label(ui, root, 10, 170, 500, "Too narrow: press >> for the rest");

        let mut narrow = Toolbar::new()
            .at(10, 194)
            .size(220, 36)
            .button_style(ToolButtonStyle::TextOnly);

        for name in ["New", "Open", "Save", "Print", "Find"] {
            narrow = narrow.action(&Action::new(name));
        }

        ui.widgets().add_child(root, Box::new(narrow));

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("toolbar.rs")
    }
}
