// Dial Page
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

//! The Dial page: the roadmap mockup's volume dial and its disabled twin, a wrapping dial for
//! an angle, and a line that reports what the dials do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dial::Dial;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("dial.rs")));

/// The Dial page.
#[derive(Debug)]
pub struct DialPage;

impl Page for DialPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Dial"`.
    fn name(&self) -> &'static str {
        "Dial"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.dial"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.dial"]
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
        "A rotary knob for values like volume, pan, or angle."
    }

    /// Builds the page: a volume dial, a wrapping angle dial, a disabled one, and a status line.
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
            "Drag up or down, drag around the rim, turn the wheel, or use the arrow keys.",
        );

        let volume = Dial::new(0.0, 100.0)
            .value(30.0)
            .show_value(true)
            .prefix("Volume")
            .at(20, 44);
        // Wraps from 345 degrees to 0, with a notch every 45.
        let angle = Dial::new(0.0, 360.0)
            .wrapping(true)
            .step(15.0)
            .notches(8)
            .show_value(true)
            .prefix("Angle")
            .at(150, 44);
        let mut disabled = Dial::new(0.0, 100.0)
            .value(30.0)
            .show_value(true)
            .prefix("Volume")
            .at(280, 44);

        disabled.set_enabled(false);

        for dial in [volume, angle, disabled] {
            ui.widgets().add_child(root, Box::new(dial));
        }

        let mut status = Text::new("Nothing turned yet.").at(10, 200).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the value of the dial just turned or released.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (id, verb) = match event {
            Event::ValueChanged { id } => (*id, "Turned to"),
            Event::EditingFinished { id } => (*id, "Released at"),
            _ => return,
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let Some(value) = ui.get::<Dial>(id).map(Dial::get_value) else {
            return;
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("{verb} {value}"));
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
