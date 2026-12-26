// Time Field Page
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

//! The Time Field page: the roadmap mockup's time field and date-time field, a 24-hour field
//! with seconds, a disabled one, and a line that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::locale::DateOrder;
use pushrod::widget::{Widget, WidgetId};
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::time_field::{DateTimeField, Time, TimeField, TimeFormat};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("time_field.rs")));

/// The Time Field page.
#[derive(Debug)]
pub struct TimeFieldPage;

impl Page for TimeFieldPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Time Field"`.
    fn name(&self) -> &'static str {
        "Time Field"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.time_field", "extra.date_time_field"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.time_field", "extra.date_time_field"]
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
        "A time entered part by part, and a date and a time in one row."
    }

    /// Builds the page: the mockup's time field and date-time field, a 24-hour field with
    /// seconds, a disabled one, and a status line.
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
        let day = Date::new(2026, 11, 24).unwrap_or_else(Date::today);
        let time = |hour, minute| Time::new(hour, minute, 0).unwrap_or_default();

        label(
            ui,
            root,
            10,
            10,
            540,
            "Click a part, then press Up or Down, use the arrows, or type digits.",
        );

        label(ui, root, 20, 50, 50, "Start:");
        let start = TimeField::new().value(time(9, 30)).step(15).at(72, 46);

        label(ui, root, 290, 50, 240, "24-hour clock with seconds:");
        let exact = TimeField::new()
            .format(TimeFormat::Hour24)
            .seconds(true)
            .value(time(18, 45))
            .at(290, 72);

        label(ui, root, 20, 110, 50, "Off:");
        let mut off = TimeField::new().value(time(12, 0)).at(72, 106);

        off.set_enabled(false);

        for field in [start, exact, off] {
            ui.widgets().add_child(root, Box::new(field));
        }

        label(ui, root, 20, 170, 50, "When:");
        let when = DateTimeField::new()
            .date_format(DateOrder::MonthDayYear, '/')
            .value(day, time(9, 45))
            .at(72, 166);

        ui.widgets().add_child(root, Box::new(when));

        let mut status = Text::new("Nothing changed yet.").at(10, 466).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the value just changed.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let &Event::ValueChanged { id } = event else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&id) {
            return;
        }

        let value = if let Some(field) = ui.get::<TimeField>(id) {
            field.get_value().to_string()
        } else if let Some(field) = ui.get::<DateTimeField>(id) {
            let (date, time) = field.get_value();

            format!("{date} {time}")
        } else {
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
