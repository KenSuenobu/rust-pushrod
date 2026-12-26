// Range Slider Page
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

//! The Range Slider page: a slider from 20 to 70 as in the roadmap mockup, one whose thumbs
//! keep a gap, one with ticks, a disabled one, and a line that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::range_slider::{RangeChanged, RangeSlider};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("range_slider.rs")));

/// The Range Slider page.
#[derive(Debug)]
pub struct RangeSliderPage;

impl Page for RangeSliderPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Range Slider"`.
    fn name(&self) -> &'static str {
        "Range Slider"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.range_slider"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.range_slider"]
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
        "A slider with two thumbs for a lower and an upper value."
    }

    /// Builds the page: a range, one with a gap, one with ticks, a disabled one, and a status
    /// line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 260));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Drag a thumb or the filled span, or Tab to a thumb and use the arrow keys.",
        );

        let price = RangeSlider::new(0.0, 100.0)
            .step(1.0)
            .values(20.0, 70.0)
            .show_value(true)
            .at(20, 44)
            .size(280, 24);
        // The thumbs stay at least 5 apart.
        let trim = RangeSlider::new(0.0, 100.0)
            .step(5.0)
            .min_gap(5.0)
            .values(50.0, 55.0)
            .show_value(true)
            .at(20, 84)
            .size(280, 24);
        let years = RangeSlider::new(1990.0, 2030.0)
            .step(1.0)
            .ticks(5.0)
            .values(2000.0, 2020.0)
            .show_value(true)
            .at(20, 124)
            .size(300, 32);
        let mut disabled = RangeSlider::new(0.0, 100.0)
            .values(20.0, 70.0)
            .show_value(true)
            .at(20, 172)
            .size(280, 24);

        disabled.set_enabled(false);

        for slider in [price, trim, years, disabled] {
            ui.widgets().add_child(root, Box::new(slider));
        }

        let mut status = Text::new("Nothing moved yet.").at(10, 220).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the values of the slider just moved or released.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (id, verb) = match (event.payload::<RangeChanged>(), event) {
            (Some(changed), _) => (changed.id, "Set to"),
            (None, Event::EditingFinished { id }) => (*id, "Released at"),
            _ => return,
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let Some((low, high)) = ui.get::<RangeSlider>(id).map(RangeSlider::get_values) else {
            return;
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("{verb} {low} to {high}"));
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
