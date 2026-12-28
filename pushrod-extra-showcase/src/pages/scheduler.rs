// Scheduler Page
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

//! The Scheduler page: the roadmap mockup's week of events over a small model the page owns,
//! and a line that reports what dragging did and which days are shown.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::LazyLock;

use super::{label, page_root};
use pushrod::event::Event;
use pushrod::geometry::size;
use pushrod::locale::Weekday;
use pushrod::widget::WidgetId;
use pushrod_extra_widgets::calendar::Date;
use pushrod_extra_widgets::scheduler::{
    ScheduleChanged, ScheduleEvent, ScheduleSource, ScheduleViewChanged, Scheduler,
};
use pushrod_extra_widgets::time_field::Time;
use pushrod_showcase::extract;
use pushrod_showcase::page::{Group, Page};
use pushrod_showcase::shell::ShowcaseUi;
use pushrod_widgets::text::Text;

/// The page's `build` function, for the Source view.
static SOURCE: LazyLock<Option<String>> =
    LazyLock::new(|| extract::build_fn(include_str!("scheduler.rs")));

/// The mockup's timed events: the day of November 2026, the hour and minute they start, how
/// many minutes they take, and the title.
const TIMED: [(u8, u8, u8, u32, &str); 9] = [
    (23, 9, 0, 30, "Standup"),
    (23, 10, 0, 90, "Design review"),
    (24, 9, 0, 90, "Budget"),
    (24, 9, 30, 90, "Interviews"),
    (24, 12, 0, 60, "Lunch"),
    (25, 9, 0, 30, "Standup"),
    (25, 14, 0, 60, "Dentist"),
    (26, 13, 0, 120, "Planning"),
    (27, 11, 0, 60, "Demo"),
];

/// The page's model: the events, in a list.  An application's own data takes its place.
#[derive(Debug)]
struct Diary {
    /// The events.
    events: Vec<ScheduleEvent>,
}

impl Diary {
    /// Creates the mockup's events: nine timed ones, numbered from 1, and a conference over
    /// two days.
    ///
    /// # Returns
    ///
    /// The model.
    fn new() -> Self {
        let day = |day| Date::new(2026, 11, day).unwrap_or_else(Date::today);
        let mut events: Vec<ScheduleEvent> = TIMED
            .into_iter()
            .enumerate()
            .map(|(index, (date, hour, minute, minutes, title))| {
                let start = Time::new(hour, minute, 0).unwrap_or_default();

                ScheduleEvent::new(index as u64 + 1, title, day(date), start, minutes)
            })
            .collect();

        events.push(ScheduleEvent::all_day(10, "Conference", day(23), day(24)));

        Self { events }
    }
}

impl ScheduleSource for Diary {
    /// Returns the events with a day among those shown.
    ///
    /// # Arguments
    ///
    /// * `first` - The first day shown.
    /// * `last` - The last day shown.
    ///
    /// # Returns
    ///
    /// The events.
    fn events(&self, first: Date, last: Date) -> Vec<ScheduleEvent> {
        self.events
            .iter()
            .filter(|event| event.last_date() >= first && event.date() <= last)
            .cloned()
            .collect()
    }

    /// Keeps the event the user dragged out, numbered after the others and named `New event`.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    ///
    /// # Returns
    ///
    /// The new event's number.
    fn create(&mut self, event: &ScheduleEvent) -> Option<u64> {
        let id = self.events.iter().map(ScheduleEvent::id).max().unwrap_or(0) + 1;

        self.events
            .push(event.clone().with_id(id).with_title("New event"));
        Some(id)
    }

    /// Replaces the event the user moved or resized.
    ///
    /// # Arguments
    ///
    /// * `event` - The event as it should be now.
    ///
    /// # Returns
    ///
    /// `true` if the model has an event of that number.
    fn update(&mut self, event: &ScheduleEvent) -> bool {
        match self.events.iter_mut().find(|held| held.id() == event.id()) {
            Some(held) => *held = event.clone(),
            None => return false,
        }

        true
    }
}

/// Writes when an event is: its day and time, or its days.
///
/// # Arguments
///
/// * `event` - The event.
///
/// # Returns
///
/// Such as `2026-11-26 09:00 for 90 minutes`, or `2026-11-23 to 2026-11-24`.
fn when(event: &ScheduleEvent) -> String {
    if event.is_all_day() {
        format!("{} to {}", event.date(), event.last_date())
    } else {
        format!(
            "{} {} for {} minutes",
            event.date(),
            event.start(),
            event.minutes()
        )
    }
}

/// The Scheduler page.
#[derive(Debug)]
pub struct SchedulerPage;

impl Page for SchedulerPage {
    /// Returns the page's name.
    ///
    /// # Returns
    ///
    /// `"Scheduler"`.
    fn name(&self) -> &'static str {
        "Scheduler"
    }

    /// Returns the widget types the page demonstrates.
    ///
    /// # Returns
    ///
    /// `["extra.scheduler"]`.
    fn widget_types(&self) -> &'static [&'static str] {
        &["extra.scheduler"]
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
        "Events on a day, week, or month grid, created, moved, and resized by dragging."
    }

    /// Builds the page: the mockup's week over the page's model, and a status line.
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
        let day = |day| Date::new(2026, 11, day).unwrap_or_else(Date::today);

        label(
            ui,
            root,
            10,
            10,
            540,
            "Drag over empty hours, drag an event, or drag its top or bottom edge.",
        );

        // The model is the application's: the scheduler asks it for the days shown, and gives
        // it what the user drags.  As in the mockup, it is 10:20 on Wednesday the 25th.
        let diary = Rc::new(RefCell::new(Diary::new()));
        let scheduler = Scheduler::new(diary)
            .first_weekday(Weekday::Sunday)
            .date(day(24))
            .now(day(25), Time::new(10, 20, 0).unwrap_or_default())
            .at(10, 36);

        ui.widgets().add_child(root, Box::new(scheduler));

        let mut status = Text::new("Nothing changed yet.").at(10, 466).size(540, 18);

        status.set_font_color(pushrod::color::Color::GRAY);
        ui.widgets().add_child(root, Box::new(status));

        root
    }

    /// Reports the event just created, moved, or resized, or the days now shown.
    ///
    /// # Arguments
    ///
    /// * `ui` - The callback handle.
    /// * `root` - The page's root.
    /// * `event` - The event.
    fn handle_event(&self, ui: &mut ShowcaseUi<'_>, root: WidgetId, event: &Event) {
        let (id, text) = if let Some(changed) = event.payload::<ScheduleChanged>() {
            let event = &changed.event;

            (
                changed.id,
                format!("{:?}: {}, {}", changed.change, event.title(), when(event)),
            )
        } else if let Some(shown) = event.payload::<ScheduleViewChanged>() {
            (
                shown.id,
                format!("{:?}: {} to {}", shown.view, shown.first, shown.last),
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
