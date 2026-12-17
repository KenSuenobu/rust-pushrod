// Drag Value Page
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
//! The Drag Value page: the roadmap mockup's number boxes, an X and a Y position, and an
//! opacity and an angle with a suffix, and a line reporting the last change.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::color::Color;
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::drag_value::DragValue;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("drag_value.rs")));

/// The Drag Value page.
#[derive(Debug)]
pub struct DragValuePage;

impl Page for DragValuePage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Drag Value"`.
    fn name(&self) -> &'static str {
        "Drag Value"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.drag_value"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.drag_value"]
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
        "A number you drag sideways to change, and click to type."
    }

    /// Builds the page: an X and a Y box, an opacity box (0 to 100, suffix " %"), an angle box
    /// (0 to 360, suffix "°", one decimal), and a line reporting the last change.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(460, 220));

        label(
            ui,
            root,
            10,
            10,
            440,
            "Drag a number sideways (Shift: fine, Ctrl: coarse), or click it to type.",
        );

        let boxes = [
            DragValue::new(120.0).prefix("X").at(10, 44),
            DragValue::new(48.0).prefix("Y").at(110, 44),
            DragValue::new(50.0)
                .range(0.0, 100.0)
                .prefix("Opacity")
                .suffix(" %")
                .size(116, 24)
                .at(10, 90),
            DragValue::new(90.0)
                .range(0.0, 360.0)
                .speed(0.5)
                .decimals(1)
                .prefix("Angle")
                .suffix("\u{b0}")
                .size(116, 24)
                .at(136, 90),
        ];

        for drag_value in boxes {
            ui.widgets().add_child(root, Box::new(drag_value));
        }

        label(
            ui,
            root,
            10,
            128,
            440,
            "Return or a click types; Return commits, Escape cancels. Try 12*4+2.",
        );

        let mut status = Text::new("No change yet.").at(10, 190).size(440, 18);

        status.set_font_color(Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports each change on the status line, as an application would follow it.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (Event::ValueChanged { id } | Event::EditingFinished { id }) = *event else {
            return;
        };
        let Some(changed) = ui.get::<DragValue>(id) else {
            return;
        };
        let message = format!(
            "{} {}",
            if matches!(event, Event::ValueChanged { .. }) {
                "Changed to"
            } else {
                "Finished at"
            },
            changed.text()
        );

        // The status line is the page's last text.
        let status = ui
            .widgets()
            .children_of(root)
            .to_vec()
            .into_iter()
            .rev()
            .find(|&child| ui.get::<Text>(child).is_some());

        if let Some(status) = status.and_then(|child| ui.get_mut::<Text>(child)) {
            status.set_text(message);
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
