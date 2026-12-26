// Level Indicator Page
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

//! The Level Indicator page: the roadmap mockup's disk levels, segments, and editable rating,
//! text inside and beside the bar, and a line that reports what the user sets.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::level_indicator::{LevelIndicator, LevelStyle, TextPlacement};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("level_indicator.rs")));

/// The Level Indicator page.
#[derive(Debug)]
pub struct LevelIndicatorPage;

impl Page for LevelIndicatorPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Level Indicator"`.
    fn name(&self) -> &'static str {
        "Level Indicator"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.level_indicator"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.level_indicator"]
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
        "A level against warning and critical marks, as a bar or segments."
    }

    /// Builds the page: three disk levels, segments, an editable indicator, text inside and
    /// beside a bar, a disabled one, and a status line.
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
            "Solid, then hatched past the warning, then dithered past critical.",
        );

        // A disk of 100 GB that warns at 70 and is critical at 90.
        let disk = |used: f64| {
            LevelIndicator::new(0.0, 100.0)
                .value(used)
                .warning(70.0)
                .critical(90.0)
                .text(&format!("{used} GB of 100 GB"))
        };
        let segments = |value: f64| {
            LevelIndicator::new(0.0, 5.0)
                .level_style(LevelStyle::Discrete(5))
                .warning(3.5)
                .critical(4.5)
                .value(value)
        };
        let mut disabled = disk(45.0).at(280, 140);

        disabled.set_enabled(false);

        for indicator in [
            disk(45.0).at(10, 40),
            disk(80.0).at(10, 90),
            disk(96.0).at(10, 140),
            segments(4.0).at(280, 40),
            // Click it, or Tab to it and use the arrow keys.
            segments(3.0).editable(true).at(280, 90),
            disabled,
            disk(62.0).text_placement(TextPlacement::Inside).at(10, 190),
            disk(62.0)
                .text_placement(TextPlacement::Beside)
                .size(270, 44)
                .at(280, 190),
        ] {
            ui.widgets().add_child(root, Box::new(indicator));
        }

        let mut status = Text::new("Nothing set yet.").at(10, 236).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the value of the indicator just set.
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

        let Some(value) = ui.get::<LevelIndicator>(*id).map(LevelIndicator::get_value) else {
            return;
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Set to {value}"));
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
