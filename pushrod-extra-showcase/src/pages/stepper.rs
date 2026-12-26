// Stepper Page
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

//! The Stepper page: the roadmap mockup's level field with its arrows, a stepper at its
//! maximum, a page number as a buddy, and a line that reports the last value stepped to.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::stepper::{Stepper, StepperBuddies};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("stepper.rs")));

/// The Stepper page.
#[derive(Debug)]
pub struct StepperPage;

impl Page for StepperPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Stepper"`.
    fn name(&self) -> &'static str {
        "Stepper"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.stepper"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.stepper"]
    }

    /// Returns the page's group in the list.
    ///
    /// # Returns
    ///
    /// [`Group::Extra`].
    fn group(&self) -> Group {
        Group::Extra
    }

    /// Returns the line shown under the title.
    ///
    /// # Returns
    ///
    /// The description.
    fn description(&self) -> &'static str {
        "Small up and down arrows that step a value, attachable to any field."
    }

    /// Builds the page: a level field with its stepper, one at its maximum, a page number, and
    /// a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 240));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click an arrow, or hold it to repeat.  Type a number to move the arrows with it.",
        );

        // Each row: its label, the value, and the range.
        for (row, (name, value, min, max)) in [
            ("Level:", 4.0, 0.0, 10.0),
            ("At max:", 10.0, 0.0, 10.0),
            ("Page", 3.0, 1.0, 12.0),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 44 + row as i32 * 44;

            label(ui, root, 10, y + 4, 60, name);

            let field = TextField::new().at(74, y).size(40, 26);
            let field = ui.widgets().add_child(root, Box::new(field));
            // The page number's arrows come after "of 12".
            let x = if name == "Page" { 162 } else { 118 };
            let stepper = Stepper::new(min, max).value(value).at(x, y);
            let stepper = ui.widgets().add_child(root, Box::new(stepper));

            ui.buddy(stepper, field);
        }

        label(ui, root, 122, 136, 36, "of 12");

        let mut status = Text::new("Nothing stepped yet.").at(10, 200).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the value of the stepper just used.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Event::ValueChanged { id } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(id) {
            return;
        }

        let Some(value) = ui.get::<Stepper>(*id).map(Stepper::get_value) else {
            return;
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Stepped to {value}"));
        }
    }

    /// Returns the page's `build` function, for the Source view.
    ///
    /// # Returns
    ///
    /// The code.
    fn source(&self) -> &'static str {
        SOURCE.as_deref().unwrap_or("")
    }
}
