// Date Picker Page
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

//! The Date picker page: the roadmap mockup's field, one with limits that writes the day first,
//! an empty one, and a line that reports what they do.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::locale::DateOrder;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::date_picker::{DateChanged, DatePicker};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("date_picker.rs")));

/// The Date picker page.
#[derive(Debug)]
pub struct DatePickerPage;

impl Page for DatePickerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Date Picker"`.
    fn name(&self) -> &'static str {
        "Date Picker"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.date_picker"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.date_picker"]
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
        "A date field with a drop-down month calendar."
    }

    /// Builds the page: the mockup's picker, one with limits, an empty one, and a status line.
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
            "Type a date, press Up or Down, or open the calendar with the button.",
        );

        // As in the mockup: today is the 25th and the 24th is chosen.
        label(ui, root, 20, 50, 40, "Due:");
        let due = DatePicker::new()
            .format(DateOrder::MonthDayYear, '/')
            .today(november(25))
            .value(november(24))
            .at(60, 46);

        label(ui, root, 290, 50, 240, "Day first, 5th to 20th only:");
        let limited = DatePicker::new()
            .format(DateOrder::DayMonthYear, '.')
            .today(november(25))
            .min(november(5))
            .max(november(20))
            .value(november(12))
            .at(290, 72);

        label(ui, root, 20, 300, 240, "Empty, written as the locale does:");
        let empty = DatePicker::new().at(20, 322);

        for picker in [due, limited, empty] {
            ui.widgets().add_child(root, Box::new(picker));
        }

        let mut status = Text::new("Nothing changed yet.").at(10, 466).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the date just typed or chosen.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(&DateChanged { id, date }) = event.payload::<DateChanged>() else {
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
            status.set_text(format!("Date set to {date}"));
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
