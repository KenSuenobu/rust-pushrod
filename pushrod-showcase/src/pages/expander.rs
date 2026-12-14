// Pushrod Showcase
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

//! The Expander page: a collapsible section above a button that follows it, and a "Reduce
//! motion" check box that makes it open and close at once instead of sliding.

use super::{label, page_root, remember};
use crate::page::{Group, Page};
use crate::shell::ShowcaseUi;
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::layout::{Column, Margin};
use pushrod::widget::{Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::check_box::CheckBox;
use pushrod_widgets::expander::{BACKGROUND, Expander};
use pushrod_widgets::panel::Panel;

/// Expander: advanced options behind a disclosure triangle.
pub struct ExpanderPage;

impl Page for ExpanderPage {
    fn name(&self) -> &'static str {
        "Expander"
    }

    fn group(&self) -> Group {
        Group::Standard
    }

    fn description(&self) -> &'static str {
        "A titled section that shows or hides its contents; click the header, press Space, or use Alt+A."
    }

    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(520, 230));

        label(
            ui,
            root,
            10,
            10,
            480,
            "Click the header or press Space; it slides and the Save button follows",
        );

        // Reduced motion makes every animation finish at once.
        let reduce = CheckBox::new("Reduce motion")
            .at(310, 36)
            .size(180, 20)
            .checked(ui.reduced_motion());

        ui.widgets().add_child(root, Box::new(reduce));

        let mut form = Panel::new().at(10, 36).size(280, 180);

        form.set_color(Color::WHITE);
        form.set_layout(Box::new(Column::new().spacing(8).margins(Margin::all(8))));

        let form = ui.widgets().add_child(root, Box::new(form));
        let advanced = ui.widgets().add_child(
            form,
            Box::new(
                Expander::new("_Advanced options")
                    .size(260, 90)
                    .expanded(true),
            ),
        );

        remember(ui, advanced, "expander.advanced");

        ui.widgets()
            .add_child(form, Box::new(Button::new("Save").size(80, 24)));

        // The content panel exists once the expander is in the window.
        let content = ui
            .widgets()
            .get_as::<Expander>(advanced)
            .and_then(Expander::content);

        if let Some(content) = content {
            // A check box is white until given the color it sits on.
            for (text, y) in [("Verbose log", 8), ("Keep backups", 36)] {
                let mut check = CheckBox::new(text).at(8, y).size(200, 20);

                check.set_color(BACKGROUND);
                ui.widgets().add_child(content, Box::new(check));
            }
        }

        root
    }

    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::Toggled { id, checked } = *event else {
            return;
        };

        // The "Reduce motion" check box is the page's only direct check box.
        if ui.widgets().children_of(root).contains(&id) && ui.get::<CheckBox>(id).is_some() {
            ui.set_reduced_motion(checked);
        }
    }

    fn source(&self) -> &'static str {
        crate::source_view::build_source("expander.rs")
    }
}
