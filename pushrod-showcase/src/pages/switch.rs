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

//! The Check Box page: unchecked, checked, indeterminate, disabled, and a label too long to fit.

//! The Switch page: off, on, disabled, and a label too long to fit.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::switch::Switch;

/// Switch: every state.
pub struct SwitchPage;

impl Page for SwitchPage {
    fn name(&self) -> &'static str {
        "Switch"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.switch"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A sliding on/off toggle for settings that apply at once."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 160));

        label(
            ui,
            root,
            10,
            10,
            400,
            "Off, on, disabled: click, drag, or press Space",
        );

        let cache = ui.widgets();

        cache.add_child(
            root,
            Box::new(Switch::new("Wi-Fi").at(10, 40).size(200, 24)),
        );
        cache.add_child(
            root,
            Box::new(
                Switch::new("Bluetooth")
                    .at(240, 40)
                    .size(200, 24)
                    .checked(true),
            ),
        );

        let mut disabled = Switch::new("Airplane mode")
            .at(10, 80)
            .size(200, 24)
            .checked(true);

        disabled.set_enabled(false);
        cache.add_child(root, Box::new(disabled));

        // Tab to it: the focus outline surrounds the track.
        cache.add_child(
            root,
            Box::new(
                Switch::new("Share my location with every app")
                    .at(10, 120)
                    .size(260, 24),
            ),
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("switch.rs")
    }
}
