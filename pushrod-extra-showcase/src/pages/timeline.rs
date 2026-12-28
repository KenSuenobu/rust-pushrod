// Timeline Page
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

//! The Timeline page: the roadmap mockup's plan of four tasks and two milestones, editable, and
//! a line that reports what dragging did.

use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::time_field::Time;
use pushrod_extra_widgets::timeline::{Timeline, TimelineChanged, TimelineItem, TimelineZoom};
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("timeline.rs")));

/// Returns midnight at the start of a day of 2026.
///
/// # Arguments
///
/// * `month` - The month, from 1.
/// * `day` - The day of the month.
///
/// # Returns
///
/// The day and the time of day.
fn midnight(month: u8, day: u8) -> (Date, Time) {
    (
        Date::new(2026, month, day).unwrap_or_else(Date::today),
        Time::default(),
    )
}

/// Writes when an item is.
///
/// # Arguments
///
/// * `item` - The item.
///
/// # Returns
///
/// Such as `2026-11-04 00:00 to 2026-11-09 00:00`, or `2026-11-30 00:00` for a milestone.
fn when(item: &TimelineItem) -> String {
    let (start, end) = (item.start(), item.end());

    if item.is_milestone() {
        format!("{} {}", start.0, start.1)
    } else {
        format!("{} {} to {} {}", start.0, start.1, end.0, end.1)
    }
}

/// The Timeline page.
#[derive(Debug)]
pub struct TimelinePage;

impl Page for TimelinePage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Timeline"`.
    fn name(&self) -> &'static str {
        "Timeline"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.timeline"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.timeline"]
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
        "Bars over time with dependencies, milestones and progress, on a zoomable time axis."
    }

    /// Builds the page: the mockup's plan, editable, and a status line.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    ///
    /// # Returns
    ///
    /// The page's root.
    fn build(&self, ui: &mut ShowcaseUi<'_>) -> WidgetId {
        let root = page_root(ui, size(560, 370));

        label(
            ui,
            root,
            10,
            10,
            540,
            "Drag a bar, a milestone, or a bar's edge. Ctrl+wheel, + and - zoom.",
        );

        // Each item waits for the one before it, or two; as in the mockup, it is 10:00 on
        // Friday, November 13.
        let timeline = Timeline::new()
            .items([
                TimelineItem::task(1, "Research", midnight(11, 2), midnight(11, 7)).progress(1.0),
                TimelineItem::task(2, "Design", midnight(11, 9), midnight(11, 18))
                    .progress(0.6)
                    .after(1),
                TimelineItem::task(3, "Build", midnight(11, 16), midnight(11, 28))
                    .progress(0.25)
                    .after(2),
                TimelineItem::task(4, "Docs", midnight(11, 23), midnight(12, 2)).after(2),
                TimelineItem::milestone(5, "Review", midnight(11, 30)).after(3),
                TimelineItem::milestone(6, "Release", midnight(12, 4))
                    .after(4)
                    .after(5),
            ])
            .zoom(TimelineZoom::Weeks)
            .editable(true)
            .now(
                Date::new(2026, 11, 13).unwrap_or_else(Date::today),
                Time::new(10, 0, 0).unwrap_or_default(),
            )
            .size(540, 300)
            .at(10, 36);

        ui.widgets().add_child(root, Box::new(timeline));

        let mut status = Text::new("Nothing changed yet.").at(10, 346).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the item just moved or resized.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let Some(changed) = event.payload::<TimelineChanged>() else {
            return;
        };
        let children = ui.widgets().children_of(root).to_vec();

        if !children.contains(&changed.id) {
            return;
        }

        let text = format!(
            "{:?}: {}, {}",
            changed.change,
            changed.item.name(),
            when(&changed.item)
        );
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
