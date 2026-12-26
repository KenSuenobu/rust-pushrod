// Calendar Page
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

//! The Calendar page: the roadmap mockup's month and range, a calendar with limits, one that
//! shows the real date with weeks from Monday, and a line that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::locale::Weekday;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::calendar::{Calendar, Date, DateSelected, MonthChanged};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("calendar.rs")));

/// The Calendar page.
#[derive(Debug)]
pub struct CalendarPage;

impl Page for CalendarPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Calendar"`.
    fn name(&self) -> &'static str {
        "Calendar"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.calendar"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.calendar"]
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
        "A month grid for choosing a day or a range of days."
    }

    /// Builds the page: one day, a range, limits, the real date, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 500));
        let november = |day| Date::new(2026, 11, day).unwrap_or_else(Date::today);

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a day, or Tab to a calendar and use the arrow and page keys.",
        );

        // As in the mockup: today is the 25th, the 24th is chosen, and dots mark two days.
        label(ui, root, 20, 40, 240, "One day");
        let single = Calendar::new()
            .today(november(25))
            .date(november(24))
            .marks([november(3), november(18)])
            .at(20, 64);

        // Click a start, then an end, or Shift+click an end.
        label(ui, root, 290, 40, 240, "A range");
        let range = Calendar::new()
            .today(november(25))
            .range(november(9), november(13))
            .at(290, 64);

        label(ui, root, 20, 252, 240, "From the 5th to the 20th only");
        let limited = Calendar::new()
            .today(november(25))
            .min(november(5))
            .max(november(20))
            .date(november(12))
            .at(20, 276);

        label(ui, root, 290, 252, 240, "The real date, weeks from Monday");
        let current = Calendar::new().first_weekday(Weekday::Monday).at(290, 276);

        for calendar in [single, range, limited, current] {
            ui.widgets().add_child(root, Box::new(calendar));
        }

        let mut status = Text::new("Nothing chosen yet.").at(10, 466).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the days or the month just chosen.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (id, text) = if let Some(selected) = event.payload::<DateSelected>() {
            let DateSelected { id, start, end } = *selected;

            if start == end {
                (id, format!("Chose {start}"))
            } else {
                (id, format!("Chose {start} to {end}"))
            }
        } else if let Some(changed) = event.payload::<MonthChanged>() {
            let month = changed.month;

            (
                changed.id,
                format!("Went to month {} of {}", month.month(), month.year()),
            )
        } else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        // The status line is the page's last text.
        let status = children
            .into_iter()
            .rev()
            .find(|&id| ui.get::<Text>(id).is_some());

        if let Some(status) = status.and_then(|id| ui.get_mut::<Text>(id)) {
            status.set_text(text);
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
