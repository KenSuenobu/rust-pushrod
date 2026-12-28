// Gauge Page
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

//! The Gauge page: the roadmap mockup's speed gauge with a smoothed needle, a pressure gauge
//! without ranges, a disabled one, and a dial that feeds the speed.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::dial::{Dial, Gauge};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("gauge.rs")));

/// The Gauge page.
#[derive(Debug)]
pub struct GaugePage;

impl Page for GaugePage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Gauge"`.
    fn name(&self) -> &'static str {
        "Gauge"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.gauge"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.gauge"]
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
        "A read-only analog dial with a scale, colored ranges, and a needle."
    }

    /// Builds the page: a speed gauge with ranges, a pressure gauge without, a disabled one, a
    /// dial that sets the speed, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 340));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Turn the dial to change the speed; the needle glides after it.",
        );

        let speed = || {
            Gauge::new(0.0, 100.0)
                .value(45.0)
                .warning(70.0)
                .danger(90.0)
                .label("Speed")
                .unit("km/h")
        };
        let pressure = Gauge::new(0.0, 10.0)
            .value(3.5)
            .label("Pressure")
            .unit("bar")
            .at(194, 36);
        let mut disabled = speed().at(378, 36);

        disabled.set_enabled(false);

        for gauge in [speed().smoothing(true).at(10, 36), pressure, disabled] {
            ui.widgets().add_child(root, Box::new(gauge));
        }

        let throttle = Dial::new(0.0, 100.0)
            .value(45.0)
            .show_value(true)
            .prefix("Speed")
            .at(51, 214);

        ui.widgets().add_child(root, Box::new(throttle));

        let mut status = Text::new("Speed: 45 km/h.").at(10, 326).size(540, 14);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Shows the dial's value on the speed gauge.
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

        let Some(value) = ui.get::<Dial>(*id).map(Dial::get_value) else {
            return;
        };
        // The smoothed gauge is the first one; the status line is the page's last text.
        let gauge = children
            .iter()
            .copied()
            .find(|&id| ui.get::<Gauge>(id).is_some());
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(gauge) = gauge {
            if let Some(speed) = ui.get_mut::<Gauge>(gauge) {
                speed.set_value(value);
            }

            // The needle glides on animation ticks.
            ui.widgets().request_animation(gauge);
        }

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(format!("Speed: {value} km/h."));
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
