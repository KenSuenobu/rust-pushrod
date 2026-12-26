// Rating Page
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

//! The Rating page: the roadmap mockup's three of five stars, half steps, a read-only average,
//! ten stars, a disabled rating, and a line that reports what the user sets.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::rating::Rating;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("rating.rs")));

/// The Rating page.
#[derive(Debug)]
pub struct RatingPage;

impl Page for RatingPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Rating"`.
    fn name(&self) -> &'static str {
        "Rating"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.rating"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.rating"]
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
        "Flat stars for entering or showing a rating."
    }

    /// Builds the page: a labelled rating of each kind, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 280));
        let mut disabled = Rating::new(5).value(2.0);

        disabled.set_enabled(false);

        // Point at a star to preview it; click it, or Tab to the stars and use the arrow keys.
        for (row, (name, rating)) in [
            ("Three of five", Rating::new(5).value(3.0)),
            ("Half steps", Rating::new(5).half_steps(true).value(2.5)),
            (
                "Average, read only",
                Rating::new(5).value(3.5).read_only(true),
            ),
            ("Ten stars", Rating::new(10).value(7.0)),
            ("Disabled", disabled),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 10 + 46 * row as i32;

            label(ui, root, 10, y + 9, 150, name);
            ui.widgets().add_child(root, Box::new(rating.at(170, y)));
        }

        let mut status = Text::new("Nothing set yet.").at(10, 250).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the value of the rating just set.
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

        let Some(message) = ui
            .get::<Rating>(*id)
            .map(|rating| format!("Set to {} of {}", rating.get_value(), rating.get_max()))
        else {
            return;
        };
        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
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
