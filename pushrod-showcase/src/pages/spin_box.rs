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

//! The Spin Box page: whole numbers, decimals, and a disabled spin box.

use super::{label, page_root};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::spin_box::SpinBox;
use pushrod_widgets::text_field::IntegerField;

/// Spin Box: arrows, keys, the wheel, and typed values that clamp.
pub struct SpinBoxPage;

impl Page for SpinBoxPage {
    fn name(&self) -> &'static str {
        "Spin Box"
    }

    fn widget_types(&self) -> &'static [&'static str] {
        &["pushrod.spin_box"]
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "Adjust a number with arrows, keys, or the wheel; typed values clamp to the range, and expression fields work out a typed calculation."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 240));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Copies (1 to 50), Price (0.00 to 9.99), and disabled",
        );
        ui.widgets().add_child(
            root,
            Box::new(SpinBox::new(1.0, 50.0).value(3.0).at(10, 40).size(80, 24)),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                SpinBox::new(0.0, 9.99)
                    .step(0.25)
                    .decimals(2)
                    .value(1.5)
                    .at(110, 40)
                    .size(90, 24),
            ),
        );

        let mut disabled = SpinBox::new(1.0, 50.0).value(3.0).at(220, 40).size(80, 24);

        disabled.set_enabled(false);
        ui.widgets().add_child(root, Box::new(disabled));

        label(
            ui,
            root,
            10,
            80,
            480,
            "Type 99 and press Return: it clamps to 50",
        );
        label(
            ui,
            root,
            10,
            120,
            480,
            "Expression fields: type 730/2 or (16+4)*3 and press Return",
        );
        ui.widgets().add_child(
            root,
            Box::new(
                SpinBox::new(0.0, 1000.0)
                    .accepts_expressions(true)
                    .value(48.0)
                    .at(10, 150)
                    .size(90, 24),
            ),
        );
        ui.widgets().add_child(
            root,
            Box::new(
                IntegerField::range(0, 1000)
                    .accepts_expressions(true)
                    .at(120, 150)
                    .size(90, 26),
            ),
        );

        root
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("spin_box.rs")
    }
}
